use anyhow::Result;
use clap::{Subcommand, ValueEnum};
use dsot_core::model::{EntityId, InboxItem, InboxKind, InboxStatus};

use super::{delete, print_list, save};
use crate::context::Context;

#[derive(Debug, Subcommand)]
pub enum InboxCommand {
    /// Capture something to deal with later.
    Add {
        content: String,
        /// artist, release, track, link, file or note
        #[arg(long, default_value = "note")]
        kind: String,
    },
    /// List inbox items.
    List {
        #[arg(long, value_enum, default_value_t = StatusFilter::Pending)]
        status: StatusFilter,
    },
    /// Mark as resolved to a library entity.
    Resolve { id: EntityId, target_id: EntityId },
    /// Mark as impossible to resolve.
    Fail { id: EntityId },
    /// Move back to pending.
    Reopen { id: EntityId },
    /// Delete an item.
    Delete { id: EntityId },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum StatusFilter {
    Pending,
    Resolved,
    Failed,
    All,
}

impl StatusFilter {
    const fn status(self) -> Option<InboxStatus> {
        match self {
            Self::Pending => Some(InboxStatus::Pending),
            Self::Resolved => Some(InboxStatus::Resolved),
            Self::Failed => Some(InboxStatus::Failed),
            Self::All => None,
        }
    }
}

pub fn line(item: &InboxItem) -> String {
    let target = item.resolved_id;
    let target = target.map_or_else(String::new, |id| format!(" -> {id}"));
    let InboxItem {
        id,
        status,
        kind,
        content,
        ..
    } = item;
    format!("{id}  [{status}] {kind}: {content}{target}")
}

pub fn run(command: InboxCommand, context: &Context) -> Result<()> {
    match command {
        InboxCommand::Add { content, kind } => {
            let kind = InboxKind::from_str_lossless(&kind.to_lowercase());
            save(context, "added", &InboxItem::new(kind, content), line)
        }
        InboxCommand::List { status } => {
            let mut store = context.open_store()?;
            let items = store.library().inbox(status.status().as_ref())?;
            print_list(context, &items, line)
        }
        InboxCommand::Resolve { id, target_id } => {
            update(context, id, |item| item.resolve(target_id))
        }
        InboxCommand::Fail { id } => update(context, id, InboxItem::mark_failed),
        InboxCommand::Reopen { id } => update(context, id, InboxItem::reopen),
        InboxCommand::Delete { id } => delete::<InboxItem>(context, id),
    }
}

fn update(context: &Context, id: EntityId, change: impl FnOnce(&mut InboxItem)) -> Result<()> {
    let mut item: InboxItem = context.open_store()?.library().require(id)?;
    change(&mut item);
    save(context, "updated", &item, line)
}
