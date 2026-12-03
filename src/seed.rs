//! Runtime-neutral ordered database and object-storage seeders.

use crate::db::Database;
use crate::error::Result;
use crate::storage::ObjectStore;

/// An idempotent operation that seeds database or object-storage data.
///
/// Implementations must be safe to run repeatedly without duplicating or corrupting data.
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
pub trait Seeder: Send + Sync {
    /// Returns the stable name of this seeder.
    fn name(&self) -> &'static str;

    /// Applies this seeder's idempotent changes.
    async fn run(&self, db: &dyn Database, store: &dyn ObjectStore) -> Result<()>;
}

/// Runs seeders in order and returns their names in the same order.
pub async fn run_seeders(
    db: &dyn Database,
    store: &dyn ObjectStore,
    seeders: &[&dyn Seeder],
) -> Result<Vec<&'static str>> {
    let mut names = Vec::with_capacity(seeders.len());
    for seeder in seeders {
        seeder.run(db, store).await?;
        names.push(seeder.name());
    }
    Ok(names)
}

#[cfg(all(test, feature = "native-sqlite"))]
mod tests {
    use super::{Seeder, run_seeders};
    use crate::db::Database;
    use crate::db::SqlValue;
    use crate::db::sqlite::SqliteDatabase;
    use crate::error::Result;
    use crate::storage::{MemoryObjectStore, ObjectStore};

    struct RecordingSeeder {
        name: &'static str,
        order: i64,
    }

    #[async_trait::async_trait]
    impl Seeder for RecordingSeeder {
        fn name(&self) -> &'static str {
            self.name
        }

        async fn run(&self, db: &dyn Database, _store: &dyn ObjectStore) -> Result<()> {
            db.execute(
                "INSERT INTO seeder_order (position, name) VALUES (?, ?)",
                &[SqlValue::from(self.order), SqlValue::from(self.name)],
            )
            .await?;
            Ok(())
        }
    }

    #[tokio::test]
    async fn run_seeders_preserves_order_and_returns_names() -> Result<()> {
        let db = SqliteDatabase::in_memory()?;
        db.execute_batch(
            "CREATE TABLE seeder_order (position INTEGER PRIMARY KEY, name TEXT NOT NULL);",
        )
        .await?;
        let store = MemoryObjectStore::new();
        let first = RecordingSeeder {
            name: "first",
            order: 1,
        };
        let second = RecordingSeeder {
            name: "second",
            order: 2,
        };
        let names = run_seeders(&db, &store, &[&first, &second]).await?;
        assert_eq!(names, vec!["first", "second"]);

        let rows = db
            .query("SELECT name FROM seeder_order ORDER BY position", &[])
            .await?;
        let stored_names = rows
            .iter()
            .map(|row| row.text("name"))
            .collect::<Result<Vec<_>>>()?;
        assert_eq!(stored_names, vec!["first", "second"]);
        Ok(())
    }
}
