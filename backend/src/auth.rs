//! Who is using the phone. The phone logs in with a user and 4-digit PIN
//! (`POST /api/login`) and sends the returned token as `Authorization: Bearer`.
//! Adding a `CurrentUser` argument to a handler requires a valid token.
//!
//! This only prevents mix-ups between the two people on the home LAN. It is
//! not a defense against attackers (see CLAUDE.md, Auth).

use axum::{extract::FromRequestParts, http::request::Parts};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{error::AppError, state::AppState};

/// A person, as the API shows them. The PIN is never included.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct User {
    pub id: i64,
    pub name: String,
    /// Marker color as a CSS hex value, such as `#7e57c2`.
    pub color: String,
}

/// The logged-in user, taken from the request's Bearer token.
pub struct CurrentUser(pub User);

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let token = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .ok_or(AppError::Unauthorized("not logged in"))?;

        let user = sqlx::query_as!(
            User,
            "SELECT users.id, users.name, users.color
             FROM sessions JOIN users ON users.id = sessions.user_id
             WHERE sessions.token = ?",
            token
        )
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::Unauthorized("not logged in"))?;
        Ok(CurrentUser(user))
    }
}

/// A new random session token: 32 bytes from the OS, as 64 hex characters.
pub fn new_token() -> Result<String, AppError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| AppError::Internal(format!("getrandom: {e}")))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
