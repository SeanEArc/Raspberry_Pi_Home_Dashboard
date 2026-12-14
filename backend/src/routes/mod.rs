//! The HTTP router: JSON API under `/api`, everything else is the React app.

mod auth;
mod events;
mod health;
mod points;
mod rewards;
mod todos;
mod weather;

use std::path::Path;

use axum::{
    Json, Router,
    routing::{delete, get, post, put},
};
use tower_http::{
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use utoipa::{
    Modify, OpenApi,
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
};
use utoipa_swagger_ui::SwaggerUi;

use crate::{error::AppError, state::AppState};

/// The OpenAPI spec. The frontend generates its TypeScript types from it
/// (`npm run gen:api`), so annotate every new handler and list it here.
#[derive(OpenApi)]
#[openapi(
    paths(
        health::health,
        weather::get_weather,
        events::list_events,
        auth::list_users,
        auth::login,
        auth::me,
        todos::list_todos,
        todos::create_todo,
        todos::update_todo,
        todos::delete_todo,
        todos::complete_todo,
        todos::uncheck_todo,
        todos::skip_todo,
        todos::move_todo,
        points::list_points,
        rewards::list_rewards,
        rewards::create_reward,
        rewards::update_reward,
        rewards::redeem_reward,
        rewards::list_vouchers,
        rewards::use_voucher,
        rewards::undo_voucher,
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
        .route("/events", get(events::list_events))
        .route("/users", get(auth::list_users))
        .route("/login", post(auth::login))
        .route("/me", get(auth::me))
        .route("/todos", get(todos::list_todos).post(todos::create_todo))
        .route(
            "/todos/{id}",
            put(todos::update_todo).delete(todos::delete_todo),
        )
        .route(
            "/todos/{id}/complete",
            post(todos::complete_todo).delete(todos::uncheck_todo),
        )
        .route("/todos/{id}/skip", post(todos::skip_todo))
        .route("/todos/{id}/move", post(todos::move_todo))
        .route("/points", get(points::list_points))
        .route(
            "/rewards",
            get(rewards::list_rewards).post(rewards::create_reward),
        )
        .route("/rewards/{id}", put(rewards::update_reward))
        .route("/rewards/{id}/redeem", post(rewards::redeem_reward))
        .route("/redemptions", get(rewards::list_vouchers))
        .route("/redemptions/{id}", delete(rewards::undo_voucher))
        .route("/redemptions/{id}/use", post(rewards::use_voucher))
        .route("/openapi.json", get(|| async { Json(ApiDoc::openapi()) }))
        // An unknown API path is a JSON 404, not the React app.
        .fallback(|| async { AppError::NotFound });

    // Unknown non-API paths (such as /mirror) get index.html, so React Router
    // can handle them in the browser.
    let spa = ServeDir::new(static_dir).fallback(ServeFile::new(static_dir.join("index.html")));

    Router::new()
        .nest("/api", api)
        // Interactive API docs. "Authorize" takes a token from POST /api/login.
        .merge(SwaggerUi::new("/docs").url("/docs/openapi.json", ApiDoc::openapi()))
        .fallback_service(spa)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[cfg(test)]
mod testing;

#[cfg(test)]
mod tests {
    use axum::http::{Method, StatusCode};

    use super::testing::{call, get, login, seeded_state, test_state};
    use crate::config::SeedUser;
    use crate::weather::{Condition, CurrentWeather, DayRange, Icon, Unit, Weather};

    #[tokio::test]
    async fn health_is_ok() {
        let (status, body) = get(&test_state().await, "/api/health").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["status"], "ok");
    }

    #[tokio::test]
    async fn weather_is_503_before_first_fetch() {
        let (status, body) = get(&test_state().await, "/api/weather").await;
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

        let (status, body) = get(&state, "/api/weather").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["unit"], "fahrenheit");
        assert_eq!(body["current"]["condition"]["icon"], "partly-cloudy");
    }

    #[tokio::test]
    async fn swagger_ui_serves_the_spec() {
        let state = test_state().await;
        let (status, spec) = get(&state, "/docs/openapi.json").await;
        assert_eq!(status, StatusCode::OK);
        assert!(spec["paths"]["/api/todos"].is_object());
        let (status, _) = get(&state, "/docs/").await;
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn unknown_api_path_is_json_404() {
        let (status, body) = get(&test_state().await, "/api/nope").await;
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

        let (status, body) = get(&state, "/api/users").await;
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
        let token = login(&state, 2).await;
        assert_eq!(token.len(), 64);

        let (status, body) = call(&state, Method::GET, "/api/me", Some(&token), None).await;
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
            let (status, body) = call(&state, Method::POST, "/api/login", None, Some(body)).await;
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
        let (status, body) = get(&state, "/api/me").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body["error"], "not logged in");

        let (status, _) = call(
            &state,
            Method::GET,
            "/api/me",
            Some("not-a-real-token"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
}
