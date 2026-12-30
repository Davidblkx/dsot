//! Reports problems and ideas as issues of a GitHub repository.

mod body;
mod log_tail;

use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{ACCEPT, CONTENT_TYPE, USER_AGENT};
use reqwest::redirect::Policy;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use url::Url;

use crate::catalog::describe;
use crate::config::{DsotConfig, GitHubConfig, Secret, parse_github_repo};
use crate::error::{DsotError, Result};

const API: &str = "https://api.github.com";
const API_VERSION: &str = "2022-11-28";
const AGENT: &str = concat!("dsot/", env!("CARGO_PKG_VERSION"));
const TIMEOUT: Duration = Duration::from_secs(30);
pub const MAX_TITLE_CHARS: usize = 256;
pub const MAX_DESCRIPTION_CHARS: usize = 50_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GitHubIssueKind {
    #[default]
    None,
    Bug,
    Enhancement,
}

impl GitHubIssueKind {
    const fn label(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Bug => Some("bug"),
            Self::Enhancement => Some("enhancement"),
        }
    }
}

/// Where in which app something was reported.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IssueContext {
    /// `web`, `desktop` or `android`.
    pub platform: String,
    pub screen: String,
    /// Size of the window.
    #[serde(default)]
    pub viewport: Option<String>,
    /// The browser, or the model and system of a phone.
    #[serde(default)]
    pub client_info: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateGitHubIssueRequest {
    pub title: String,
    /// In Markdown.
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub kind: GitHubIssueKind,
    pub context: IssueContext,
    /// Add the end of the log file, without credentials.
    #[serde(default)]
    pub attach_logs: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatedGitHubIssue {
    pub number: u64,
    pub html_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GitHubStatus {
    /// There is a token.
    pub configured: bool,
    pub repo: String,
    pub log_file_available: bool,
}

pub(crate) fn status(config: &DsotConfig) -> GitHubStatus {
    GitHubStatus {
        configured: token(&config.github).is_some(),
        repo: config.github.repo.clone(),
        log_file_available: config.log.file.as_ref().is_some_and(|file| file.is_file()),
    }
}

/// Create an issue. It is not tried again, as it could exist already.
pub(crate) async fn create_issue(
    config: &DsotConfig,
    request: CreateGitHubIssueRequest,
) -> Result<CreatedGitHubIssue> {
    let github = &config.github;
    let token = token(github).ok_or_else(|| {
        let message = "reporting issues needs a GitHub token: set `github.token`";
        DsotError::InvalidInput(message.to_string())
    })?;
    let title = validate(&request)?;
    let log = match &config.log.file {
        Some(file) if request.attach_logs => log_tail::read(file, &known_secrets(config)).await?,
        _ => String::new(),
    };
    let issue = json!({
        "title": title,
        "body": body::render(&request, &log),
        "labels": labels(request.kind, &github.default_labels),
    });
    let created = send(github, token, &issue).await?;
    log::info!("created issue #{} of {}", created.number, github.repo);
    Ok(created)
}

/// Pasted tokens often end with a line break.
fn token(github: &GitHubConfig) -> Option<&str> {
    let token = github.token.as_ref()?.expose().trim();
    (!token.is_empty()).then_some(token)
}

/// The title without spaces around it.
fn validate(request: &CreateGitHubIssueRequest) -> Result<&str> {
    let title = request.title.trim();
    let problem = if title.is_empty() {
        "the title must not be empty".to_string()
    } else if title.chars().count() > MAX_TITLE_CHARS {
        format!("the title must not be longer than {MAX_TITLE_CHARS} characters")
    } else if request.description.chars().count() > MAX_DESCRIPTION_CHARS {
        format!("the description must not be longer than {MAX_DESCRIPTION_CHARS} characters")
    } else {
        return Ok(title);
    };
    Err(DsotError::InvalidInput(problem))
}

fn labels(kind: GitHubIssueKind, defaults: &[String]) -> Vec<&str> {
    let mut labels = Vec::new();
    for label in kind
        .label()
        .into_iter()
        .chain(defaults.iter().map(String::as_str))
    {
        if !labels.contains(&label) {
            labels.push(label);
        }
    }
    labels
}

/// Everything in the configuration that must never get into a report.
fn known_secrets(config: &DsotConfig) -> Vec<&str> {
    let buckets = config.storage.s3.values();
    buckets
        .flat_map(|bucket| [&bucket.access_key_id, &bucket.secret_access_key])
        .chain([&config.github.token, &config.catalog.discogs.token])
        .flatten()
        .map(Secret::expose)
        .collect()
}

async fn send(github: &GitHubConfig, token: &str, issue: &Value) -> Result<CreatedGitHubIssue> {
    let failed = |error: reqwest::Error| DsotError::GitHub(describe(&error));
    // Following a redirect would turn the request into another one.
    let client = reqwest::Client::builder().redirect(Policy::none());
    let response = client
        .build()
        .map_err(failed)?
        .post(address(github)?)
        .bearer_auth(token)
        .header(ACCEPT, "application/vnd.github+json")
        .header("X-GitHub-Api-Version", API_VERSION)
        .header(USER_AGENT, AGENT)
        .timeout(TIMEOUT)
        .header(CONTENT_TYPE, "application/json")
        .body(issue.to_string())
        .send()
        .await
        .map_err(failed)?;
    let status = response.status();
    let text = response.text().await.map_err(failed)?;
    if !status.is_success() {
        return Err(DsotError::GitHub(refusal(status, &text, &github.repo)));
    }
    let created: CreatedGitHubIssue = serde_json::from_str(&text)
        .map_err(|error| DsotError::GitHub(format!("unexpected response: {error}")))?;
    // It becomes a link in the apps.
    match Url::parse(&created.html_url) {
        Ok(url) if matches!(url.scheme(), "https" | "http") => Ok(created),
        _ => Err(DsotError::GitHub(
            "unexpected response: the address of the issue is not valid".to_string(),
        )),
    }
}

fn address(github: &GitHubConfig) -> Result<Url> {
    let base = github.base_url.as_deref().unwrap_or(API);
    let (owner, name) = parse_github_repo(&github.repo).ok_or_else(|| {
        DsotError::InvalidInput(format!("\"{}\" is not a repository", github.repo))
    })?;
    let text = format!("{base}/repos/{owner}/{name}/issues");
    let invalid = |e| DsotError::InvalidInput(format!("\"{text}\" is not a valid URL: {e}"));
    Url::parse(&text).map_err(invalid)
}

/// Why GitHub did not create an issue, and what to do about it.
fn refusal(status: StatusCode, text: &str, repo: &str) -> String {
    let body: Value = serde_json::from_str(text).unwrap_or_default();
    let reason = body["message"].as_str().unwrap_or("no reason given");
    let help = match status.as_u16() {
        300..=399 => format!("{repo} was moved; change `github.repo` to its new name"),
        401 => "the token is wrong or has expired; change `github.token`".to_string(),
        403 => format!("the token needs the permission \"Issues: Read and write\" for {repo}"),
        404 => format!("{repo} does not exist, or the token has no access to it"),
        410 => format!("{repo} does not accept issues"),
        422 => "the issue was not accepted".to_string(),
        _ => "the issue was not created".to_string(),
    };
    format!("{help} (HTTP {}: {reason})", status.as_u16())
}
