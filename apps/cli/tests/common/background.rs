//! Devices that stay online.

use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdout, Command, Stdio};

use serde_json::Value;

use super::Device;

/// A long-running command printing one JSON document per line.
pub struct Background {
    child: Child,
    lines: BufReader<ChildStdout>,
}

impl Background {
    pub fn spawn(device: &Device, args: &[&str]) -> Self {
        let mut child = device
            .command(&[&["--json"], args].concat())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap());
        Self { child, lines }
    }

    pub fn next(&mut self) -> Value {
        let mut line = String::new();
        self.lines.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    pub fn wait(mut self) {
        assert!(self.child.wait().unwrap().success());
    }

    /// Ask for a graceful shutdown.
    pub fn terminate(self) {
        let pid = self.child.id().to_string();
        assert!(Command::new("kill").arg(pid).status().unwrap().success());
        self.wait();
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        let _ = self.child.kill(); // already gone unless the test failed
        let _ = self.child.wait();
    }
}

pub fn pair(host: &Device, joiner: &Device) {
    let mut invite = Background::spawn(host, &["device", "invite", "--timeout-secs", "60"]);
    let ticket = invite.next()["ticket"].as_str().unwrap().to_string();
    let report = joiner.json(&["device", "pair", &ticket]);
    assert_eq!(report["paired"]["name"], "desktop");
    assert_eq!(invite.next()["paired"]["name"], "laptop");
    invite.wait();
}

/// Start `dsot serve` and return it with its loopback address.
pub fn serve(device: &Device) -> (Background, String) {
    let mut server = Background::spawn(device, &["serve"]);
    let started = server.next();
    assert_eq!(started["event"], "listening");
    let addresses = started["addresses"].as_array().unwrap();
    let mut addresses = addresses.iter().map(|a| a.as_str().unwrap());
    let address = addresses.find(|a| a.starts_with("127.0.0.1:")).unwrap();
    (server, address.to_string())
}
