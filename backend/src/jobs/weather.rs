//! Refreshes the cached weather every 15 minutes. A failed fetch keeps the last
//! good value, so a Wi-Fi blip does not blank the mirror.

use std::time::Duration;

use tokio::time::{MissedTickBehavior, interval};

use crate::{config::WeatherConfig, state::AppState, weather};

const REFRESH_EVERY: Duration = Duration::from_secs(15 * 60);

pub async fn run(state: AppState, config: WeatherConfig) {
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
    {
        Ok(client) => client,
        Err(e) => {
            tracing::error!(error = %e, "weather job could not start");
            return;
        }
    };

    let mut ticker = interval(REFRESH_EVERY);
    // After a long stall (e.g. the Pi was suspended), fetch once rather than catching up.
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);

    loop {
        ticker.tick().await; // The first tick fires immediately.
        match weather::fetch(&client, &config).await {
            Ok(w) => {
                *state.weather.write().await = Some(w);
                tracing::info!("weather updated");
            }
            Err(e) => tracing::warn!(error = %e, "weather fetch failed; keeping the last value"),
        }
    }
}
