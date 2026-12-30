//! Unpacks a web interface without trusting the archive.

use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use data_encoding::HEXLOWER;
use sha2::{Digest, Sha256};
use uuid::Uuid;
use zip::ZipArchive;

const INDEX: &str = "index.html";
const MAX_FILES: usize = 10_000;
/// Of all files together. Zip files can be made to unpack to any size.
const MAX_UNPACKED_BYTES: u64 = 500 * 1024 * 1024;

pub fn sha256(bytes: &[u8]) -> String {
    HEXLOWER.encode(&Sha256::digest(bytes))
}

pub fn is_installed(web_dir: &Path) -> bool {
    web_dir.join(INDEX).is_file()
}

/// Replace `web_dir` by the content of a zip file with `index.html` at its
/// root. Returns the number of files.
pub fn install(zip: &[u8], web_dir: &Path) -> Result<usize> {
    check_replaceable(web_dir)?;
    let staging = sibling(web_dir, "tmp")?;
    let result = unpack(zip, &staging).and_then(|files| {
        if !is_installed(&staging) {
            bail!("this is not a web interface: there is no {INDEX} at the root of the zip file");
        }
        swap(&staging, web_dir)?;
        Ok(files)
    });
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging); // may not exist
    }
    result
}

/// Never delete a folder that is something else, like after a mistake in
/// `http.web_dir`.
fn check_replaceable(web_dir: &Path) -> Result<()> {
    if is_installed(web_dir) {
        return Ok(());
    }
    if !web_dir.exists() {
        return Ok(());
    }
    let entries = fs::read_dir(web_dir);
    let mut entries = entries.with_context(|| format!("cannot use {}", web_dir.display()))?;
    if entries.next().is_some() {
        bail!(
            "{} has files that are not a web interface; choose another `http.web_dir`",
            web_dir.display()
        );
    }
    Ok(())
}

/// A new path next to `path`, so that it can be renamed to it.
fn sibling(path: &Path, kind: &str) -> Result<PathBuf> {
    let name = path.file_name().context("`http.web_dir` needs a name")?;
    let mut name = name.to_os_string();
    name.push(format!(".{kind}.{}", Uuid::new_v4()));
    Ok(path.with_file_name(name))
}

fn swap(staging: &Path, web_dir: &Path) -> Result<()> {
    let old = sibling(web_dir, "old")?;
    let had_old = web_dir.exists();
    let failed = || format!("cannot replace {}", web_dir.display());
    if had_old {
        fs::rename(web_dir, &old).with_context(failed)?;
    }
    if let Err(error) = fs::rename(staging, web_dir) {
        if had_old {
            fs::rename(&old, web_dir).with_context(failed)?;
        }
        return Err(error).with_context(failed);
    }
    if had_old {
        fs::remove_dir_all(&old).with_context(|| format!("cannot remove {}", old.display()))?;
    }
    Ok(())
}

fn unpack(zip: &[u8], target: &Path) -> Result<usize> {
    let mut archive = ZipArchive::new(Cursor::new(zip)).context("this is not a zip file")?;
    if archive.len() > MAX_FILES {
        bail!("the zip file has more than {MAX_FILES} files");
    }
    // Check every name before writing anything.
    let mut paths = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index)?;
        let path = safe_path(entry.name());
        match path {
            Some(path) if !entry.is_symlink() => paths.push(path),
            _ => bail!("the zip file has an unsafe entry: {}", entry.name()),
        }
    }
    fs::create_dir_all(target).with_context(|| format!("cannot create {}", target.display()))?;
    let (mut files, mut remaining) = (0, MAX_UNPACKED_BYTES);
    for (index, path) in paths.iter().enumerate() {
        let entry = archive.by_index(index)?;
        let path = target.join(path);
        if entry.is_dir() {
            fs::create_dir_all(&path)?;
            continue;
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file =
            File::create_new(&path).with_context(|| format!("cannot create {}", path.display()))?;
        // One more byte tells a file that fits from one that is too large.
        let written = std::io::copy(&mut entry.take(remaining + 1), &mut file)?;
        remaining = remaining
            .checked_sub(written)
            .context("the zip file unpacks to too much data")?;
        files += 1;
    }
    Ok(files)
}

/// `None` for anything that could end up outside of the folder.
fn safe_path(name: &str) -> Option<PathBuf> {
    if name.contains(['\\', '\0', ':']) {
        return None; // separators and drives on Windows
    }
    let path = Path::new(name);
    let mut components = path.components().peekable();
    components.peek()?;
    components
        .all(|component| matches!(component, Component::Normal(_)))
        .then(|| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;

    fn zip(files: &[(&str, &str)]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, content) in files {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(content.as_bytes()).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    fn entries(dir: &Path) -> Vec<String> {
        let entries = fs::read_dir(dir).unwrap();
        let mut names: Vec<_> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_bundle_replaces_the_old_one() {
        let dir = tempfile::tempdir().unwrap();
        let web = dir.path().join("deep/web");
        let first = zip(&[(INDEX, "1"), ("assets/old.js", "x")]);
        assert_eq!(install(&first, &web).unwrap(), 2);
        let second = zip(&[(INDEX, "2"), ("assets/new.js", "y")]);
        install(&second, &web).unwrap();
        assert_eq!(fs::read_to_string(web.join(INDEX)).unwrap(), "2");
        assert_eq!(entries(&web.join("assets")), ["new.js"]);
        assert_eq!(entries(web.parent().unwrap()), ["web"]);
    }

    #[test]
    fn unsafe_and_unrelated_archives_change_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let web = dir.path().join("web");
        install(&zip(&[(INDEX, "good")]), &web).unwrap();
        for name in [
            "../evil.txt",
            "a/../../evil.txt",
            "/evil.txt",
            "..\\evil.txt",
            "C:/evil.txt",
        ] {
            let error = install(&zip(&[(INDEX, "bad"), (name, "x")]), &web).unwrap_err();
            assert!(error.to_string().contains("unsafe"), "{name}: {error}");
        }
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default();
        writer.add_symlink(INDEX, "/etc/passwd", options).unwrap();
        let link = writer.finish().unwrap().into_inner();
        let wrapped = zip(&[("dist/index.html", "x")]);
        for archive in [link, wrapped, b"no zip".to_vec()] {
            assert!(install(&archive, &web).is_err());
        }
        assert_eq!(fs::read_to_string(web.join(INDEX)).unwrap(), "good");
        assert_eq!(entries(dir.path()), ["web"]);
    }

    #[test]
    fn other_folders_are_never_replaced() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("thesis.txt"), "x").unwrap();
        let error = install(&zip(&[(INDEX, "x")]), dir.path()).unwrap_err();
        assert!(error.to_string().contains("http.web_dir"));
        assert_eq!(entries(dir.path()), ["thesis.txt"]);
    }
}
