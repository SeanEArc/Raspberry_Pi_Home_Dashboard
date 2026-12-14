//! Shared resources every handler can reach through `State<AppState>`.

use std::sync::Arc;

use chrono::{DateTime, Local};
use sqlx::SqlitePool;
use tokio::sync::RwLock;

use crate::{calendar::Event, weather::Weather};

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    /// Filled by the weather job; `None` until the first successful fetch.
    pub weather: Arc<RwLock<Option<Weather>>>,
    /// Filled by the calendar job: every feed's events, merged. `None` until
    /// the first successful fetch.
    pub events: Arc<RwLock<Option<Vec<Event>>>>,
    /// The current local time. "Today" (for todo lists and repeats) uses the
    /// server's time zone, so the Pi's must be set. Tests swap in a fixed time.
    pub clock: fn() -> DateTime<Local>,
}

impl AppState {
    pub fn new(db: SqlitePool) -> Self {
        AppState {
            db,
            weather: Arc::new(RwLock::new(None)),
            events: Arc::new(RwLock::new(None)),
            clock: Local::now,
        }
    }

    pub fn now(&self) -> DateTime<Local> {
        (self.clock)()
    }
}
