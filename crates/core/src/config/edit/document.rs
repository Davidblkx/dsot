//! Edits a TOML text without touching anything else in it.

use std::path::{Path, PathBuf};

use toml_edit::{Array, DocumentMut, Item, Table, TableLike, Value};
use uuid::Uuid;

use crate::config::{LogLevel, Secret, StorageMode};
use crate::error::{DsotError, Result};

pub(super) struct Document {
    toml: DocumentMut,
    /// Stands for removed settings. Removing them right away would also remove
    /// the comments above, which may be about something else.
    marker: String,
}

/// A table whose settings are changed.
pub(super) struct Section<'a> {
    table: &'a mut dyn TableLike,
    marker: &'a str,
    /// Written on a single line.
    is_inline: bool,
}

impl Document {
    pub fn parse(path: &Path, text: &str) -> Result<Self> {
        let toml = text.parse().map_err(|error| DsotError::ConfigSyntax {
            path: path.to_path_buf(),
            message: format!("{error}"),
        })?;
        Ok(Self {
            toml,
            marker: format!("dsot-removed-{}", Uuid::new_v4().simple()),
        })
    }

    /// The table at `path`, which is created if necessary.
    pub fn section(&mut self, path: &[&str]) -> Result<Section<'_>> {
        let mut table: &mut dyn TableLike = self.toml.as_table_mut();
        let mut is_inline = false;
        for key in path {
            let item = table.entry(key).or_insert_with(new_table);
            is_inline |= item.is_inline_table();
            table = item.as_table_like_mut().ok_or_else(|| {
                DsotError::ConfigRejected(format!("`{}` is not a table", path.join(".")))
            })?;
        }
        Ok(Section {
            table,
            marker: &self.marker,
            is_inline,
        })
    }

    /// The storage called `name`, which exists from now on even if it has no
    /// settings.
    pub fn storage(&mut self, kind: &str, name: &str) -> Result<Section<'_>> {
        let parent = self.section(&["storage", kind])?;
        if !parent.is_inline && !parent.table.contains_key(name) {
            let mut table = Table::new();
            table.decor_mut().set_prefix("\n");
            parent.table.insert(name, Item::Table(table));
        }
        self.section(&["storage", kind, name])
    }

    pub fn finish(self) -> String {
        let text = self.toml.to_string();
        if !text.contains(&self.marker) {
            return text;
        }
        let removed_table = format!("{} =", self.marker);
        let mut kept: Vec<&str> = Vec::new();
        for line in text.split_inclusive('\n') {
            if line.starts_with(&removed_table) {
                kept.pop(); // its header
            } else if !line.contains(&self.marker) {
                kept.push(line);
            }
        }
        kept.concat()
    }
}

/// Only shows up in the text once it has settings.
fn new_table() -> Item {
    let mut table = Table::new();
    table.set_implicit(true);
    table.decor_mut().set_prefix("\n");
    Item::Table(table)
}

impl Section<'_> {
    pub fn set<T: ToToml>(&mut self, key: &str, value: Option<&T>) -> Result<()> {
        if let Some(value) = value {
            let value = value.to_toml()?;
            self.put(key, value);
        }
        Ok(())
    }

    /// Like [`Self::set`] for a setting that can be unset.
    pub fn set_or_clear<T: ToToml>(&mut self, key: &str, value: Option<&Option<T>>) -> Result<()> {
        match value {
            Some(None) => self.clear(key),
            Some(Some(value)) => self.set(key, Some(value))?,
            None => {}
        }
        Ok(())
    }

    /// Like [`Self::set_or_clear`], ignoring what stands for a hidden secret.
    pub fn set_secret(&mut self, key: &str, value: Option<&Option<Secret>>) -> Result<()> {
        match value {
            Some(Some(secret)) if secret.is_placeholder() => Ok(()),
            value => self.set_or_clear(key, value),
        }
    }

    fn put(&mut self, key: &str, value: Value) {
        match self.table.get_mut(key).and_then(Item::as_value_mut) {
            // Replacing only the value keeps the comments around it.
            Some(old) => {
                let decor = old.decor().clone();
                *old = value;
                *old.decor_mut() = decor;
            }
            None => {
                self.table.insert(key, Item::Value(value));
            }
        }
    }

    fn clear(&mut self, key: &str) {
        if !self.table.contains_key(key) {
            return;
        }
        if self.is_inline {
            self.table.remove(key);
        } else {
            self.put(key, Value::from(self.marker));
        }
    }

    /// Remove a table below this one. `false` if there is none.
    pub fn remove_table(&mut self, name: &str) -> bool {
        match self.table.get_mut(name) {
            None => return false,
            Some(Item::Table(table)) if !table.is_dotted() && !table.is_implicit() => {
                table.clear();
                table.insert(self.marker, Item::Value(Value::from(true)));
            }
            Some(_) => {
                self.table.remove(name);
            }
        }
        true
    }
}

pub(super) trait ToToml {
    fn to_toml(&self) -> Result<Value>;
}

impl ToToml for bool {
    fn to_toml(&self) -> Result<Value> {
        Ok((*self).into())
    }
}

impl ToToml for u16 {
    fn to_toml(&self) -> Result<Value> {
        Ok(i64::from(*self).into())
    }
}

impl ToToml for u64 {
    fn to_toml(&self) -> Result<Value> {
        let number = i64::try_from(*self);
        let number =
            number.map_err(|_| DsotError::ConfigRejected(format!("{self} is too large")))?;
        Ok(number.into())
    }
}

impl ToToml for String {
    fn to_toml(&self) -> Result<Value> {
        Ok(self.as_str().into())
    }
}

impl ToToml for Vec<String> {
    fn to_toml(&self) -> Result<Value> {
        Ok(self.iter().map(String::as_str).collect::<Array>().into())
    }
}

impl ToToml for PathBuf {
    fn to_toml(&self) -> Result<Value> {
        let text = self.to_str().ok_or_else(|| {
            DsotError::ConfigRejected(format!("{} is not valid UTF-8", self.display()))
        })?;
        Ok(text.into())
    }
}

impl ToToml for Secret {
    fn to_toml(&self) -> Result<Value> {
        Ok(self.expose().into())
    }
}

impl ToToml for LogLevel {
    fn to_toml(&self) -> Result<Value> {
        Ok(self.as_str().into())
    }
}

impl ToToml for StorageMode {
    fn to_toml(&self) -> Result<Value> {
        Ok(self.as_str().into())
    }
}
