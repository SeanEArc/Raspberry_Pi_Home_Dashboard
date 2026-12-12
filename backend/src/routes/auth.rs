use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    auth::{CurrentUser, User, new_token},
    error::AppError,
    state::AppState,
};

/// Both people, for the phone's "Who are you?" picker. No login needed.
#[utoipa::path(get, path = "/api/users", responses((status = 200, body = Vec<User>)))]
pub async fn list_users(State(state): State<AppState>) -> Result<Json<Vec<User>>, AppError> {
    let users = sqlx::query_as!(User, "SELECT id, name, color FROM users ORDER BY id")
        .fetch_all(&state.db)
        .await?;
    Ok(Json(users))
}

#[derive(Deserialize, ToSchema)]
pub struct LoginRequest {
    pub user_id: i64,
    /// The user's 4-digit PIN.
    pub pin: String,
}

#[derive(Serialize, ToSchema)]
pub struct LoginResponse {
    /// Send as `Authorization: Bearer <token>` on later requests.
    pub token: String,
    pub user: User,
}

/// Checks the PIN and starts a session.
#[utoipa::path(
    post,
    path = "/api/login",
    request_body = LoginRequest,
    responses(
        (status = 200, body = LoginResponse),
        (status = 401, description = "Unknown user or wrong PIN"),
    )
)]
pub async fn login(
    State(state): State<AppState>,
    Json(request): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, AppError> {
    let user = sqlx::query_as!(
        User,
        "SELECT id, name, color FROM users WHERE id = ? AND pin = ?",
        request.user_id,
        request.pin
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::Unauthorized("wrong PIN"))?;

    let token = new_token()?;
    sqlx::query!(
        "INSERT INTO sessions (token, user_id) VALUES (?, ?)",
        token,
        user.id
    )
    .execute(&state.db)
    .await?;
    tracing::info!(user = %user.name, "logged in");
    Ok(Json(LoginResponse { token, user }))
}

/// The logged-in user. The phone calls it on start to check its saved token.
#[utoipa::path(
    get,
    path = "/api/me",
    security(("bearer" = [])),
    responses(
        (status = 200, body = User),
        (status = 401, description = "Missing or unknown token"),
    )
)]
pub async fn me(CurrentUser(user): CurrentUser) -> Json<User> {
    Json(user)
}
