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

/// The application state of a registered migration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationStatus {
    /// Monotonic migration version identifier.
    pub version: &'static str,
    /// Human-readable migration name.
    pub name: &'static str,
    /// Unix timestamp when the migration was applied, or `None` if pending.
    pub applied_at: Option<i64>,
}

async fn ensure_migration_ledger(db: &dyn Database) -> Result<()> {
    let sql = match db.dialect() {
        SqlDialect::Sqlite => {
            "CREATE TABLE IF NOT EXISTS forge_migrations (
                version TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                applied_at INTEGER NOT NULL DEFAULT (unixepoch())
            );"
        }
        SqlDialect::Postgres => {
            "CREATE TABLE IF NOT EXISTS forge_migrations (
                version TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                applied_at BIGINT NOT NULL DEFAULT (EXTRACT(EPOCH FROM CURRENT_TIMESTAMP)::BIGINT)
            );"
        }
        SqlDialect::Mysql => {
            "CREATE TABLE IF NOT EXISTS forge_migrations (
                version VARCHAR(64) PRIMARY KEY NOT NULL,
                name VARCHAR(255) NOT NULL,
                applied_at BIGINT NOT NULL DEFAULT 0
            );"
        }
    };
    db.execute_batch(sql).await
}

/// Reports registered migrations as applied or pending, creating the ledger if needed.
pub async fn migration_status(
    db: &dyn Database,
    migrations: &[Migration],
) -> Result<Vec<MigrationStatus>> {
    ensure_migration_ledger(db).await?;
    let rows = db
        .query("SELECT version, applied_at FROM forge_migrations", &[])
        .await?;
    let applied: std::collections::BTreeMap<String, i64> = rows
        .iter()
        .filter_map(|row| Some((row.text("version").ok()?, row.opt_i64("applied_at").ok()??)))
        .collect();

    Ok(migrations
        .iter()
        .map(|migration| MigrationStatus {
            version: migration.version,
            name: migration.name,
            applied_at: applied.get(migration.version).copied(),
        })
        .collect())
}

/// Applies all unapplied [`Migration`] entries in order, recording versions in `forge_migrations`.
pub async fn run_migrations(db: &dyn Database, migrations: &[Migration]) -> Result<usize> {
    ensure_migration_ledger(db).await?;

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
        let insert_sql = match db.dialect() {
            SqlDialect::Sqlite => {
                "INSERT INTO forge_migrations (version, name, applied_at) VALUES (?, ?, unixepoch())"
            }
            SqlDialect::Postgres => {
                "INSERT INTO forge_migrations (version, name, applied_at) VALUES (?, ?, EXTRACT(EPOCH FROM CURRENT_TIMESTAMP)::BIGINT)"
            }
            SqlDialect::Mysql => {
                "INSERT INTO forge_migrations (version, name, applied_at) VALUES (?, ?, UNIX_TIMESTAMP())"
            }
        };
        db.execute(
            insert_sql,
            &[SqlValue::from(m.version), SqlValue::from(m.name)],
        )
        .await?;
        count += 1;
    }

    Ok(count)
}

/// Destructively drops every user table, view, trigger, and virtual table.
///
/// This permanently deletes all database data. Objects in external object storage are untouched.
pub async fn drop_all_tables(db: &dyn Database) -> Result<usize> {
    match db.dialect() {
        SqlDialect::Sqlite => drop_sqlite_objects(db).await,
        SqlDialect::Postgres => drop_postgres_objects(db).await,
        SqlDialect::Mysql => drop_mysql_objects(db).await,
    }
}

async fn drop_sqlite_objects(db: &dyn Database) -> Result<usize> {
    db.execute_batch("PRAGMA foreign_keys = OFF;").await?;
    let dropped = async {
        let mut count = 0usize;
        let objects = db
            .query(
                "SELECT type, name, sql FROM sqlite_master
                 WHERE type IN ('view', 'trigger', 'table')
                   AND name NOT LIKE 'sqlite_%'",
                &[],
            )
            .await?;

        for object_type in ["view", "trigger"] {
            for object in objects.iter().filter(|row| {
                row.text("type")
                    .is_ok_and(|value| value.eq_ignore_ascii_case(object_type))
            }) {
                let name = object.text("name")?;
                db.execute_batch(&format!(
                    "DROP {} IF EXISTS {};",
                    object_type.to_ascii_uppercase(),
                    quote_double_quoted_identifier(&name)
                ))
                .await?;
                count = count.saturating_add(1);
            }
        }

        for object in objects.iter().filter(|row| {
            row.text("type")
                .is_ok_and(|value| value.eq_ignore_ascii_case("table"))
                && row.opt_text("sql").ok().flatten().is_some_and(|sql| {
                    sql.trim_start()
                        .to_ascii_uppercase()
                        .starts_with("CREATE VIRTUAL TABLE")
                })
        }) {
            let name = object.text("name")?;
            db.execute_batch(&format!(
                "DROP TABLE IF EXISTS {};",
                quote_double_quoted_identifier(&name)
            ))
            .await?;
            count = count.saturating_add(1);
        }

        // Dropping virtual tables also removes their shadow tables, so enumerate again.
        let tables = db
            .query(
                "SELECT name FROM sqlite_master
                 WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
                &[],
            )
            .await?;
        for table in tables {
            let name = table.text("name")?;
            db.execute_batch(&format!(
                "DROP TABLE IF EXISTS {};",
                quote_double_quoted_identifier(&name)
            ))
            .await?;
            count = count.saturating_add(1);
        }
        Ok(count)
    }
    .await;
    let restore = db.execute_batch("PRAGMA foreign_keys = ON;").await;
    match (dropped, restore) {
        (Ok(count), Ok(())) => Ok(count),
        (Err(error), _) => Err(error),
        (Ok(_), Err(error)) => Err(error),
    }
}

