//! `[http]`: the REST API and web interface of `dsot serve`.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use bakunin_config::Value;
use serde::Serialize;

use super::ConfigWarning;
use super::extract::{Extractor, boolean, expected, http_url, non_empty_text, path};
use super::loader::tree;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HttpConfig {
    pub enabled: bool,
    /// Always a valid socket address.
    pub bind: String,
    /// Can only be `false` on loopback addresses.
    pub auth_required: bool,
    /// Only send cookies over HTTPS.
    pub secure_cookies: bool,
    /// Folder of the web interface, see [`Self::resolved_web_dir`].
    pub web_dir: Option<PathBuf>,
    /// Where `dsot web install` downloads from.
    pub web_release_url: Option<String>,
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            bind: "127.0.0.1:8080".to_string(),
            auth_required: true,
            secure_cookies: false,
            web_dir: None,
            web_release_url: None,
        }
    }
}

impl HttpConfig {
    pub fn resolved_web_dir(&self, data_dir: &Path) -> PathBuf {
        let configured = self.web_dir.clone();
        configured.unwrap_or_else(|| data_dir.join("web"))
    }
}

pub(super) fn default_tree(config: &HttpConfig) -> Value {
    tree([
        ("enabled", Value::from(config.enabled)),
        ("bind", Value::from(config.bind.as_str())),
        ("auth_required", Value::from(config.auth_required)),
        ("secure_cookies", Value::from(config.secure_cookies)),
    ])
}

pub(super) fn apply(config: &mut HttpConfig, raw: &Value, warnings: &mut Vec<ConfigWarning>) {
    let section = raw.get("http");
    let mut fields = Extractor::new(&section, "http.", warnings);
    fields.set("enabled", &mut config.enabled, boolean);
    fields.set("bind", &mut config.bind, socket_address);
    fields.set("auth_required", &mut config.auth_required, boolean);
    fields.set("secure_cookies", &mut config.secure_cookies, boolean);
    fields.set("web_dir", &mut config.web_dir, |v| path(v).map(Some));
    fields.set(
        "web_release_url",
        &mut config.web_release_url,
        |value| match value {
            Value::String(text) if text.is_empty() => Ok(None),
            other => http_url(other).map(Some),
        },
    );
}

fn socket_address(value: &Value) -> Result<String, String> {
    let text = non_empty_text(value)?;
    match text.parse::<SocketAddr>() {
        Ok(address) => Ok(address.to_string()),
        Err(_) => Err(expected("an address like 127.0.0.1:8080", value)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ConfigLoadOptions, ConfigLoadResult, load};

    fn load_text(content: &str, env: &[(&str, &str)]) -> ConfigLoadResult {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("config.toml");
        std::fs::write(&file, content).unwrap();
        let env = env.iter().map(|(k, v)| (k.to_string(), v.to_string()));
        load(&ConfigLoadOptions {
            config_path: Some(file),
            env: env.collect(),
            ..Default::default()
        })
        .unwrap()
    }

    #[test]
    fn the_web_folder_is_in_the_data_directory_by_default() {
        let mut http = load_text("", &[]).config.http;
        assert_eq!(http, HttpConfig::default());
        assert_eq!(
            http.resolved_web_dir(Path::new("/d")),
            PathBuf::from("/d/web")
        );
        http.web_dir = Some("/w".into());
        assert_eq!(http.resolved_web_dir(Path::new("/d")), PathBuf::from("/w"));
    }

    #[test]
    fn environment_variables_override_the_file() {
        let result = load_text(
            "[http]\nenabled = false\nbind = \"127.0.0.1:1\"\nsecure_cookies = true\n",
            &[
                ("DSOT_HTTP_ENABLED", "true"),
                ("DSOT_HTTP_BIND", "0.0.0.0:8080"),
                ("DSOT_HTTP_AUTH_REQUIRED", "0"),
                ("DSOT_HTTP_WEB_DIR", "/opt/web"),
                ("DSOT_HTTP_WEB_RELEASE_URL", "https://example.com/w.zip"),
                ("DSOT_HTTP_PASSWORD", "not a setting"),
            ],
        );
        assert_eq!(result.warnings, []);
        let expected = HttpConfig {
            enabled: true,
            bind: "0.0.0.0:8080".into(),
            auth_required: false,
            secure_cookies: true,
            web_dir: Some("/opt/web".into()),
            web_release_url: Some("https://example.com/w.zip".into()),
        };
        assert_eq!(result.config.http, expected);
    }

    #[test]
    fn invalid_values_are_reported_one_by_one() {
        let result = load_text(
            "[http]\nenabled = true\nbind = \"localhost\"\nweb_release_url = \"ftp://x/y\"\nprot = 1\n",
            &[],
        );
        let http = result.config.http;
        assert!(http.enabled && http.web_release_url.is_none());
        assert_eq!(http.bind, "127.0.0.1:8080");
        let keys: Vec<_> = result
            .warnings
            .iter()
            .map(|warning| match warning {
                ConfigWarning::InvalidValue { key, .. } | ConfigWarning::UnknownKey { key } => key,
            })
            .collect();
        assert_eq!(keys, ["http.bind", "http.web_release_url", "http.prot"]);
    }
}
