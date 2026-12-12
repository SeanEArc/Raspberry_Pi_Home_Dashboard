//! Rewards and vouchers: create, edit or turn off a reward, redeem it for
//! points, then use the voucher later. The rules are in docs/PLAN.md, "Todos,
//! points and rewards".
//!
//! Either person can create, edit or redeem any reward, and use or undo any
//! voucher. Reading needs no login (the mirror's personal pages show rewards);
//! every change does. Redeeming and undoing write the ledger in the same
//! `BEGIN IMMEDIATE` transaction as the voucher, so two phones can't both
//! spend the same points.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sqlx::SqliteExecutor;
use utoipa::ToSchema;

use super::todos::{begin_write, stamp};
use crate::{auth::CurrentUser, error::AppError, state::AppState};

const MAX_COST: i64 = 100_000;
const MAX_TITLE_CHARS: usize = 200;
/// Used vouchers stay in the list this many days; unused ones stay until used.
const USED_VOUCHER_DAYS: i64 = 30;

// ---- API types ----

#[derive(Debug, Serialize, ToSchema)]
pub struct Reward {
    pub id: i64,
    pub title: String,
    /// Points it costs to redeem.
    pub cost: i64,
    /// False once turned off: it can't be redeemed, but old vouchers remain.
    pub active: bool,
    pub created_by: i64,
}

/// The body for creating or editing a reward. Editing replaces every field.
#[derive(Debug, Deserialize, ToSchema)]
pub struct RewardInput {
    pub title: String,
    /// 1 to 100,000 points.
    pub cost: i64,
    /// Defaults to true. Set false to turn the reward off.
    #[serde(default = "yes")]
    pub active: bool,
}

fn yes() -> bool {
    true
}

/// A redeemed reward.
#[derive(Debug, Serialize, ToSchema)]
pub struct Voucher {
    pub id: i64,
    pub reward_id: i64,
    /// The reward's current title.
    pub title: String,
    /// Who redeemed it and paid the points.
    pub user_id: i64,
    /// What it cost when redeemed.
    pub cost: i64,
    pub redeemed_at: String,
    /// `null` until the voucher is used.
    pub used_at: Option<String>,
    pub used_by: Option<i64>,
}

// ---- Helpers ----

fn validate(input: RewardInput) -> Result<RewardInput, AppError> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err(AppError::BadRequest("title is required".into()));
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(AppError::BadRequest(format!(
            "title is longer than {MAX_TITLE_CHARS} characters"
        )));
    }
    if !(1..=MAX_COST).contains(&input.cost) {
        return Err(AppError::BadRequest(format!(
            "cost must be 1 to {MAX_COST} points"
        )));
    }
    Ok(RewardInput { title, ..input })
}

async fn fetch_reward(db: impl SqliteExecutor<'_>, id: i64) -> Result<Reward, AppError> {
    sqlx::query_as!(
        Reward,
        r#"SELECT id AS "id!", title, cost, active AS "active: bool", created_by
           FROM rewards WHERE id = ?"#,
        id
    )
    .fetch_optional(db)
    .await?
    .ok_or(AppError::NotFound)
}

/// A voucher that hasn't been undone.
async fn fetch_voucher(db: impl SqliteExecutor<'_>, id: i64) -> Result<Voucher, AppError> {
    sqlx::query_as!(
        Voucher,
        r#"SELECT r.id AS "id!", r.reward_id, w.title, r.user_id,
               r.cost_at_redeem AS cost, r.redeemed_at, r.used_at, r.used_by
           FROM redemptions r JOIN rewards w ON w.id = r.reward_id
           WHERE r.id = ? AND r.undone_at IS NULL"#,
        id
    )
    .fetch_optional(db)
    .await?
    .ok_or(AppError::NotFound)
}

// ---- Handlers ----

/// Every reward: active ones first, then cheapest first.
#[utoipa::path(get, path = "/api/rewards", responses((status = 200, body = Vec<Reward>)))]
pub async fn list_rewards(State(state): State<AppState>) -> Result<Json<Vec<Reward>>, AppError> {
    let rewards = sqlx::query_as!(
        Reward,
        r#"SELECT id AS "id!", title, cost, active AS "active: bool", created_by
           FROM rewards ORDER BY active DESC, cost, id"#
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rewards))
}

