//! SQLite connection pool and migrations.

use std::path::Path;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};

/// Opens (or creates) the database file and runs any pending migrations from
/// `backend/migrations/`, which are embedded in the binary at compile time.
pub async fn connect(path: &Path) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        // WAL lets the mirror's reads run while a phone writes.
        .journal_mode(SqliteJournalMode::Wal)
        .foreign_keys(true);

    // Two people and one mirror: a handful of connections is plenty, and keeps RAM low.
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(options)
        .await?;
    sqlx::migrate!().run(&pool).await?;
    Ok(pool)
}
