//! Single-SQLite local persistence layer.
//!
//! Stores domain tables, SQLite FTS5 search indexes, and the append-only sync
//! operation log in a single SQLite database so mutations, search updates, and
//! sync journaling commit in one atomic ACID transaction.
