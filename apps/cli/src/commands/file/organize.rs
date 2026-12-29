use anyhow::{Result, bail};
use clap::Args;
use dsot_core::config::DEFAULT_VOLUME;
use dsot_core::files::{OrganizeOptions, OrganizeReport, organize_volume};

use super::FileSession;
use crate::context::Context;

#[derive(Debug, Args)]
pub struct OrganizeArgs {
    /// Name of a managed volume.
    #[arg(default_value = DEFAULT_VOLUME)]
    volume: String,
    /// Only show what would be moved.
    #[arg(long)]
    dry_run: bool,
}

pub fn run(args: &OrganizeArgs, context: &Context, session: &FileSession) -> Result<()> {
    let options = OrganizeOptions {
        dry_run: args.dry_run,
    };
    let report = organize_volume(&session.storage, &args.volume, options)?;
    let describe = || describe(&report, args.dry_run);
    context.output.emit(&report, describe)?;
    if !report.errors.is_empty() {
        bail!("{} file(s) failed", report.errors.len());
    }
    Ok(())
}

fn describe(report: &OrganizeReport, dry_run: bool) -> String {
    let mut lines = Vec::new();
    if dry_run {
        let moves = report.planned.iter();
        lines.extend(moves.map(|m| format!("{} -> {}", m.from, m.to)));
        lines.push(format!(
            "{} to move, {} unchanged",
            report.planned.len(),
            report.unchanged
        ));
    } else {
        lines.push(format!(
            "{} moved, {} unchanged; {} empty folders removed",
            report.moved, report.unchanged, report.removed_dirs
        ));
    }
    for error in &report.errors {
        lines.push(format!("failed {}: {}", error.item, error.reason));
    }
    lines.join("\n")
}
