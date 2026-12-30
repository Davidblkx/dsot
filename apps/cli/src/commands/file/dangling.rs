use anyhow::{Result, bail};
use clap::Args;
use dsot_core::files::{
    DanglingFileRef, DanglingFilesReport, DeleteDanglingReport, delete_dangling_files,
    find_dangling_files,
};
use serde_json::json;

use super::FileSession;
use crate::context::Context;

#[derive(Debug, Args)]
pub struct DanglingArgs {
    /// Name of a managed local volume; all of them if omitted.
    #[arg(long, value_name = "NAME")]
    volume: Option<String>,
    /// Delete the files for good, instead of only listing them.
    #[arg(long)]
    delete: bool,
}

pub fn run(args: &DanglingArgs, context: &Context, session: &FileSession) -> Result<()> {
    let found = find_dangling_files(&session.storage, args.volume.as_deref())?;
    for skipped in &found.volumes_skipped {
        eprintln!("warning: skipped {}: {}", skipped.volume, skipped.reason);
    }
    if !args.delete {
        return context.output.emit(&found, || describe(&found));
    }
    let targets: Vec<_> = found
        .files
        .iter()
        .map(|file| DanglingFileRef {
            volume: file.volume.clone(),
            relative_path: file.relative_path.clone(),
        })
        .collect();
    let deleted = delete_dangling_files(&session.storage, &targets)?;
    let report = json!({ "found": found, "deleted": deleted });
    context
        .output
        .emit(&report, || describe_deleted(&found, &deleted))?;
    if !deleted.skipped.is_empty() {
        bail!("{} file(s) were not deleted", deleted.skipped.len());
    }
    Ok(())
}

fn describe(report: &DanglingFilesReport) -> String {
    if report.files.is_empty() {
        return "no dangling files".to_string();
    }
    format!(
        "{}\n{} files, {} bytes\n\
         Files that were never scanned are listed too: run `dsot file scan` first to keep them.\n\
         Delete all of them with `dsot file dangling --delete`.",
        list(report),
        report.files.len(),
        report.total_bytes
    )
}

fn describe_deleted(found: &DanglingFilesReport, deleted: &DeleteDanglingReport) -> String {
    let mut lines = Vec::new();
    if !found.files.is_empty() {
        lines.push(list(found));
    }
    lines.push(format!(
        "{} deleted, {} bytes freed",
        deleted.deleted_count, deleted.freed_bytes
    ));
    let skipped = deleted.skipped.iter();
    lines.extend(skipped.map(|reason| format!("kept {reason}")));
    lines.join("\n")
}

fn list(report: &DanglingFilesReport) -> String {
    let files = report.files.iter();
    let lines = files.map(|f| format!("{}/{} ({} bytes)", f.volume, f.relative_path, f.size_bytes));
    lines.collect::<Vec<_>>().join("\n")
}
