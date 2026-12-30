//! Reporting issues to a GitHub that runs on this computer.

#![cfg(test)]

#[allow(dead_code, reason = "shared with the tests of the catalogs")]
#[path = "common/http.rs"]
mod http;

use dsot_core::app::App;
use dsot_core::config::{ConfigLoadOptions, ConfigPatch};
use dsot_core::github::{
    CreateGitHubIssueRequest, CreatedGitHubIssue, GitHubIssueKind, IssueContext,
};
use dsot_core::{DsotError, ErrorKind};
use http::{MockHttp, Response};
use serde_json::{Value, json};
use tempfile::TempDir;

const URL: &str = "https://github.com/me/music/issues/42";

struct Setup {
    dir: TempDir,
    app: App,
}

/// `github` is the text of the `[github]` section.
fn setup(github: &str) -> Setup {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name).display().to_string();
    let text = format!(
        "data_dir = '{}'\n[log]\nfile = '{}'\n[storage.local.default]\npath = '{}'\n\
         [storage.s3.cloud]\nbucket = \"b\"\naccess_key_id = \"AKIAX\"\n\
         secret_access_key = \"s3cr3t\"\n[github]\n{github}\n",
        path("data"),
        path("dsot.log"),
        path("music")
    );
    std::fs::write(path("config.toml"), text).unwrap();
    let app = App::open(ConfigLoadOptions {
        config_path: Some(path("config.toml").into()),
        ..Default::default()
    });
    Setup {
        app: app.unwrap(),
        dir,
    }
}

fn connected(server: &MockHttp, more: &str) -> Setup {
    let url = &server.url;
    setup(&format!(
        "token = \"t0ken\\n\"\nrepo = \"https://github.com/me/music.git\"\nbase_url = \"{url}/\"\n{more}"
    ))
}

fn created() -> MockHttp {
    MockHttp::start(|_, _| Response::status(201, &json!({ "number": 42, "html_url": URL })))
}

fn request() -> CreateGitHubIssueRequest {
    CreateGitHubIssueRequest {
        title: " It broke ".into(),
        description: "When I **click**".into(),
        kind: GitHubIssueKind::Bug,
        context: IssueContext {
            platform: "web".into(),
            screen: "/inbox".into(),
            viewport: Some("800x600".into()),
            client_info: Some("Firefox | Linux".into()),
        },
        attach_logs: false,
    }
}

fn sent(server: &MockHttp) -> Value {
    serde_json::from_str(&server.requests()[0].body).unwrap()
}

#[tokio::test]
async fn an_issue_is_created() {
    let server = created();
    let setup = connected(&server, "default_labels = [\"app\", \"bug\", \"app\"]");
    let issue = setup.app.create_github_issue(request()).await.unwrap();
    let expected = CreatedGitHubIssue {
        number: 42,
        html_url: URL.into(),
    };
    assert_eq!(issue, expected);
    assert_eq!(server.targets(), ["/repos/me/music/issues"]);
    let headers = &server.requests()[0].headers;
    for header in [
        "authorization: Bearer t0ken",
        "accept: application/vnd.github+json",
        "x-github-api-version: 2022-11-28",
        "content-type: application/json",
        concat!("user-agent: dsot/", env!("CARGO_PKG_VERSION")),
    ] {
        assert!(headers.iter().any(|h| h == header), "{header}: {headers:?}");
    }
    let sent = sent(&server);
    assert_eq!(sent["title"], "It broke");
    assert_eq!(sent["labels"], json!(["bug", "app"]));
    let body = sent["body"].as_str().unwrap();
    assert!(body.starts_with("When I **click**\n\n### Context\n"));
    assert!(body.contains("| Client | Firefox \\| Linux |\n"), "{body}");
    assert!(!body.contains("Recent logs"));
}