/// Adds a reward that either person can redeem.
#[utoipa::path(
    post,
    path = "/api/rewards",
    security(("bearer" = [])),
    request_body = RewardInput,
    responses(
        (status = 201, body = Reward),
        (status = 400, description = "Invalid input; `error` says why"),
        (status = 401, description = "Not logged in"),
    )
)]
pub async fn create_reward(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(input): Json<RewardInput>,
) -> Result<(StatusCode, Json<Reward>), AppError> {
    let input = validate(input)?;
    let created_at = stamp(state.now());
    let id = sqlx::query!(
        "INSERT INTO rewards (title, cost, active, created_by, created_at) VALUES (?, ?, ?, ?, ?)",
        input.title,
        input.cost,
        input.active,
        user.id,
        created_at
    )
    .execute(&state.db)
    .await?
    .last_insert_rowid();
    Ok((
        StatusCode::CREATED,
        Json(fetch_reward(&state.db, id).await?),
    ))
}

/// Edits a reward, or turns it off or on. Vouchers already redeemed keep their cost.
#[utoipa::path(
    put,
    path = "/api/rewards/{id}",
    security(("bearer" = [])),
    params(("id" = i64, Path, description = "Reward id")),
    request_body = RewardInput,
    responses(
        (status = 200, body = Reward),
        (status = 400, description = "Invalid input; `error` says why"),
        (status = 401, description = "Not logged in"),
        (status = 404, description = "No such reward"),
    )
)]
pub async fn update_reward(
    State(state): State<AppState>,
    CurrentUser(_user): CurrentUser,
    Path(id): Path<i64>,
    Json(input): Json<RewardInput>,
) -> Result<Json<Reward>, AppError> {
    let input = validate(input)?;
    let updated = sqlx::query!(
        "UPDATE rewards SET title = ?, cost = ?, active = ? WHERE id = ?",
        input.title,
        input.cost,
        input.active,
        id
    )
    .execute(&state.db)
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(fetch_reward(&state.db, id).await?))
}

