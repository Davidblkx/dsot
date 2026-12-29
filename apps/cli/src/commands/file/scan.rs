use anyhow::Result;
use clap::Args;
use dsot_core::files::{ScanOptions, ScanReport, scan_volumes};

use super::FileSession;
use crate::context::Context;

#[derive(Debug, Args)]
pub struct ScanArgs {
    /// Names of local volumes; all of them if omitted.
    volumes: Vec<String>,
    /// Forget the files of a volume that is now empty or lost its
    /// `.dsot-volume` marker, instead of assuming that it is not mounted.
    #[arg(long)]
    force_prune: bool,
}

pub fn run(args: &ScanArgs, context: &Context, session: &FileSession) -> Result<()> {
    let options = ScanOptions {
        force_prune: args.force_prune,
    };
    let report = scan_volumes(&session.storage, &args.volumes, options)?;
    context.output.emit(&report, || describe(&report))
}

fn describe(report: &ScanReport) -> String {
    let mut lines = vec![format!(
        "{} files: {} added, {} updated, {} unchanged; {} removed",
        report.scanned, report.added, report.updated, report.unchanged, report.pruned
    )];
    if report.inbox_queued > 0 {
        lines.push(format!(
            "{} without usable tags are waiting in `dsot inbox list`",
            report.inbox_queued
        ));
    }
    for skipped in &report.volumes_skipped {
        lines.push(format!("skipped {}: {}", skipped.volume, skipped.reason));
    }
    for error in &report.errors {
        lines.push(format!("cannot read {}: {}", error.path, error.error));
    }
    lines.join("\n")
}
