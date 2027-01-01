//! One module per top-level command.

pub mod album;
pub mod artist;
pub mod catalog;
pub mod composer;
pub mod config;
pub mod device;
mod edition;
pub mod file;
mod format;
pub mod http;
pub mod inbox;
pub mod init;
pub mod mb;
pub mod play;
pub mod playlist;
pub mod queue;
pub mod recording;
pub mod release;
pub mod release_group;
pub mod search;
pub mod serve;
pub mod storage;
pub mod sync;
pub mod track;
pub mod web;

use anyhow::Result;
use dsot_core::model::EntityId;
use dsot_core::storage::LibraryEntity;
use serde::Serialize;

use crate::context::Context;

/// Save an entity and print it.
fn save<E: LibraryEntity + Serialize>(
    context: &Context,
    verb: &str,
    entity: &E,
    line: fn(&E) -> String,
) -> Result<()> {
    context.open_store()?.library().put(entity)?;
    context
        .output
        .emit(entity, || format!("{verb} {} {}", E::LABEL, line(entity)))
}

fn delete<E: LibraryEntity>(context: &Context, id: EntityId) -> Result<()> {
    context.open_store()?.library().delete::<E>(id)?;
    context
        .output
        .emit(&serde_json::json!({ "deleted": id }), || {
            format!("deleted {} {id}", E::LABEL)
        })
}

fn print_list<E: Serialize>(context: &Context, items: &[E], line: fn(&E) -> String) -> Result<()> {
    context.output.emit(&items, || {
        if items.is_empty() {
            return "nothing found".to_string();
        }
        items.iter().map(line).collect::<Vec<_>>().join("\n")
    })
}

/// Lines describing an entity followed by its children.
fn with_children<C>(header: String, title: &str, children: &[C], line: fn(&C) -> String) -> String {
    let mut lines = vec![header];
    if !children.is_empty() {
        lines.push(format!("{title}:"));
        lines.extend(children.iter().map(|child| format!("  {}", line(child))));
    }
    lines.join("\n")
}

/// `Label: value` lines for the fields that are set.
fn fields(pairs: &[(&str, Option<String>)]) -> String {
    pairs
        .iter()
        .filter_map(|(name, value)| Some(format!("{name}: {}", value.as_ref()?)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// An empty argument clears an optional field.
fn non_empty(value: String) -> Option<String> {
    (!value.trim().is_empty()).then_some(value)
}