/// Spends the logged-in person's points on a reward and gives them a voucher.
#[utoipa::path(
    post,
    path = "/api/rewards/{id}/redeem",
    security(("bearer" = [])),
    params(("id" = i64, Path, description = "Reward id")),
    responses(
        (status = 201, body = Voucher),
        (status = 401, description = "Not logged in"),
        (status = 404, description = "No such reward"),
        (status = 409, description = "Not enough points, or the reward is turned off"),
    )
)]
pub async fn redeem_reward(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<(StatusCode, Json<Voucher>), AppError> {
    let redeemed_at = stamp(state.now());

    let mut tx = begin_write(&state).await?;
    let reward = fetch_reward(&mut *tx, id).await?;
    if !reward.active {
        return Err(AppError::Conflict("this reward is turned off"));
    }
    let balance = sqlx::query_scalar!(
        r#"SELECT COALESCE(SUM(delta), 0) AS "balance!: i64" FROM point_ledger WHERE user_id = ?"#,
        user.id
    )
    .fetch_one(&mut *tx)
    .await?;
    if balance < reward.cost {
        return Err(AppError::Conflict("not enough points"));
    }

    let voucher_id = sqlx::query!(
        "INSERT INTO redemptions (reward_id, user_id, cost_at_redeem, redeemed_at)
         VALUES (?, ?, ?, ?)",
        id,
        user.id,
        reward.cost,
        redeemed_at
    )
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();
    let delta = -reward.cost;
    sqlx::query!(
        "INSERT INTO point_ledger (user_id, delta, reason, ref_id, created_at)
         VALUES (?, ?, 'redemption', ?, ?)",
        user.id,
        delta,
        voucher_id,
        redeemed_at
    )
    .execute(&mut *tx)
    .await?;

    let voucher = fetch_voucher(&mut *tx, voucher_id).await?;
    tx.commit().await?;
    tracing::info!(user = %user.name, reward = %reward.title, "redeemed");
    Ok((StatusCode::CREATED, Json(voucher)))
}

/// Unused vouchers, plus ones used in the last 30 days. Newest first.
#[utoipa::path(get, path = "/api/redemptions", responses((status = 200, body = Vec<Voucher>)))]
pub async fn list_vouchers(State(state): State<AppState>) -> Result<Json<Vec<Voucher>>, AppError> {
    let since = stamp(state.now() - chrono::Duration::days(USED_VOUCHER_DAYS));
    let vouchers = sqlx::query_as!(
        Voucher,
        r#"SELECT r.id AS "id!", r.reward_id, w.title, r.user_id,
               r.cost_at_redeem AS cost, r.redeemed_at, r.used_at, r.used_by
           FROM redemptions r JOIN rewards w ON w.id = r.reward_id
           WHERE r.undone_at IS NULL AND (r.used_at IS NULL OR r.used_at >= ?)
           ORDER BY r.redeemed_at DESC, r.id DESC"#,
        since
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(vouchers))
}

/// Marks a voucher used. Either person can, so whoever hands it over can tap it.
#[utoipa::path(
    post,
    path = "/api/redemptions/{id}/use",
    security(("bearer" = [])),
    params(("id" = i64, Path, description = "Voucher id")),
    responses(
        (status = 200, body = Voucher),
        (status = 401, description = "Not logged in"),
        (status = 404, description = "No such voucher, or it was undone"),
        (status = 409, description = "Already used"),
    )
)]
pub async fn use_voucher(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<Voucher>, AppError> {
    let used_at = stamp(state.now());
    let mut tx = begin_write(&state).await?;
    if fetch_voucher(&mut *tx, id).await?.used_at.is_some() {
        return Err(AppError::Conflict("already used"));
    }
    sqlx::query!(
        "UPDATE redemptions SET used_at = ?, used_by = ? WHERE id = ?",
        used_at,
        user.id,
        id
    )
    .execute(&mut *tx)
    .await?;
    let voucher = fetch_voucher(&mut *tx, id).await?;
    tx.commit().await?;
    Ok(Json(voucher))
}

/// Undoes a redemption tapped by mistake: the voucher goes away and the points
/// come back. Only while the voucher is unused.
#[utoipa::path(
    delete,
    path = "/api/redemptions/{id}",
    security(("bearer" = [])),
    params(("id" = i64, Path, description = "Voucher id")),
    responses(
        (status = 204, description = "Undone; the points are back"),
        (status = 401, description = "Not logged in"),
        (status = 404, description = "No such voucher, or it was already undone"),
        (status = 409, description = "Already used, so it can't be undone"),
    )
)]
pub async fn undo_voucher(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    let undone_at = stamp(state.now());
    let mut tx = begin_write(&state).await?;
    let voucher = fetch_voucher(&mut *tx, id).await?;
    if voucher.used_at.is_some() {
        return Err(AppError::Conflict("already used"));
    }
    sqlx::query!(
        "UPDATE redemptions SET undone_at = ?, undone_by = ? WHERE id = ?",
        undone_at,
        user.id,
        id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO point_ledger (user_id, delta, reason, ref_id, created_at)
         VALUES (?, ?, 'redemption', ?, ?)",
        voucher.user_id,
        voucher.cost,
        id,
        undone_at
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use axum::http::{Method, StatusCode};
    use serde_json::{Value, json};

    use crate::routes::testing::{PARTNER, SEAN, call, get, login, seeded_state};
    use crate::state::AppState;

    /// Gives a user points with an adjustment row, as if they'd done some todos.
    async fn give(state: &AppState, user: i64, points: i64) {
        sqlx::query!(
            "INSERT INTO point_ledger (user_id, delta, reason) VALUES (?, ?, 'adjustment')",
            user,
            points
        )
        .execute(&state.db)
        .await
        .unwrap();
    }

    async fn balance(state: &AppState, user: i64) -> i64 {
        let (_, body) = get(state, "/api/points").await;
        body.as_array()
            .unwrap()
            .iter()
            .find(|person| person["user_id"] == user)
            .unwrap()["balance"]
            .as_i64()
            .unwrap()
    }

    async fn create(state: &AppState, token: &str, title: &str, cost: i64) -> Value {
        let (status, reward) = call(
            state,
            Method::POST,
            "/api/rewards",
            Some(token),
            Some(json!({ "title": title, "cost": cost })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{reward}");
        reward
    }

    async fn redeem(state: &AppState, token: &str, reward: &Value) -> (StatusCode, Value) {
        let uri = format!("/api/rewards/{}/redeem", reward["id"]);
        call(state, Method::POST, &uri, Some(token), None).await
    }

    #[tokio::test]
    async fn rewards_can_be_created_edited_and_turned_off() {
        let state = seeded_state().await;
        let sean = login(&state, SEAN).await;
        let partner = login(&state, PARTNER).await;

        let canes = create(&state, &sean, "  Canes run ", 1000).await;
        assert_eq!(canes["title"], "Canes run");
        assert_eq!(canes["active"], true);
        assert_eq!(canes["created_by"], SEAN);
        create(&state, &partner, "Movie pick", 200).await;

        let (status, list) = get(&state, "/api/rewards").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(list[0]["title"], "Movie pick");
        assert_eq!(list[1]["title"], "Canes run");

        // The other person can edit it, and turning it off sorts it last.
        let uri = format!("/api/rewards/{}", list[0]["id"]);
        let body = json!({ "title": "Movie pick", "cost": 250, "active": false });
        let (status, edited) = call(&state, Method::PUT, &uri, Some(&sean), Some(body)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(edited["cost"], 250);
        assert_eq!(edited["active"], false);
        let (_, list) = get(&state, "/api/rewards").await;
        assert_eq!(list[1]["title"], "Movie pick");

        for bad in [
            json!({ "title": " ", "cost": 5 }),
            json!({ "title": "Free", "cost": 0 }),
        ] {
            let (status, _) =
                call(&state, Method::POST, "/api/rewards", Some(&sean), Some(bad)).await;
            assert_eq!(status, StatusCode::BAD_REQUEST);
        }
        let (status, _) = call(
            &state,
            Method::POST,
            "/api/rewards",
            None,
            Some(json!({ "title": "Nap", "cost": 5 })),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn redeeming_needs_enough_points_and_deducts_them() {
        let state = seeded_state().await;
        let sean = login(&state, SEAN).await;
        let canes = create(&state, &sean, "Canes run", 100).await;

        give(&state, SEAN, 99).await;
        let (status, error) = redeem(&state, &sean, &canes).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["error"], "not enough points");
        assert_eq!(balance(&state, SEAN).await, 99);

        give(&state, SEAN, 151).await;
        let (status, voucher) = redeem(&state, &sean, &canes).await;
        assert_eq!(status, StatusCode::CREATED, "{voucher}");
        assert_eq!(voucher["user_id"], SEAN);
        assert_eq!(voucher["cost"], 100);
        assert_eq!(voucher["used_at"], Value::Null);
        assert_eq!(balance(&state, SEAN).await, 150);

        // It can be redeemed again while the points last.
        let (status, _) = redeem(&state, &sean, &canes).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(balance(&state, SEAN).await, 50);
        let (_, vouchers) = get(&state, "/api/redemptions").await;
        assert_eq!(vouchers.as_array().unwrap().len(), 2);

        // A reward that's turned off can't be redeemed.
        let uri = format!("/api/rewards/{}", canes["id"]);
        let off = json!({ "title": "Canes run", "cost": 10, "active": false });
        call(&state, Method::PUT, &uri, Some(&sean), Some(off)).await;
        let (status, error) = redeem(&state, &sean, &canes).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["error"], "this reward is turned off");
        assert_eq!(balance(&state, SEAN).await, 50);
    }

    #[tokio::test]
    async fn either_person_can_use_a_voucher_once() {
        let state = seeded_state().await;
        let sean = login(&state, SEAN).await;
        let partner = login(&state, PARTNER).await;
        let canes = create(&state, &sean, "Canes run", 100).await;
        give(&state, SEAN, 100).await;
        let (_, voucher) = redeem(&state, &sean, &canes).await;

        let uri = format!("/api/redemptions/{}/use", voucher["id"]);
        let (status, used) = call(&state, Method::POST, &uri, Some(&partner), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(used["used_by"], PARTNER);
        assert!(used["used_at"].is_string());

        let (status, error) = call(&state, Method::POST, &uri, Some(&sean), None).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["error"], "already used");

        // A used voucher can't be undone, so the points stay spent.
        let undo = format!("/api/redemptions/{}", voucher["id"]);
        let (status, _) = call(&state, Method::DELETE, &undo, Some(&sean), None).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(balance(&state, SEAN).await, 0);
    }

    #[tokio::test]
    async fn undoing_an_unused_voucher_gives_the_points_back() {
        let state = seeded_state().await;
        let sean = login(&state, SEAN).await;
        let partner = login(&state, PARTNER).await;
        let canes = create(&state, &sean, "Canes run", 100).await;
        give(&state, SEAN, 120).await;
        let (_, voucher) = redeem(&state, &sean, &canes).await;
        assert_eq!(balance(&state, SEAN).await, 20);

        // Either person can undo it; the points go back to whoever paid.
        let undo = format!("/api/redemptions/{}", voucher["id"]);
        let (status, _) = call(&state, Method::DELETE, &undo, Some(&partner), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(balance(&state, SEAN).await, 120);
        assert_eq!(balance(&state, PARTNER).await, 0);

        let (_, vouchers) = get(&state, "/api/redemptions").await;
        assert!(vouchers.as_array().unwrap().is_empty());
        let (status, _) = call(&state, Method::DELETE, &undo, Some(&sean), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let use_it = format!("/api/redemptions/{}/use", voucher["id"]);
        let (status, _) = call(&state, Method::POST, &use_it, Some(&sean), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}
