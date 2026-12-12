//! Helpers for router tests: an in-memory database and requests sent straight
//! to the router with `tower::ServiceExt::oneshot`.

use std::path::Path;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::sqlite::SqlitePoolOptions;
use tower::ServiceExt;

use super::router;
use crate::{config::SeedUser, state::AppState};

/// An empty, migrated in-memory database. One connection that never closes:
/// each `:memory:` connection would otherwise be its own empty database.
pub async fn test_state() -> AppState {
    let db = SqlitePoolOptions::new()
        .max_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!().run(&db).await.unwrap();
    AppState::new(db)
}

/// User ids in `seeded_state`.
pub const SEAN: i64 = 1;
pub const PARTNER: i64 = 2;

/// A state with Sean (PIN 1234) and Partner (PIN 5678).
pub async fn seeded_state() -> AppState {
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

/// Logs a seeded user in and returns their token.
pub async fn login(state: &AppState, user_id: i64) -> String {
    let pin = if user_id == SEAN { "1234" } else { "5678" };
    let (status, body) = call(
        state,
        Method::POST,
        "/api/login",
        None,
        Some(serde_json::json!({ "user_id": user_id, "pin": pin })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["token"].as_str().unwrap().to_string()
}

/// Sends one request. The response body is parsed as JSON (`Null` if empty).
pub async fn call(
    state: &AppState,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let request = match body {
        Some(body) => request
            .header("content-type", "application/json")
            .body(Body::from(body.to_string())),
        None => request.body(Body::empty()),
    }
    .unwrap();

    let app = router(state.clone(), Path::new("does-not-exist"));
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

pub async fn get(state: &AppState, uri: &str) -> (StatusCode, Value) {
    call(state, Method::GET, uri, None, None).await
}
