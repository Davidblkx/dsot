use dsot_core::github::{CreateGitHubIssueRequest, CreatedGitHubIssue, GitHubStatus};

use super::{CommandResult, Desktop};

#[tauri::command]
pub async fn github_status(state: Desktop<'_>) -> CommandResult<GitHubStatus> {
    Ok(state.app().await?.github_status())
}

#[tauri::command]
pub async fn create_github_issue(
    state: Desktop<'_>,
    request: CreateGitHubIssueRequest,
) -> CommandResult<CreatedGitHubIssue> {
    Ok(state.app().await?.create_github_issue(request).await?)
}
