//! One error type for every handler. Each variant maps to a status code and a
//! JSON body like `{"error": "not found"}`.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

#[derive(Debug)]
pub enum AppError {
    NotFound,
    /// The request is invalid; the message says why and is shown to the user.
    BadRequest(String),
    /// The request clashes with the current state, e.g. completing a done todo.
    Conflict(&'static str),
    /// No valid login token, or a wrong PIN.
    Unauthorized(&'static str),
    /// The data exists but is not ready yet, e.g. weather before the first fetch.
    Unavailable(&'static str),
    /// Anything unexpected. The detail is logged, never sent to the client.
    Internal(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            AppError::NotFound => (StatusCode::NOT_FOUND, "not found"),
            AppError::BadRequest(reason) => {
                return (StatusCode::BAD_REQUEST, Json(json!({ "error": reason }))).into_response();
            }
            AppError::Conflict(reason) => (StatusCode::CONFLICT, reason),
            AppError::Unauthorized(reason) => (StatusCode::UNAUTHORIZED, reason),
            AppError::Unavailable(reason) => (StatusCode::SERVICE_UNAVAILABLE, reason),
            AppError::Internal(detail) => {
                tracing::error!(%detail, "internal error");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal error")
            }
        };
        (status, Json(json!({ "error": message }))).into_response()
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        AppError::Internal(err.to_string())
    }
}
