//! Shared resources every handler can reach through `State<AppState>`.

use std::sync::Arc;

use sqlx::SqlitePool;
use tokio::sync::RwLock;

use crate::weather::Weather;

#[derive(Clone)]
pub struct AppState {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "read by the todo routes in milestone 1.3")
    )]
    pub db: SqlitePool,
    /// Filled by the weather job; `None` until the first successful fetch.
    pub weather: Arc<RwLock<Option<Weather>>>,
}

impl AppState {
    pub fn new(db: SqlitePool) -> Self {
        AppState {
            db,
            weather: Arc::new(RwLock::new(None)),
        }
    }
}
