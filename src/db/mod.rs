//! Runtime-neutral database trait, value types, and forward-only SQL migrations.

use std::collections::BTreeMap;

use crate::error::{ForgeError, Result};

#[cfg(feature = "native-sqlite")]
pub mod sqlite;

#[cfg(feature = "workers")]
pub mod d1;

/// SQL dialect supported by the database seam.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqlDialect {
    /// SQLite / Cloudflare D1 (`?` placeholders).
    Sqlite,
    /// PostgreSQL (`$1` placeholders).
    Postgres,
    /// MySQL / MariaDB (`?` placeholders).
    Mysql,
}

/// Typed SQL parameter / column value.
#[derive(Debug, Clone, PartialEq)]
pub enum SqlValue {
    /// SQL `NULL`.
    Null,
    /// 64-bit signed integer.
    Integer(i64),
    /// 64-bit floating-point number.
    Real(f64),
    /// UTF-8 text string.
    Text(String),
    /// Raw binary blob.
    Blob(Vec<u8>),
}

impl From<i64> for SqlValue {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

impl From<i32> for SqlValue {
    fn from(value: i32) -> Self {
        Self::Integer(i64::from(value))
    }
}

impl From<bool> for SqlValue {
    fn from(value: bool) -> Self {
        Self::Integer(i64::from(value))
    }
}

impl From<f64> for SqlValue {
    fn from(value: f64) -> Self {
        Self::Real(value)
    }
}

impl From<String> for SqlValue {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<&str> for SqlValue {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl From<Vec<u8>> for SqlValue {
    fn from(value: Vec<u8>) -> Self {
        Self::Blob(value)
    }
}

impl<T: Into<SqlValue>> From<Option<T>> for SqlValue {
    fn from(value: Option<T>) -> Self {
        match value {
            Some(v) => v.into(),
            None => Self::Null,
        }
    }
}

/// A single row returned by a [`Database`] query.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    columns: BTreeMap<String, SqlValue>,
}

impl Row {
    /// Creates a new empty row.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a column value.
    pub fn insert(&mut self, name: impl Into<String>, value: SqlValue) {
        self.columns.insert(name.into(), value);
    }

    /// Returns a raw column value by name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&SqlValue> {
        self.columns.get(name)
    }

    /// Reads a required UTF-8 text column.
    pub fn text(&self, name: &str) -> Result<String> {
        match self.columns.get(name) {
            Some(SqlValue::Text(s)) => Ok(s.clone()),
            Some(other) => Err(ForgeError::Internal(format!(
                "column `{name}` expected text, got {other:?}"
            ))),
            None => Err(ForgeError::Internal(format!("missing column `{name}`"))),
        }
    }

    /// Reads an optional UTF-8 text column.
    pub fn opt_text(&self, name: &str) -> Result<Option<String>> {
        match self.columns.get(name) {
            Some(SqlValue::Text(s)) => Ok(Some(s.clone())),
            Some(SqlValue::Null) | None => Ok(None),
            Some(other) => Err(ForgeError::Internal(format!(
                "column `{name}` expected opt text, got {other:?}"
            ))),
        }
    }

    /// Reads a required 64-bit integer column.
    pub fn i64(&self, name: &str) -> Result<i64> {
        match self.columns.get(name) {
            Some(SqlValue::Integer(n)) => Ok(*n),
            Some(SqlValue::Real(f)) => Ok(*f as i64),
            Some(other) => Err(ForgeError::Internal(format!(
                "column `{name}` expected integer, got {other:?}"
            ))),
            None => Err(ForgeError::Internal(format!("missing column `{name}`"))),
        }
    }

    /// Reads an optional 64-bit integer column.
    pub fn opt_i64(&self, name: &str) -> Result<Option<i64>> {
        match self.columns.get(name) {
            Some(SqlValue::Integer(n)) => Ok(Some(*n)),
            Some(SqlValue::Real(f)) => Ok(Some(*f as i64)),
            Some(SqlValue::Null) | None => Ok(None),
            Some(other) => Err(ForgeError::Internal(format!(
                "column `{name}` expected opt integer, got {other:?}"
            ))),
        }
    }

    /// Reads a boolean column (stored as `0`/`1` integer).
    pub fn bool(&self, name: &str) -> Result<bool> {
        Ok(self.i64(name)? != 0)
    }
}

/// Converts a database [`Row`] into a typed domain struct.
pub trait FromRow: Sized {
    /// Parses `row` into `Self`.
    fn from_row(row: &Row) -> Result<Self>;
}

/// Runtime-neutral async SQL database interface.
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
pub trait Database: Send + Sync {
    /// Returns the active [`SqlDialect`].
    fn dialect(&self) -> SqlDialect;

    /// Executes a SELECT query and returns all matching rows.
    async fn query(&self, sql: &str, params: &[SqlValue]) -> Result<Vec<Row>>;

    /// Executes a SELECT query and returns at most one row.
    async fn query_one(&self, sql: &str, params: &[SqlValue]) -> Result<Option<Row>> {
        let mut rows = self.query(sql, params).await?;
        Ok(rows.drain(..).next())
    }

    /// Executes an INSERT/UPDATE/DELETE statement and returns affected row count.
    async fn execute(&self, sql: &str, params: &[SqlValue]) -> Result<u64>;

    /// Executes a DDL or multi-statement migration script.
    async fn execute_batch(&self, sql: &str) -> Result<()>;
}

/// Forward-only embedded SQL migration carrying dialect-specific SQL.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    /// Monotonic version identifier (e.g. `"0001"`).
    pub version: &'static str,
    /// Human-readable migration name.
    pub name: &'static str,
    /// SQLite / Cloudflare D1 SQL script.
    pub sqlite_sql: &'static str,
    /// PostgreSQL SQL script (for Milestone H multi-dialect parity).
    pub postgres_sql: Option<&'static str>,
    /// MySQL / MariaDB SQL script (for Milestone H multi-dialect parity).
    pub mysql_sql: Option<&'static str>,
}

/// Applies all unapplied [`Migration`] entries in order, recording versions in `forge_migrations`.
pub async fn run_migrations(db: &dyn Database, migrations: &[Migration]) -> Result<usize> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS forge_migrations (
            version TEXT PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            applied_at INTEGER NOT NULL DEFAULT (unixepoch())
        );",
    )
    .await?;

    let existing = db
        .query("SELECT version FROM forge_migrations", &[])
        .await?;
    let applied: std::collections::BTreeSet<String> = existing
        .iter()
        .filter_map(|r| r.text("version").ok())
        .collect();

    let mut count = 0usize;
    for m in migrations {
        if applied.contains(m.version) {
            continue;
        }
        let sql = match db.dialect() {
            SqlDialect::Sqlite => m.sqlite_sql,
            SqlDialect::Postgres => m.postgres_sql.ok_or_else(|| {
                ForgeError::Internal(format!("migration `{}` has no PostgreSQL SQL", m.version))
            })?,
            SqlDialect::Mysql => m.mysql_sql.ok_or_else(|| {
                ForgeError::Internal(format!("migration `{}` has no MySQL SQL", m.version))
            })?,
        };
        db.execute_batch(sql).await?;
        db.execute(
            "INSERT INTO forge_migrations (version, name) VALUES (?, ?)",
            &[SqlValue::from(m.version), SqlValue::from(m.name)],
        )
        .await?;
        count += 1;
    }

    Ok(count)
}
