//! Cloudflare D1 database adapter (`feature = "workers"`).

use std::collections::BTreeMap;

use wasm_bindgen::JsValue;
use worker::D1Database;

use crate::db::{Database, Row, SqlDialect, SqlValue};
use crate::error::{ForgeError, Result};

/// Wrapper around [`worker::D1Database`] implementing [`Database`].
pub struct D1Adapter {
    db: D1Database,
}

impl D1Adapter {
    /// Wraps a Cloudflare D1 binding.
    #[must_use]
    pub fn new(db: D1Database) -> Self {
        Self { db }
    }
}

fn to_js_values(params: &[SqlValue]) -> Vec<JsValue> {
    params
        .iter()
        .map(|v| match v {
            SqlValue::Null => JsValue::NULL,
            SqlValue::Integer(n) => JsValue::from_f64(*n as f64),
            SqlValue::Real(f) => JsValue::from_f64(*f),
            SqlValue::Text(s) => JsValue::from_str(s),
            SqlValue::Blob(b) => {
                let arr = js_sys::Uint8Array::from(b.as_slice());
                JsValue::from(arr)
            }
        })
        .collect()
}

fn json_to_sql_value(val: serde_json::Value) -> SqlValue {
    match val {
        serde_json::Value::Null => SqlValue::Null,
        serde_json::Value::Bool(b) => SqlValue::Integer(i64::from(b)),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                SqlValue::Integer(i)
            } else {
                SqlValue::Real(n.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(s) => SqlValue::Text(s),
        serde_json::Value::Array(arr) => {
            let bytes: Option<Vec<u8>> = arr
                .iter()
                .map(|v| v.as_u64().and_then(|u| u8::try_from(u).ok()))
                .collect();
            match bytes {
                Some(b) => SqlValue::Blob(b),
                None => SqlValue::Text(serde_json::Value::Array(arr).to_string()),
            }
        }
        other @ serde_json::Value::Object(_) => SqlValue::Text(other.to_string()),
    }
}

#[async_trait::async_trait(?Send)]
impl Database for D1Adapter {
    fn dialect(&self) -> SqlDialect {
        SqlDialect::Sqlite
    }

    async fn query(&self, sql: &str, params: &[SqlValue]) -> Result<Vec<Row>> {
        let js_params = to_js_values(params);
        let stmt = self
            .db
            .prepare(sql)
            .bind(&js_params)
            .map_err(|e| ForgeError::Internal(format!("d1 bind failed: {e}")))?;
        let res = stmt
            .all()
            .await
            .map_err(|e| ForgeError::Internal(format!("d1 query failed: {e}")))?;
        let raw_rows: Vec<BTreeMap<String, serde_json::Value>> = res
            .results()
            .map_err(|e| ForgeError::Internal(format!("d1 results decode failed: {e}")))?;
        let mut out = Vec::with_capacity(raw_rows.len());
        for map in raw_rows {
            let mut row = Row::new();
            for (k, v) in map {
                row.insert(k, json_to_sql_value(v));
            }
            out.push(row);
        }
        Ok(out)
    }

    async fn execute(&self, sql: &str, params: &[SqlValue]) -> Result<u64> {
        let js_params = to_js_values(params);
        let stmt = self
            .db
            .prepare(sql)
            .bind(&js_params)
            .map_err(|e| ForgeError::Internal(format!("d1 bind failed: {e}")))?;
        let res = stmt
            .run()
            .await
            .map_err(|e| ForgeError::Internal(format!("d1 execute failed: {e}")))?;
        let changes = res
            .meta()
            .ok()
            .flatten()
            .and_then(|m| m.changes)
            .unwrap_or(0);
        Ok(u64::try_from(changes).unwrap_or(0))
    }

    async fn execute_batch(&self, sql: &str) -> Result<()> {
        self.db
            .exec(sql)
            .await
            .map_err(|e| ForgeError::Internal(format!("d1 exec failed: {e}")))?;
        Ok(())
    }
}
