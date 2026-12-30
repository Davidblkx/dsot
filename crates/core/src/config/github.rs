//! `[github]`: where problems with DSOT are reported.

use bakunin_config::Value;
use serde::Serialize;

use super::catalog::base_url;
use super::extract::{Extractor, expected, non_empty_text};
use super::loader::tree;
use super::storage::secret;
use super::{ConfigWarning, Secret};

pub const DEFAULT_GITHUB_REPO: &str = "Davidblkx/dsot";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GitHubConfig {
    /// Personal access token. Without one nothing can be reported.
    pub token: Option<Secret>,
    /// As `owner/repo`.
    pub repo: String,
    /// Labels of every issue.
    pub default_labels: Vec<String>,
    /// Server to use instead of api.github.com.
    pub base_url: Option<String>,
}

impl Default for GitHubConfig {
    fn default() -> Self {
        Self {
            token: None,
            repo: DEFAULT_GITHUB_REPO.to_string(),
            default_labels: Vec::new(),
            base_url: None,
        }
    }
}

/// Owner and name in `owner/repo` or `https://github.com/owner/repo[.git]`.
pub fn parse_github_repo(text: &str) -> Option<(String, String)> {
    let text = text.trim();
    let path = match text.strip_prefix("https://github.com/") {
        Some(path) => path.trim_end_matches('/'),
        None => text,
    };
    let (owner, name) = path.split_once('/')?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    let is_word = |text: &str, others: &[u8]| {
        !text.is_empty()
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || others.contains(&b))
    };
    let is_valid = is_word(owner, b"-") && is_word(name, b"-_.") && !matches!(name, "." | "..");
    is_valid.then(|| (owner.to_string(), name.to_string()))
}

pub(super) fn default_tree(config: &GitHubConfig) -> Value {
    tree([
        ("repo", Value::from(config.repo.as_str())),
        ("default_labels", Value::new_array()),
    ])
}

pub(super) fn apply(config: &mut GitHubConfig, raw: &Value, warnings: &mut Vec<ConfigWarning>) {
    let section = raw.get("github");
    let mut fields = Extractor::new(&section, "github.", warnings);
    fields.set("token", &mut config.token, secret);
    fields.set("repo", &mut config.repo, repo);
    fields.set("base_url", &mut config.base_url, base_url);
    labels(
        &section.get("default_labels"),
        &mut config.default_labels,
        &mut fields,
    );
}

fn repo(value: &Value) -> Result<String, String> {
    let (owner, name) = parse_github_repo(&non_empty_text(value)?)
        .ok_or_else(|| expected("a repository like owner/repo", value))?;
    Ok(format!("{owner}/{name}"))
}

/// Invalid entries are skipped individually.
fn labels(value: &Value, target: &mut Vec<String>, fields: &mut Extractor<'_>) {
    const KEY: &str = "default_labels";
    let entries = match value {
        Value::None => return,
        Value::Array(entries) => entries,
        other => return fields.invalid(KEY, expected("a list of labels", other)),
    };
    for (index, entry) in entries.iter().enumerate() {
        match non_empty_text(entry) {
            Ok(label) => target.push(label.trim().to_string()),
            Err(reason) => fields.invalid(&format!("{KEY}[{index}]"), reason),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ConfigLoadOptions, ConfigLoadResult, load};

    fn loaded(section: &str, env: &[(&str, &str)]) -> ConfigLoadResult {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, format!("[github]\n{section}\n")).unwrap();
        let env = env.iter().map(|(k, v)| (k.to_string(), v.to_string()));
        let options = ConfigLoadOptions {
            config_path: Some(path),
            env: env.collect(),
            ..Default::default()
        };
        load(&options).unwrap()
    }

    #[test]
    fn repositories_have_an_owner_and_a_name() {
        for text in [
            "a-b/c.d_e",
            "https://github.com/a-b/c.d_e",
            " https://github.com/a-b/c.d_e.git/ ",
        ] {
            let expected = Some(("a-b".to_string(), "c.d_e".to_string()));
            assert_eq!(parse_github_repo(text), expected, "{text}");
        }
        for text in [
            "",
            "a",
            "a/",
            "/b",
            "a/b/c",
            "a/..",
            "../b",
            "a/.git",
            "a b/c",
            "a/b?c",
            "https://example.com/a/b",
        ] {
            assert_eq!(parse_github_repo(text), None, "{text}");
        }
    }

    #[test]
    fn values_come_from_the_file_and_the_environment() {
        assert_eq!(loaded("", &[]).config.github, GitHubConfig::default());
        let text = "token = \"s3cret\"\nrepo = \"https://github.com/me/x\"\n\
                    default_labels = [\"app\", 1, \" \"]\nbase_url = \"ftp://x\"";
        let result = loaded(text, &[]);
        let github = &result.config.github;
        assert_eq!((github.repo.as_str(), &github.base_url), ("me/x", &None));
        assert_eq!(github.default_labels, ["app"]);
        assert_eq!(result.warnings.len(), 3, "{:?}", result.warnings);
        let json = serde_json::to_string(&result.config).unwrap();
        assert!(!format!("{result:?}{json}").contains("s3cret"));

        let env = [
            ("DSOT_GITHUB_TOKEN", "t"),
            ("DSOT_GITHUB_REPO", "nonsense"),
            ("DSOT_GITHUB_DEFAULT_LABELS", "a, b c"),
            ("DSOT_GITHUB_BASE_URL", "http://127.0.0.1:1/"),
        ];
        let result = loaded("", &env);
        let github = &result.config.github;
        assert_eq!(github.repo, DEFAULT_GITHUB_REPO);
        assert_eq!(github.default_labels, ["a", "b c"]);
        assert_eq!(github.base_url.as_deref(), Some("http://127.0.0.1:1"));
        assert_eq!(github.token.as_ref().unwrap().expose(), "t");
        assert_eq!(result.warnings.len(), 1);
    }
}
