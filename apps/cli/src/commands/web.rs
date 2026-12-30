//! `dsot web`: installs the web interface that `dsot serve` shows.

mod bundle;

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use clap::{Args, Subcommand};
use serde_json::json;
use url::Url;

use crate::context::Context;

const RELEASES: &str = "https://github.com/Davidblkx/dsot/releases/download";
const USER_AGENT: &str = concat!("dsot/", env!("CARGO_PKG_VERSION"));
const MAX_DOWNLOAD_BYTES: usize = 100 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const READ_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, Subcommand)]
pub enum WebCommand {
    /// Download and install the web interface, replacing the installed one.
    Install(InstallArgs),
    /// Show whether the web interface is installed.
    Status,
}

#[derive(Debug, Args)]
pub struct InstallArgs {
    /// Install this zip file instead of downloading one.
    #[arg(long, value_name = "PATH", conflicts_with_all = ["url", "version"])]
    file: Option<PathBuf>,
    /// Download this zip file.
    #[arg(long, conflicts_with = "version")]
    url: Option<Url>,
    /// Version to download; the one of this program if omitted.
    #[arg(long, value_name = "VERSION")]
    version: Option<String>,
    /// Expected SHA-256 checksum. For downloads, the default is what the file
    /// `<URL>.sha256` says.
    #[arg(long, value_name = "HEX")]
    sha256: Option<String>,
    /// Install a download without knowing its checksum.
    #[arg(long, conflicts_with = "sha256")]
    no_verify: bool,
}

pub async fn run(command: WebCommand, context: &Context) -> Result<()> {
    let config = &context.config;
    let web_dir = config.http.resolved_web_dir(&config.data_dir);
    match command {
        WebCommand::Install(args) => install(args, &web_dir, context).await,
        WebCommand::Status => {
            let installed = bundle::is_installed(&web_dir);
            let report = json!({ "installed": installed, "path": web_dir });
            context.output.emit(&report, || {
                let state = if installed { "" } else { "not " };
                format!("{state}installed in {}", web_dir.display())
            })
        }
    }
}

async fn install(args: InstallArgs, web_dir: &Path, context: &Context) -> Result<()> {
    let (bytes, expected) = match &args.file {
        Some(path) => {
            let bytes = std::fs::read(path);
            let bytes = bytes.with_context(|| format!("cannot read {}", path.display()))?;
            (bytes, args.sha256)
        }
        None => {
            let url = download_url(&args, context.config.http.web_release_url.as_deref())?;
            let client = client()?;
            let expected = match args.sha256 {
                Some(sha256) => Some(sha256),
                None if args.no_verify => None,
                None => Some(published_checksum(&client, &url).await?),
            };
            (download(&client, url).await?, expected)
        }
    };
    let sha256 = bundle::sha256(&bytes);
    if let Some(expected) = expected
        && !expected.trim().eq_ignore_ascii_case(&sha256)
    {
        bail!("the checksum is {sha256}, but {expected} was expected; nothing was installed");
    }
    let target = web_dir.to_path_buf();
    let files = tokio::task::spawn_blocking(move || bundle::install(&bytes, &target)).await??;
    let report = json!({ "path": web_dir, "sha256": sha256, "files": files });
    context.output.emit(&report, || {
        format!("installed {files} files in {}", web_dir.display())
    })
}

fn download_url(args: &InstallArgs, configured: Option<&str>) -> Result<Url> {
    if let Some(url) = &args.url {
        return Ok(url.clone());
    }
    if let (None, Some(url)) = (&args.version, configured) {
        return Ok(url.parse()?);
    }
    let version = args.version.as_deref();
    let version = version.unwrap_or(env!("CARGO_PKG_VERSION"));
    let version = version.trim_start_matches('v');
    Ok(format!("{RELEASES}/v{version}/dsot-web-v{version}.zip").parse()?)
}

fn client() -> Result<reqwest::Client> {
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT);
    Ok(client.build()?)
}

/// The first word of `<url>.sha256`.
async fn published_checksum(client: &reqwest::Client, url: &Url) -> Result<String> {
    let mut checksum_url = url.clone();
    checksum_url.set_path(&format!("{}.sha256", url.path()));
    let bytes = download(client, checksum_url)
        .await
        .context("no checksum found; pass --sha256 or --no-verify")?;
    let text = String::from_utf8_lossy(&bytes);
    let checksum = text.split_whitespace().next().unwrap_or_default();
    if checksum.len() != 64 {
        bail!("{url}.sha256 is not a checksum; pass --sha256 or --no-verify");
    }
    Ok(checksum.to_string())
}

async fn download(client: &reqwest::Client, url: Url) -> Result<Vec<u8>> {
    let failed = || format!("cannot download {url}");
    let response = client.get(url.clone()).send().await;
    let response = response.and_then(reqwest::Response::error_for_status);
    let mut response = response.with_context(failed)?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.with_context(failed)? {
        if bytes.len() + chunk.len() > MAX_DOWNLOAD_BYTES {
            bail!("{url} is larger than {MAX_DOWNLOAD_BYTES} bytes");
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
