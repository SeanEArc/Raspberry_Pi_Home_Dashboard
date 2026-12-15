use axum::{
    Json,
    extract::{Query, State},
};
use chrono::NaiveDate;
use serde::Deserialize;
use utoipa::IntoParams;

use crate::{
    calendar::{self, Event},
    error::AppError,
    state::AppState,
};

/// The longest range one request can ask for.
const MAX_DAYS: i64 = 62;

#[derive(Deserialize, IntoParams)]
pub struct EventsQuery {
    /// First day, `YYYY-MM-DD`.
    from: Option<String>,
    /// Last day (inclusive), `YYYY-MM-DD`. At most 62 days after `from`.
    to: Option<String>,
}

/// Calendar events touching any day from `from` to `to`, from the server's
/// cache (refreshed every 45 minutes). The cache holds the start of this
/// month's grid (the Sunday on or before the 1st) through about six weeks
/// ahead. Sorted by start.
#[utoipa::path(
    get,
    path = "/api/events",
    params(EventsQuery),
    responses(
        (status = 200, body = Vec<Event>),
        (status = 400, description = "Missing or invalid dates"),
        (status = 503, description = "No events yet: the first fetch has not finished, or no calendar is set"),
    )
)]
pub async fn list_events(
    State(state): State<AppState>,
    Query(query): Query<EventsQuery>,
) -> Result<Json<Vec<Event>>, AppError> {
    let from = parse_date("from", query.from.as_deref())?;
    let to = parse_date("to", query.to.as_deref())?;
    if from > to {
        return Err(AppError::BadRequest("from must not be after to".into()));
    }
    if (to - from).num_days() > MAX_DAYS {
        return Err(AppError::BadRequest(format!(
            "ask for at most {MAX_DAYS} days at a time"
        )));
    }
    let events = state.events.read().await;
    let events = events
        .as_deref()
        .ok_or(AppError::Unavailable("events not available yet"))?;
    Ok(Json(calendar::between(events, from, to)))
}

fn parse_date(name: &str, value: Option<&str>) -> Result<NaiveDate, AppError> {
    let value = value.ok_or_else(|| AppError::BadRequest(format!("{name} is required")))?;
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|_| AppError::BadRequest(format!("{name} must be a date like 2026-12-13")))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;

    use crate::calendar::Event;
    use crate::routes::testing::{get, test_state};

    fn event(title: &str, start: &str, end: &str) -> Event {
        Event {
            id: format!("{title}@{start}"),
            title: title.into(),
            start: start.into(),
            end: end.into(),
            all_day: !start.contains('T'),
            owner_id: None,
        }
    }

    #[tokio::test]
    async fn is_503_before_the_first_fetch() {
        let (status, body) = get(
            &test_state().await,
            "/api/events?from=2026-12-13&to=2026-12-13",
        )
        .await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["error"], "events not available yet");
    }

    #[tokio::test]
    async fn returns_events_touching_the_range() {
        let state = test_state().await;
        *state.events.write().await = Some(vec![
            event("Trip", "2026-12-10", "2026-12-14"),
            event("Dentist", "2026-12-14T09:30", "2026-12-14T10:30"),
            event("Later", "2026-12-20T09:00", "2026-12-20T10:00"),
        ]);

        let (status, body) = get(&state, "/api/events?from=2026-12-13&to=2026-12-14").await;
        assert_eq!(status, StatusCode::OK);
        let titles: Vec<_> = body
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["title"].as_str().unwrap())
            .collect();
        assert_eq!(titles, ["Trip", "Dentist"]);
        assert_eq!(body[1]["start"], "2026-12-14T09:30");
        assert_eq!(body[1]["owner_id"], serde_json::Value::Null);
        assert_eq!(body[0]["all_day"], true);
    }

    #[tokio::test]
    async fn rejects_bad_ranges() {
        let state = test_state().await;
        *state.events.write().await = Some(vec![]);
        for (query, error) in [
            ("", "from is required"),
            ("?from=2026-12-13", "to is required"),
            (
                "?from=13/12/2026&to=2026-12-14",
                "from must be a date like 2026-12-13",
            ),
            (
                "?from=2026-12-14&to=2026-12-13",
                "from must not be after to",
            ),
            (
                "?from=2026-12-01&to=2027-03-01",
                "ask for at most 62 days at a time",
            ),
        ] {
            let (status, body) = get(&state, &format!("/api/events{query}")).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
            assert_eq!(body["error"], error, "{query}");
        }
    }
}
