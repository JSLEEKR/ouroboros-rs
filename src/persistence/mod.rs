//! Event store persistence — SQLite-backed event sourcing.

mod sqlite;

pub use sqlite::SqliteEventStore;