async fn drop_postgres_objects(db: &dyn Database) -> Result<usize> {
    let objects = db
        .query(
            "SELECT table_name, table_type FROM information_schema.tables
             WHERE table_schema = current_schema()
               AND table_type IN ('BASE TABLE', 'VIEW')
             ORDER BY CASE WHEN table_type = 'VIEW' THEN 0 ELSE 1 END",
            &[],
        )
        .await?;
    let mut count = 0usize;
    for object in objects {
        let name = object.text("table_name")?;
        let object_type = object.text("table_type")?;
        let kind = if object_type.eq_ignore_ascii_case("VIEW") {
            "VIEW"
        } else {
            "TABLE"
        };
        db.execute_batch(&format!(
            "DROP {kind} IF EXISTS {} CASCADE;",
            quote_double_quoted_identifier(&name)
        ))
        .await?;
        count = count.saturating_add(1);
    }
    Ok(count)
}

async fn drop_mysql_objects(db: &dyn Database) -> Result<usize> {
    db.execute_batch("SET FOREIGN_KEY_CHECKS = 0;").await?;
    let dropped = async {
        let objects = db
            .query(
                "SELECT TABLE_NAME AS table_name, TABLE_TYPE AS table_type
                 FROM information_schema.TABLES
                 WHERE TABLE_SCHEMA = DATABASE()
                   AND TABLE_TYPE IN ('BASE TABLE', 'VIEW')",
                &[],
            )
            .await?;
        let mut count = 0usize;
        for object in objects {
            let name = object.text("table_name")?;
            let object_type = object.text("table_type")?;
            let kind = if object_type.eq_ignore_ascii_case("VIEW") {
                "VIEW"
            } else {
                "TABLE"
            };
            db.execute_batch(&format!(
                "DROP {kind} IF EXISTS {};",
                quote_backtick_identifier(&name)
            ))
            .await?;
            count = count.saturating_add(1);
        }
        Ok(count)
    }
    .await;
    let restore = db.execute_batch("SET FOREIGN_KEY_CHECKS = 1;").await;
    match (dropped, restore) {
        (Ok(count), Ok(())) => Ok(count),
        (Err(error), _) => Err(error),
        (Ok(_), Err(error)) => Err(error),
    }
}

fn quote_double_quoted_identifier(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

fn quote_backtick_identifier(identifier: &str) -> String {
    format!("`{}`", identifier.replace('`', "``"))
}

#[cfg(all(test, feature = "native-sqlite"))]
mod tests {
    use super::{Migration, MigrationStatus, drop_all_tables, migration_status, run_migrations};
    use crate::db::Database;
    use crate::db::sqlite::SqliteDatabase;
    use crate::error::Result;

    const MIGRATIONS: &[Migration] = &[
        Migration {
            version: "0001",
            name: "records",
            sqlite_sql: "CREATE TABLE records (id INTEGER PRIMARY KEY, body TEXT NOT NULL);",
            postgres_sql: None,
            mysql_sql: None,
        },
        Migration {
            version: "0002",
            name: "search view and trigger",
            sqlite_sql: "CREATE VIRTUAL TABLE records_fts USING fts5(body);
                CREATE TRIGGER records_ai AFTER INSERT ON records BEGIN
                    INSERT INTO records_fts(rowid, body) VALUES (new.id, new.body);
                END;
                CREATE VIEW records_view AS SELECT id, body FROM records;",
            postgres_sql: None,
            mysql_sql: None,
        },
    ];

    #[tokio::test]
    async fn migration_status_reports_applied_and_pending() -> Result<()> {
        let db = SqliteDatabase::in_memory()?;
        let pending = migration_status(&db, MIGRATIONS).await?;
        assert_eq!(
            pending,
            vec![
                MigrationStatus {
                    version: "0001",
                    name: "records",
                    applied_at: None,
                },
                MigrationStatus {
                    version: "0002",
                    name: "search view and trigger",
                    applied_at: None,
                },
            ]
        );

        assert_eq!(run_migrations(&db, &MIGRATIONS[..1]).await?, 1);
        let status = migration_status(&db, MIGRATIONS).await?;
        assert!(status[0].applied_at.is_some());
        assert_eq!(status[1].applied_at, None);
        Ok(())
    }

    #[tokio::test]
    async fn dropping_tables_removes_virtual_tables_views_and_triggers_before_reapplying()
    -> Result<()> {
        let db = SqliteDatabase::in_memory()?;
        assert_eq!(run_migrations(&db, MIGRATIONS).await?, 2);

        let dropped = drop_all_tables(&db).await?;
        assert_eq!(dropped, 5);
        assert_eq!(run_migrations(&db, MIGRATIONS).await?, 2);
        let objects = db
            .query(
                "SELECT name FROM sqlite_master
                 WHERE name IN ('records', 'records_fts', 'records_ai', 'records_view', 'forge_migrations')",
                &[],
            )
            .await?;
        assert_eq!(objects.len(), 5);
        Ok(())
    }
}
