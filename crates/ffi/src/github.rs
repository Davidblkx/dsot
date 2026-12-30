use dsot_core::github;

use crate::app::DsotApp;
use crate::error::Result;

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiGitHubStatus {
    /// There is a token.
    pub configured: bool,
    pub repo: String,
    pub log_file_available: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiGitHubIssueKind {
    None,
    Bug,
    Enhancement,
}

impl From<FfiGitHubIssueKind> for github::GitHubIssueKind {
    fn from(kind: FfiGitHubIssueKind) -> Self {
        match kind {
            FfiGitHubIssueKind::None => Self::None,
            FfiGitHubIssueKind::Bug => Self::Bug,
            FfiGitHubIssueKind::Enhancement => Self::Enhancement,
        }
    }
}

/// Where in the app something was reported.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiIssueContext {
    pub platform: String,
    pub screen: String,
    /// Size of the window.
    pub viewport: Option<String>,
    /// The model and system of the device.
    pub client_info: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiCreateGitHubIssue {
    pub title: String,
    /// In Markdown.
    pub description: String,
    pub kind: FfiGitHubIssueKind,
    pub context: FfiIssueContext,
    /// Add the end of the log file, without credentials.
    pub attach_logs: bool,
}

impl From<FfiCreateGitHubIssue> for github::CreateGitHubIssueRequest {
    fn from(issue: FfiCreateGitHubIssue) -> Self {
        Self {
            title: issue.title,
            description: issue.description,
            kind: issue.kind.into(),
            context: github::IssueContext {
                platform: issue.context.platform,
                screen: issue.context.screen,
                viewport: issue.context.viewport,
                client_info: issue.context.client_info,
            },
            attach_logs: issue.attach_logs,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiCreatedGitHubIssue {
    pub number: u64,
    pub html_url: String,
}

#[uniffi::export]
impl DsotApp {
    /// Whether issues can be reported, and where.
    pub fn github_status(&self) -> Result<FfiGitHubStatus> {
        let status = self.app.github_status();
        Ok(FfiGitHubStatus {
            configured: status.configured,
            repo: status.repo,
            log_file_available: status.log_file_available,
        })
    }

    /// Report a problem or an idea as an issue on GitHub.
    pub fn create_github_issue(
        &self,
        request: FfiCreateGitHubIssue,
    ) -> Result<FfiCreatedGitHubIssue> {
        let created = self.run(self.app.create_github_issue(request.into()))?;
        Ok(FfiCreatedGitHubIssue {
            number: created.number,
            html_url: created.html_url,
        })
    }
}
