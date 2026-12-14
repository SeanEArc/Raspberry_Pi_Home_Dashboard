//! Refreshes the cached calendar events every 45 minutes. Each feed keeps its
//! own last good copy, so one failed fetch does not blank the other calendars.

use std::time::Duration;

use tokio::time::{MissedTickBehavior, interval};

use crate::{
    calendar::{self, CalendarSource, Event, FETCH_TIMEOUT, IcsFeed},
    state::AppState,
};

const REFRESH_EVERY: Duration = Duration::from_secs(45 * 60);

pub async fn run(state: AppState, feeds: Vec<IcsFeed>) {
    let client = match reqwest::Client::builder()
        .timeout(FETCH_TIMEOUT)
        .https_only(true)
        .build()
    {
        Ok(client) => client,
        Err(e) => {
            tracing::error!(error = %e, "calendar job could not start");
            return;
        }
    };

    // The last good events from each feed, in the same order as `feeds`.
    let mut last_good: Vec<Option<Vec<Event>>> = vec![None; feeds.len()];

    let mut ticker = interval(REFRESH_EVERY);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);

    loop {
        ticker.tick().await; // The first tick fires immediately.
        // Recomputed each run, so the window moves on at midnight.
        let window = calendar::window_for(state.now().date_naive());
        for (feed, cached) in feeds.iter().zip(last_good.iter_mut()) {
            match feed.events(&client, window).await {
                Ok(events) => *cached = Some(events),
                // The error text never holds the URL; see `calendar::fetch_text`.
                Err(e) => tracing::warn!(
                    calendar = %feed.label(),
                    error = %e,
                    "calendar fetch failed; keeping the last copy"
                ),
            }
        }
        if last_good.iter().any(Option::is_some) {
            let events = calendar::merge(last_good.iter().flatten().cloned());
            tracing::info!(count = events.len(), "calendar updated");
            *state.events.write().await = Some(events);
        }
    }
}
