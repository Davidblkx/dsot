use super::mock_http::{MockHttp, Response};
use super::*;

#[tokio::test]
async fn issues_are_reported() {
    let github = MockHttp::start(|_, _| {
        let url = "https://github.com/me/music/issues/42";
        Response::status(
            201,
            &json!({ "number": 42, "html_url": url, "state": "open" }),
        )
    });
    let server = Server::open();
    let expected = json!({
        "configured": false, "repo": "Davidblkx/dsot", "log_file_available": false
    });
    assert_eq!(server.get("/github/status").await, expected);
    let issue = json!({
        "title": "It broke",
        "kind": "bug",
        "context": { "platform": "web", "screen": "/inbox" },
    });
    let (status, error) = server.call("POST", "/github/issues", issue.clone()).await;
    assert_eq!(
        (status, &error["error"]["code"]),
        (400, &json!("invalid_input"))
    );

    let settings = json!({ "token": "s3cret", "repo": "me/music", "base_url": github.url });
    let (_, change) = server
        .call("PATCH", "/config", json!({ "github": settings }))
        .await;
    assert_eq!(change["restart_required"], false);
    assert_eq!(change["config"]["github"]["token"], "***");
    assert_eq!(server.get("/github/status").await["configured"], true);
    let created = server.call("POST", "/github/issues", issue).await;
    let url = "https://github.com/me/music/issues/42";
    assert_eq!(created, (201, json!({ "number": 42, "html_url": url })));
    assert_eq!(github.targets(), ["/repos/me/music/issues"]);
    let wrong = json!({ "title": "x" });
    assert_eq!(server.call("POST", "/github/issues", wrong).await.0, 422);
}

#[tokio::test]
async fn reporting_needs_a_login() {
    let server = Server::new("");
    let issue = json!({ "title": "x", "context": { "platform": "web", "screen": "/" } });
    assert_eq!(server.call("POST", "/github/issues", issue).await.0, 401);
}