#[tokio::test]
async fn logs_are_attached_without_credentials() {
    let server = created();
    let setup = connected(&server, "");
    let request = CreateGitHubIssueRequest {
        attach_logs: true,
        ..request()
    };
    // The file does not exist yet.
    assert!(!setup.app.github_status().log_file_available);
    setup
        .app
        .create_github_issue(request.clone())
        .await
        .unwrap();
    assert!(!sent(&server)["body"].as_str().unwrap().contains("logs"));

    let log = "started\nGET / Bearer abc\nuse AKIAX and s3cr3t with t0ken\nfailed\n";
    std::fs::write(setup.dir.path().join("dsot.log"), log).unwrap();
    assert!(setup.app.github_status().log_file_available);
    setup.app.create_github_issue(request).await.unwrap();
    let last: Value = serde_json::from_str(&server.requests()[1].body).unwrap();
    let block = "<details><summary>Recent logs</summary>\n\n```text\nstarted\n\
                 GET / Bearer [REDACTED]\nuse [REDACTED] and [REDACTED] with [REDACTED]\nfailed\n\
                 ```\n\n</details>";
    let body = last["body"].as_str().unwrap();
    assert!(body.contains(block), "{body}");
}

#[tokio::test]
async fn requests_are_checked_before_they_are_sent() {
    let server = created();
    let Setup { app, dir: _dir } = connected(&server, "");
    let long = |count| "ü".repeat(count);
    for (title, description, is_valid) in [
        ("  ".to_string(), String::new(), false),
        (long(257), String::new(), false),
        ("x".to_string(), long(50_001), false),
        (long(256), long(50_000), true),
    ] {
        let request = CreateGitHubIssueRequest {
            title,
            description,
            ..request()
        };
        match app.create_github_issue(request).await {
            Ok(_) => assert!(is_valid),
            Err(error) => assert!(
                !is_valid && error.kind() == ErrorKind::InvalidInput,
                "{error}"
            ),
        }
    }
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn refusals_are_explained() {
    for (status, reason, hint) in [
        (401, "Bad credentials", "`github.token`"),
        (403, "Resource not accessible", "Issues: Read and write"),
        (404, "Not Found", "me/music does not exist"),
        (410, "Issues are disabled", "does not accept issues"),
        (422, "Validation Failed", "not accepted"),
        (301, "Moved Permanently", "`github.repo`"),
        (500, "Oops", "not created"),
    ] {
        let server = MockHttp::start(move |_, _| {
            let answer = Response::status(status, &json!({ "message": reason }));
            answer.with_headers("location: /elsewhere\r\n")
        });
        let Setup { app, dir: _dir } = connected(&server, "");
        let error = app.create_github_issue(request()).await.unwrap_err();
        assert!(matches!(error, DsotError::GitHub(_)));
        assert_eq!(error.kind(), ErrorKind::Upstream);
        let text = error.to_string();
        assert!(text.contains(reason) && text.contains(hint), "{text}");
        assert!(!text.contains("t0ken"));
        assert_eq!(server.requests().len(), 1, "never sent twice");
    }
    for answer in [
        json!([]),
        json!({ "number": 1, "html_url": "javascript:alert(1)" }),
    ] {
        let server = MockHttp::start(move |_, _| Response::json(&answer));
        let Setup { app, dir: _dir } = connected(&server, "");
        let error = app.create_github_issue(request()).await.unwrap_err();
        assert!(error.to_string().contains("unexpected response"), "{error}");
    }
}

#[tokio::test]
async fn a_new_token_is_used_at_once() {
    let server = created();
    let Setup { app, dir: _dir } = setup("");
    let status = app.github_status();
    assert!(!status.configured);
    assert_eq!(status.repo, "Davidblkx/dsot");
    let error = app.create_github_issue(request()).await.unwrap_err();
    assert!(error.kind() == ErrorKind::InvalidInput && error.to_string().contains("github.token"));

    let patch = json!({ "github": { "token": "n3w", "base_url": server.url } });
    let patch: ConfigPatch = serde_json::from_value(patch).unwrap();
    let change = app.patch_config(patch).await.unwrap();
    assert!(!change.restart_required);
    assert!(app.github_status().configured);
    let shown = serde_json::to_string(&change).unwrap();
    assert!(!shown.contains("n3w"), "{shown}");
    app.create_github_issue(request()).await.unwrap();
}
