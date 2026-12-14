//! SQLite connection pool and migrations.

use std::path::Path;

use crate::config::SeedUser;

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

/// Marker colors for the two people, in seed order. Editable later from the
/// settings page (phase 2).
const USER_COLORS: [&str; 2] = ["#7e57c2", "#aab2bd"];

/// Fills an empty `users` table on first start. Does nothing once users exist,
/// so changing the names or PINs in `.env` later has no effect.
/// Returns whether it inserted anyone.
pub async fn seed_users(pool: &SqlitePool, users: &[SeedUser; 2]) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let existing = sqlx::query_scalar!("SELECT COUNT(*) FROM users")
        .fetch_one(&mut *tx)
        .await?;
    if existing > 0 {
        return Ok(false);
    }
    for (user, color) in users.iter().zip(USER_COLORS) {
        sqlx::query!(
            "INSERT INTO users (name, color, pin) VALUES (?, ?, ?)",
            user.name,
            color,
            user.pin
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(true)
}
