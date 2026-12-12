//! The HTTP router: JSON API under `/api`, everything else is the React app.

mod auth;
mod health;
mod weather;

use std::path::Path;

use axum::{
    Json, Router,
    routing::{get, post},
};
use tower_http::{
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use utoipa::{
    Modify, OpenApi,
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
};

use crate::{error::AppError, state::AppState};

/// The OpenAPI spec. The frontend generates its TypeScript types from it
/// (`npm run gen:api`), so annotate every new handler and list it here.
#[derive(OpenApi)]
#[openapi(
    paths(
        health::health,
        weather::get_weather,
        auth::list_users,
        auth::login,
        auth::me,
    ),
    modifiers(&BearerAuth)
)]
pub struct ApiDoc;

/// Declares the `bearer` scheme that handlers needing a login list under `security`.
struct BearerAuth;

impl Modify for BearerAuth {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        openapi
            .components
            .get_or_insert_with(Default::default)
            .add_security_scheme(
                "bearer",
                SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).build()),
            );
    }
}

pub fn router(state: AppState, static_dir: &Path) -> Router {
    let api = Router::new()
        .route("/health", get(health::health))
        .route("/weather", get(weather::get_weather))
        .route("/users", get(auth::list_users))
        .route("/login", post(auth::login))
        .route("/me", get(auth::me))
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
    use crate::config::SeedUser;
    use crate::weather::{Condition, CurrentWeather, DayRange, Icon, Unit, Weather};

    async fn test_state() -> AppState {
        let db = SqlitePoolOptions::new()
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!().run(&db).await.unwrap();
        AppState::new(db)
    }

    /// A state with the two seeded users: Sean (PIN 1234) and Partner (PIN 5678).
    async fn seeded_state() -> AppState {
        let state = test_state().await;
        let users = [
            SeedUser {
                name: "Sean".into(),
                pin: "1234".into(),
            },
            SeedUser {
                name: "Partner".into(),
                pin: "5678".into(),
            },
        ];
        assert!(crate::db::seed_users(&state.db, &users).await.unwrap());
        state
    }

    async fn get(state: AppState, uri: &str) -> (StatusCode, serde_json::Value) {
        send(state, Request::get(uri).body(Body::empty()).unwrap()).await
    }

    async fn post_json(
        state: AppState,
        uri: &str,
        body: serde_json::Value,
    ) -> (StatusCode, serde_json::Value) {
        let request = Request::post(uri)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        send(state, request).await
    }

    async fn get_with_token(
        state: AppState,
        uri: &str,
        token: &str,
    ) -> (StatusCode, serde_json::Value) {
        let request = Request::get(uri)
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap();
        send(state, request).await
    }

    async fn send(state: AppState, request: Request<Body>) -> (StatusCode, serde_json::Value) {
        let app = router(state, Path::new("does-not-exist"));
        let response = app.oneshot(request).await.unwrap();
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
    async fn seeding_only_fills_an_empty_table() {
        let state = seeded_state().await;
        let again = [
            SeedUser {
                name: "Other".into(),
                pin: "0000".into(),
            },
            SeedUser {
                name: "Names".into(),
                pin: "1111".into(),
            },
        ];
        assert!(!crate::db::seed_users(&state.db, &again).await.unwrap());

        let (status, body) = get(state, "/api/users").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body.as_array().unwrap().len(), 2);
        assert_eq!(body[0]["name"], "Sean");
        assert_eq!(body[1]["name"], "Partner");
        // The PIN never leaves the server.
        assert!(body[0].get("pin").is_none());
    }

    #[tokio::test]
    async fn login_with_right_pin_gives_a_working_token() {
        let state = seeded_state().await;
        let (status, body) = post_json(
            state.clone(),
            "/api/login",
            serde_json::json!({ "user_id": 2, "pin": "5678" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["user"]["name"], "Partner");
        let token = body["token"].as_str().unwrap();
        assert_eq!(token.len(), 64);

        let (status, body) = get_with_token(state, "/api/me", token).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["id"], 2);
        assert_eq!(body["name"], "Partner");
    }

    #[tokio::test]
    async fn login_rejects_wrong_pin_and_unknown_user() {
        let state = seeded_state().await;
        for body in [
            serde_json::json!({ "user_id": 1, "pin": "5678" }),
            serde_json::json!({ "user_id": 99, "pin": "1234" }),
        ] {
            let (status, body) = post_json(state.clone(), "/api/login", body).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED);
            assert_eq!(body["error"], "wrong PIN");
        }
        let sessions = sqlx::query_scalar!("SELECT COUNT(*) FROM sessions")
            .fetch_one(&state.db)
            .await
            .unwrap();
        assert_eq!(sessions, 0);
    }

    #[tokio::test]
    async fn me_needs_a_valid_token() {
        let state = seeded_state().await;
        let (status, body) = get(state.clone(), "/api/me").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body["error"], "not logged in");

        let (status, _) = get_with_token(state, "/api/me", "not-a-real-token").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
}
