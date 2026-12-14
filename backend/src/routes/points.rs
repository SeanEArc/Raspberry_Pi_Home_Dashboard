//! Point balances. A balance is the sum of a person's `point_ledger` rows and is
//! never stored; points don't expire or reset. Reading needs no login, because
//! the mirror shows the balances.

use axum::{Json, extract::State};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{error::AppError, state::AppState};

/// One person's balance.
#[derive(Debug, Serialize, ToSchema)]
pub struct Balance {
    pub user_id: i64,
    pub name: String,
    /// Marker color as a CSS hex value, such as `#7e57c2`.
    pub color: String,
    /// Every point earned, minus unchecks and (from milestone 1.5) rewards.
    pub balance: i64,
}

/// Everyone's point balance, in user order.
#[utoipa::path(get, path = "/api/points", responses((status = 200, body = Vec<Balance>)))]
pub async fn list_points(State(state): State<AppState>) -> Result<Json<Vec<Balance>>, AppError> {
    let balances = sqlx::query_as!(
        Balance,
        r#"SELECT u.id AS user_id, u.name, u.color,
               COALESCE(SUM(p.delta), 0) AS "balance!: i64"
           FROM users u LEFT JOIN point_ledger p ON p.user_id = u.id
           GROUP BY u.id
           ORDER BY u.id"#
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(balances))
}

#[cfg(test)]
mod tests {
    use axum::http::{Method, StatusCode};
    use serde_json::json;

    use crate::routes::testing::{PARTNER, SEAN, call, get, login, seeded_state};

    #[tokio::test]
    async fn balances_follow_completions_and_unchecks() {
        let state = seeded_state().await;
        let (status, body) = get(&state, "/api/points").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body[0]["name"], "Sean");
        assert_eq!(body[0]["balance"], 0);
        assert_eq!(body[1]["user_id"], PARTNER);
        assert_eq!(body[1]["balance"], 0);

        let sean = login(&state, SEAN).await;
        let (_, todo) = call(
            &state,
            Method::POST,
            "/api/todos",
            Some(&sean),
            Some(json!({ "title": "Dishes", "points": 7 })),
        )
        .await;
        let complete = format!("/api/todos/{}/complete", todo["id"]);
        call(
            &state,
            Method::POST,
            &complete,
            Some(&sean),
            Some(json!({ "with_id": PARTNER })),
        )
        .await;

        let (_, body) = get(&state, "/api/points").await;
        assert_eq!(body[0]["balance"], 4);
        assert_eq!(body[1]["balance"], 3);

        call(&state, Method::DELETE, &complete, Some(&sean), None).await;
        let (_, body) = get(&state, "/api/points").await;
        assert_eq!(body[0]["balance"], 0);
        assert_eq!(body[1]["balance"], 0);
    }
}
