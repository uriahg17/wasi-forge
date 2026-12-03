//! Native SQLite database adapter backed by bundled `rusqlite`.

use std::path::Path;
use std::sync::Mutex;

use rusqlite::types::{ToSqlOutput, ValueRef};
use rusqlite::{Connection, ToSql};

use crate::db::{Database, Row, SqlDialect, SqlValue};
use crate::error::{ForgeError, Result};

/// Native SQLite [`Database`] implementation (thread-safe via `Mutex<Connection>`).
pub struct SqliteDatabase {
    conn: Mutex<Connection>,
}

impl SqliteDatabase {
    /// Opens an in-memory SQLite database with foreign keys enabled.
    pub fn in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()
            .map_err(|e| ForgeError::Internal(format!("sqlite open_in_memory failed: {e}")))?;
        configure_connection(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Opens or creates a file-backed SQLite database with WAL and foreign keys enabled.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let conn = Connection::open(path.as_ref())
            .map_err(|e| ForgeError::Internal(format!("sqlite open failed: {e}")))?;
        configure_connection(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }
}

fn configure_connection(conn: &Connection) -> Result<()> {
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")
        .map_err(|e| ForgeError::Internal(format!("sqlite pragma failed: {e}")))
}

struct SqlParam<'a>(&'a SqlValue);

impl ToSql for SqlParam<'_> {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        match self.0 {
            SqlValue::Null => Ok(ToSqlOutput::Owned(rusqlite::types::Value::Null)),
            SqlValue::Integer(n) => Ok(ToSqlOutput::Owned(rusqlite::types::Value::Integer(*n))),
            SqlValue::Real(f) => Ok(ToSqlOutput::Owned(rusqlite::types::Value::Real(*f))),
            SqlValue::Text(s) => Ok(ToSqlOutput::Borrowed(ValueRef::Text(s.as_bytes()))),
            SqlValue::Blob(b) => Ok(ToSqlOutput::Borrowed(ValueRef::Blob(b.as_slice()))),
        }
    }
}

#[async_trait::async_trait]
impl Database for SqliteDatabase {
    fn dialect(&self) -> SqlDialect {
        SqlDialect::Sqlite
    }

    async fn query(&self, sql: &str, params: &[SqlValue]) -> Result<Vec<Row>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ForgeError::Internal("sqlite mutex poisoned".to_owned()))?;
        let mut stmt = conn
            .prepare(sql)
            .map_err(|e| ForgeError::Internal(format!("sqlite prepare failed: {e}")))?;
        let col_names: Vec<String> = stmt
            .column_names()
            .into_iter()
            .map(ToOwned::to_owned)
            .collect();
        let bound: Vec<SqlParam<'_>> = params.iter().map(SqlParam).collect();
        let refs: Vec<&dyn ToSql> = bound.iter().map(|p| p as &dyn ToSql).collect();

        let mut rows_out = Vec::new();
        let mut rows = stmt
            .query(refs.as_slice())
            .map_err(|e| ForgeError::Internal(format!("sqlite query failed: {e}")))?;
        while let Some(r) = rows
            .next()
            .map_err(|e| ForgeError::Internal(format!("sqlite row step failed: {e}")))?
        {
            let mut row = Row::new();
            for (idx, col) in col_names.iter().enumerate() {
                let val = match r
                    .get_ref(idx)
                    .map_err(|e| ForgeError::Internal(format!("sqlite col `{col}` error: {e}")))?
                {
                    ValueRef::Null => SqlValue::Null,
                    ValueRef::Integer(n) => SqlValue::Integer(n),
                    ValueRef::Real(f) => SqlValue::Real(f),
                    ValueRef::Text(t) => SqlValue::Text(String::from_utf8_lossy(t).into_owned()),
                    ValueRef::Blob(b) => SqlValue::Blob(b.to_vec()),
                };
                row.insert(col.clone(), val);
            }
            rows_out.push(row);
        }
        Ok(rows_out)
    }

    async fn execute(&self, sql: &str, params: &[SqlValue]) -> Result<u64> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ForgeError::Internal("sqlite mutex poisoned".to_owned()))?;
        let bound: Vec<SqlParam<'_>> = params.iter().map(SqlParam).collect();
        let refs: Vec<&dyn ToSql> = bound.iter().map(|p| p as &dyn ToSql).collect();
        let changed = conn
            .execute(sql, refs.as_slice())
            .map_err(|e| ForgeError::Internal(format!("sqlite execute failed: {e}")))?;
        Ok(changed as u64)
    }

    async fn execute_batch(&self, sql: &str) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ForgeError::Internal("sqlite mutex poisoned".to_owned()))?;
        conn.execute_batch(sql)
            .map_err(|e| ForgeError::Internal(format!("sqlite execute_batch failed: {e}")))
    }
}
