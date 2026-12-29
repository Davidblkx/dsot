//! Runs the compiled `dsot` binary isolated from the user's own setup.
#![allow(
    dead_code,
    reason = "every test binary compiles this module but uses only a part of it"
)]

#[path = "../../../../crates/core/tests/common/audio.rs"]
pub mod audio;
#[cfg(unix)]
pub mod background;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

pub struct Device {
    dir: TempDir,
}

impl Device {
    pub fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    /// Append to the configuration file of this device.
    pub fn configure(&self, toml: &str) {
        let path = self.config_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        std::fs::write(path, old + toml).unwrap();
    }

    pub fn config_path(&self) -> PathBuf {
        self.path().join("config/dsot/config.toml")
    }

    /// Create a folder and configure it as a volume.
    pub fn add_volume(&self, name: &str, mode: &str) -> PathBuf {
        let path = self.path().join(name);
        std::fs::create_dir_all(&path).unwrap();
        self.configure(&format!(
            "\n[storage.local.{name}]\npath = '{}'\nmode = \"{mode}\"\n",
            path.display()
        ));
        path
    }

    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_dsot"));
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("DSOT_") {
                command.env_remove(name);
            }
        }
        command
            .env("HOME", self.path())
            .env("XDG_CONFIG_HOME", self.path().join("config"))
            .env("DSOT_NETWORK_RELAY_ENABLED", "false")
            // Nothing listens there, so no test asks the real services.
            .env("DSOT_DEEZER_BASE_URL", "http://127.0.0.1:9")
            .env("DSOT_DISCOGS_BASE_URL", "http://127.0.0.1:9")
            .env_remove("HOSTNAME")
            .env_remove("XDG_MUSIC_DIR")
            .env_remove("RUST_LOG")
            .arg("--data-dir")
            .arg(self.path().join("data"))
            .args(args);
        command
    }

    pub fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    /// Run successfully and return the human-readable output.
    pub fn text(&self, args: &[&str]) -> String {
        let output = self.run(args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{args:?} failed: {stderr}");
        String::from_utf8(output.stdout).unwrap()
    }

    pub fn json(&self, args: &[&str]) -> Value {
        let text = self.text(&[&["--json"], args].concat());
        serde_json::from_str(&text).unwrap()
    }

    /// Run a JSON command that creates an entity and return its id.
    pub fn id(&self, args: &[&str]) -> String {
        self.json(args)["id"].as_str().unwrap().to_string()
    }

    /// Run expecting a failure and return its error output.
    pub fn error(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(!output.status.success(), "{args:?} should fail");
        String::from_utf8(output.stderr).unwrap()
    }
}
