//! The HTTP router: JSON API under `/api`, everything else is the React app.

mod health;
mod weather;

use std::path::Path;

use axum::{Json, Router, routing::get};
use tower_http::{
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use utoipa::OpenApi;

use crate::{error::AppError, state::AppState};

/// The OpenAPI spec. The frontend generates its TypeScript types from it
/// (`npm run gen:api`), so annotate every new handler and list it here.
#[derive(OpenApi)]
#[openapi(paths(health::health, weather::get_weather))]
pub struct ApiDoc;

pub fn router(state: AppState, static_dir: &Path) -> Router {
    let api = Router::new()
        .route("/health", get(health::health))
        .route("/weather", get(weather::get_weather))
        .route("/openapi.json", get(|| async { Json(ApiDoc::openapi()) }))
        // An unknown API path is a JSON 404, not the React app.
        .fallback(|| async { AppError::NotFound });

    // Unknown non-API paths (such as /mirror) get index.html, so React Router
    // can handle them in the browser.
    let spa = ServeDir::new(static_dir).fallback(ServeFile::new(static_dir.join("index.html")));

    Router::new()
        .nest("/api", api)
        .fallback_service(spa)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use http_body_util::BodyExt;
    use sqlx::sqlite::SqlitePoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::weather::{Condition, CurrentWeather, DayRange, Icon, Unit, Weather};

    async fn test_state() -> AppState {
        let db = SqlitePoolOptions::new()
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!().run(&db).await.unwrap();
        AppState::new(db)
    }

    async fn get(state: AppState, uri: &str) -> (StatusCode, serde_json::Value) {
        let app = router(state, Path::new("does-not-exist"));
        let response = app
            .oneshot(Request::get(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
        )
    }

    #[tokio::test]
    async fn health_is_ok() {
        let (status, body) = get(test_state().await, "/api/health").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["status"], "ok");
    }

    #[tokio::test]
    async fn weather_is_503_before_first_fetch() {
        let (status, body) = get(test_state().await, "/api/weather").await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["error"], "weather not available yet");
    }

    #[tokio::test]
    async fn weather_returns_cached_value() {
        let state = test_state().await;
        *state.weather.write().await = Some(Weather {
            unit: Unit::Fahrenheit,
            current: CurrentWeather {
                temperature: 41.0,
                condition: Condition {
                    label: "Partly cloudy".into(),
                    icon: Icon::PartlyCloudy,
                },
            },
            today: DayRange {
                high: 46.0,
                low: 33.0,
            },
            forecast: vec![],
        });

        let (status, body) = get(state, "/api/weather").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["unit"], "fahrenheit");
        assert_eq!(body["current"]["condition"]["icon"], "partly-cloudy");
    }

    #[tokio::test]
    async fn unknown_api_path_is_json_404() {
        let (status, body) = get(test_state().await, "/api/nope").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["error"], "not found");
    }

    #[tokio::test]
    async fn users_table_exists() {
        let state = test_state().await;
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
            .fetch_one(&state.db)
            .await
            .unwrap();
        assert_eq!(count, 0);
    }
}
