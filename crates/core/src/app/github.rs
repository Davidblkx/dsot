use super::App;
use crate::error::Result;
use crate::github::{self, CreateGitHubIssueRequest, CreatedGitHubIssue, GitHubStatus};

impl App {
    /// Whether issues can be reported, and where.
    pub fn github_status(&self) -> GitHubStatus {
        github::status(&self.state().current.config)
    }

    /// Report a problem or an idea as an issue on GitHub.
    pub async fn create_github_issue(
        &self,
        request: CreateGitHubIssueRequest,
    ) -> Result<CreatedGitHubIssue> {
        let loaded = self.state().current;
        github::create_issue(&loaded.config, request).await
    }
}
