use axum::{Json, extract::State};

use crate::{error::AppError, state::AppState, weather::Weather};

/// Current conditions and a 5-day forecast, from the server's cache.
#[utoipa::path(
    get,
    path = "/api/weather",
    responses(
        (status = 200, body = Weather),
        (status = 503, description = "No weather yet: the first fetch has not finished, or no location is set"),
    )
)]
pub async fn get_weather(State(state): State<AppState>) -> Result<Json<Weather>, AppError> {
    state
        .weather
        .read()
        .await
        .clone()
        .map(Json)
        .ok_or(AppError::Unavailable("weather not available yet"))
}
