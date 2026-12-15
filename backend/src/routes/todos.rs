//! Todos: list, create, edit, delete, complete and uncheck, plus skip and move
//! for repeating todos. The rules are in docs/PLAN.md, "Todos, points and rewards".
//!
//! Reading needs no login, because the mirror has none; every change does.
//! Changes that read state and then write run in a `BEGIN IMMEDIATE`
//! transaction, so two phones tapping at once are handled one after the other.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::{DateTime, Datelike, Days, Local, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, SqliteExecutor, SqlitePool, Transaction};
use utoipa::ToSchema;

use crate::{
    auth::CurrentUser,
    error::AppError,
    repeat::{self, MAX_EVERY, Rule, Unit, Weekday},
    state::AppState,
};

const DEFAULT_POINTS: i64 = 20;
const MAX_POINTS: i64 = 1000;
const MAX_TITLE_CHARS: usize = 200;
const MAX_NOTES_CHARS: usize = 2000;

// ---- API types ----

/// How a todo repeats. Every N days, or every N weeks on the given weekdays.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Repeat {
    pub unit: Unit,
    /// N in "every N days/weeks", 1 to 99.
    pub every: u32,
    /// Weekly repeats only: the days it falls on. Empty for daily repeats.
    #[serde(default)]
    pub weekdays: Vec<Weekday>,
    /// The last day of the series, if it ends.
    #[serde(default)]
    pub until: Option<NaiveDate>,
}

/// Which phone list a todo is in. Worked out from the due date each time.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum TodoList {
    /// Due today or overdue.
    Today,
    /// Due in the 6 days after today.
    Week,
    /// Due later, or no due date.
    Upcoming,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Todo {
    pub id: i64,
    pub title: String,
    pub notes: Option<String>,
    /// `null` means shared: either person can do it.
    pub assignee_id: Option<i64>,
    pub points: i64,
    /// The day it shows. For a repeat, the day the next occurrence shows.
    pub due_date: Option<NaiveDate>,
    /// Repeats only: the scheduled date of the next occurrence. Differs from
    /// `due_date` only when that occurrence was moved.
    pub occurrence_date: Option<NaiveDate>,
    pub repeat: Option<Repeat>,
    pub created_by: i64,
    /// A one-off that was completed, or a repeat whose last occurrence was.
    pub done: bool,
    /// `null` when done.
    pub list: Option<TodoList>,
}

/// One completion, for the "done" list on the phone.
#[derive(Debug, Serialize, ToSchema)]
pub struct CompletedTodo {
    pub completion_id: i64,
    pub todo_id: i64,
    pub title: String,
    /// Points earned by this completion, both people together.
    pub points: i64,
    /// The occurrence it covered.
    pub for_date: NaiveDate,
    pub completed_by: i64,
    pub with_id: Option<i64>,
    /// UTC, ISO 8601.
    pub completed_at: String,
    /// True for the todo's latest completion, the one that unchecking undoes.
    pub can_uncheck: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TodoLists {
    pub today: Vec<Todo>,
    pub week: Vec<Todo>,
    pub upcoming: Vec<Todo>,
    /// Completions from this week (since Sunday), newest first.
    pub done: Vec<CompletedTodo>,
}

/// The body for creating or editing a todo. Editing replaces every field.
#[derive(Debug, Deserialize, ToSchema)]
pub struct TodoInput {
    /// 1 to 200 characters.
    pub title: String,
    #[serde(default)]
    pub notes: Option<String>,
    /// `null` means shared.
    #[serde(default)]
    pub assignee_id: Option<i64>,
    /// 1 to 1,000. Defaults to 20.
    #[serde(default = "default_points")]
    pub points: i64,
    /// Required for a repeat, where it is the first day of the series.
    #[serde(default)]
    pub due_date: Option<NaiveDate>,
    #[serde(default)]
    pub repeat: Option<Repeat>,
}

fn default_points() -> i64 {
    DEFAULT_POINTS
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct CompleteRequest {
    /// The other person, if you did it together. The points are split evenly
    /// and the completer gets the odd point.
    #[serde(default)]
    pub with_id: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MoveRequest {
    /// The day the next occurrence should show instead.
    pub date: NaiveDate,
}

// ---- Database rows ----

struct TodoRow {
    id: i64,
    title: String,
    notes: Option<String>,
    assignee_id: Option<i64>,
    points: i64,
    due_date: Option<NaiveDate>,
    occurrence_date: Option<NaiveDate>,
    repeat_unit: Option<String>,
    repeat_every: Option<i64>,
    repeat_weekdays: Option<i64>,
    repeat_start: Option<NaiveDate>,
    repeat_until: Option<NaiveDate>,
    created_by: i64,
    done: bool,
}

impl TodoRow {
    fn rule(&self) -> Option<Rule> {
        Some(Rule {
            unit: Unit::parse(self.repeat_unit.as_deref()?)?,
            every: u32::try_from(self.repeat_every?).ok()?,
            weekdays: self.repeat_weekdays.unwrap_or(0) as u8,
            start: self.repeat_start?,
            until: self.repeat_until,
        })
    }

    fn into_todo(self, today: NaiveDate) -> Todo {
        let repeat = self.rule().map(|rule| Repeat {
            unit: rule.unit,
            every: rule.every,
            weekdays: repeat::mask_to_weekdays(rule.weekdays),
            until: rule.until,
        });
        Todo {
            id: self.id,
            title: self.title,
            notes: self.notes,
            assignee_id: self.assignee_id,
            points: self.points,
            due_date: self.due_date,
            occurrence_date: self.occurrence_date,
            repeat,
            created_by: self.created_by,
            done: self.done,
            list: (!self.done).then(|| list_for(self.due_date, today)),
        }
    }
}

/// The Sunday that starts the week `day` is in. Weeks run Sunday to Saturday.
fn week_start(day: NaiveDate) -> NaiveDate {
    day - Days::new(u64::from(day.weekday().num_days_from_sunday()))
}

fn list_for(due_date: Option<NaiveDate>, today: NaiveDate) -> TodoList {
    let saturday = week_start(today) + Days::new(6);
    match due_date {
        Some(due) if due <= today => TodoList::Today,
        Some(due) if due <= saturday => TodoList::Week,
        _ => TodoList::Upcoming,
    }
}

// A todo is done when it has an active completion for its current occurrence:
// the occurrence date for a repeat, the due date for a dated one-off, or any
// date for an undated one-off. The same expression is in `open_rows`.

async fn fetch_row<'e>(db: impl SqliteExecutor<'e>, id: i64) -> Result<TodoRow, AppError> {
    sqlx::query_as!(
        TodoRow,
        r#"SELECT id, title, notes, assignee_id, points,
               due_date AS "due_date: NaiveDate",
               occurrence_date AS "occurrence_date: NaiveDate",
               repeat_unit, repeat_every, repeat_weekdays,
               repeat_start AS "repeat_start: NaiveDate",
               repeat_until AS "repeat_until: NaiveDate",
               created_by,
               EXISTS (
                   SELECT 1 FROM completions c
                   WHERE c.todo_id = todos.id AND c.undone_at IS NULL
                     AND c.for_date = COALESCE(todos.occurrence_date, todos.due_date, c.for_date)
               ) AS "done!: bool"
           FROM todos
           WHERE id = ? AND deleted_at IS NULL"#,
        id
    )
    .fetch_optional(db)
    .await?
    .ok_or(AppError::NotFound)
}

async fn open_rows(db: &SqlitePool) -> Result<Vec<TodoRow>, AppError> {
    Ok(sqlx::query_as!(
        TodoRow,
        r#"SELECT id, title, notes, assignee_id, points,
               due_date AS "due_date: NaiveDate",
               occurrence_date AS "occurrence_date: NaiveDate",
               repeat_unit, repeat_every, repeat_weekdays,
               repeat_start AS "repeat_start: NaiveDate",
               repeat_until AS "repeat_until: NaiveDate",
               created_by,
               FALSE AS "done!: bool"
           FROM todos
           WHERE deleted_at IS NULL
             AND NOT EXISTS (
                 SELECT 1 FROM completions c
                 WHERE c.todo_id = todos.id AND c.undone_at IS NULL
                   AND c.for_date = COALESCE(todos.occurrence_date, todos.due_date, c.for_date)
             )
           ORDER BY due_date IS NULL, due_date, id"#
    )
    .fetch_all(db)
    .await?)
}

async fn user_exists<'e>(db: impl SqliteExecutor<'e>, id: i64) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM users WHERE id = ?) AS "exists!: bool""#,
        id
    )
    .fetch_one(db)
    .await?)
}

pub(super) async fn begin_write(
    state: &AppState,
) -> Result<Transaction<'static, Sqlite>, AppError> {
    Ok(state.db.begin_with("BEGIN IMMEDIATE").await?)
}

/// A timestamp as stored in the database: UTC, `2026-12-12T18:30:00Z`.
pub(super) fn stamp(time: DateTime<Local>) -> String {
    time.with_timezone(&Utc)
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

// ---- Validation and scheduling ----

fn bad(message: impl Into<String>) -> AppError {
    AppError::BadRequest(message.into())
}

struct ValidInput {
    title: String,
    notes: Option<String>,
    assignee_id: Option<i64>,
    points: i64,
    due_date: Option<NaiveDate>,
    /// For a repeat, `start` is the input's due date.
    rule: Option<Rule>,
}

async fn validate(db: &SqlitePool, input: TodoInput) -> Result<ValidInput, AppError> {
    let title = input.title.trim().to_string();
    if title.is_empty() || title.chars().count() > MAX_TITLE_CHARS {
        return Err(bad("the title must be 1 to 200 characters"));
    }
    let notes = input
        .notes
        .map(|notes| notes.trim().to_string())
        .filter(|notes| !notes.is_empty());
    if notes
        .as_ref()
        .is_some_and(|notes| notes.chars().count() > MAX_NOTES_CHARS)
    {
        return Err(bad("notes can be at most 2,000 characters"));
    }
    if !(1..=MAX_POINTS).contains(&input.points) {
        return Err(bad("points must be 1 to 1,000"));
    }
    if let Some(assignee) = input.assignee_id
        && !user_exists(db, assignee).await?
    {
        return Err(bad("unknown assignee"));
    }

    let rule = match input.repeat {
        None => None,
        Some(repeat) => {
            let start = input
                .due_date
                .ok_or_else(|| bad("a repeating todo needs a due date: its first day"))?;
            if !(1..=MAX_EVERY).contains(&repeat.every) {
                return Err(bad("repeat every must be 1 to 99"));
            }
            let weekdays = repeat::weekdays_to_mask(&repeat.weekdays);
            match repeat.unit {
                Unit::Week if weekdays == 0 => return Err(bad("pick at least one weekday")),
                Unit::Day if weekdays != 0 => {
                    return Err(bad("weekdays are for weekly repeats only"));
                }
                _ => {}
            }
            if repeat.until.is_some_and(|until| until < start) {
                return Err(bad("the end date is before the due date"));
            }
            Some(Rule {
                unit: repeat.unit,
                every: repeat.every,
                weekdays,
                start,
                until: repeat.until,
            })
        }
    };

    Ok(ValidInput {
        title,
        notes,
        assignee_id: input.assignee_id,
        points: input.points,
        due_date: input.due_date,
        rule,
    })
}

/// The dates and repeat columns to store.
struct Schedule {
    due_date: Option<NaiveDate>,
    occurrence_date: Option<NaiveDate>,
    rule: Option<Rule>,
}

impl Schedule {
    /// A fresh schedule: a repeat's first occurrence is its first scheduled day
    /// on or after the due date (a weekly Mon/Thu repeat entered for a
    /// Wednesday starts on Thursday).
    fn new(due_date: Option<NaiveDate>, rule: Option<Rule>) -> Result<Schedule, AppError> {
        let Some(rule) = rule else {
            return Ok(Schedule {
                due_date,
                occurrence_date: None,
                rule: None,
            });
        };
        let first = rule
            .first_on_or_after(rule.start)
            .ok_or_else(|| bad("the repeat has no days before its end date"))?;
        Ok(Schedule {
            due_date: Some(first),
            occurrence_date: Some(first),
            rule: Some(rule),
        })
    }

    fn unit(&self) -> Option<&'static str> {
        self.rule.as_ref().map(|rule| rule.unit.as_str())
    }
    fn every(&self) -> Option<i64> {
        self.rule.as_ref().map(|rule| i64::from(rule.every))
    }
    fn weekdays(&self) -> Option<i64> {
        self.rule
            .as_ref()
            .filter(|rule| rule.unit == Unit::Week)
            .map(|rule| i64::from(rule.weekdays))
    }
    fn start(&self) -> Option<NaiveDate> {
        self.rule.as_ref().map(|rule| rule.start)
    }
    fn until(&self) -> Option<NaiveDate> {
        self.rule.as_ref().and_then(|rule| rule.until)
    }
}

/// How a completion's points are shared: (user, points) pairs, never zero.
fn split_points(points: i64, completer: i64, with: Option<i64>) -> Vec<(i64, i64)> {
    match with {
        None => vec![(completer, points)],
        Some(other) => {
            let other_share = points / 2;
            [(completer, points - other_share), (other, other_share)]
                .into_iter()
                .filter(|&(_, share)| share > 0)
                .collect()
        }
    }
}

// ---- Handlers ----

/// Open todos sorted into Today, Week (through Saturday) and Upcoming, plus
/// this week's completions. Weeks run Sunday to Saturday.
#[utoipa::path(get, path = "/api/todos", responses((status = 200, body = TodoLists)))]
pub async fn list_todos(State(state): State<AppState>) -> Result<Json<TodoLists>, AppError> {
    let now = state.now();
    let today = now.date_naive();

    let mut lists = TodoLists {
        today: vec![],
        week: vec![],
        upcoming: vec![],
        done: vec![],
    };
    for row in open_rows(&state.db).await? {
        let todo = row.into_todo(today);
        match todo.list {
            Some(TodoList::Today) => lists.today.push(todo),
            Some(TodoList::Week) => lists.week.push(todo),
            _ => lists.upcoming.push(todo),
        }
    }

    // Local midnight at the start of Sunday, as a stored UTC timestamp.
    let sunday = week_start(today);
    let since = sunday
        .and_hms_opt(0, 0, 0)
        .and_then(|midnight| midnight.and_local_timezone(Local).earliest())
        .map(stamp)
        .unwrap_or_else(|| stamp(now - chrono::Duration::days(7)));
    lists.done = sqlx::query_as!(
        CompletedTodo,
        r#"SELECT c.id AS "completion_id!", c.todo_id, t.title,
               (SELECT COALESCE(SUM(p.delta), 0) FROM point_ledger p
                WHERE p.reason = 'completion' AND p.ref_id = c.id) AS "points!: i64",
               c.for_date AS "for_date: NaiveDate",
               c.completed_by, c.with_id, c.completed_at,
               c.id = (SELECT MAX(l.id) FROM completions l
                       WHERE l.todo_id = c.todo_id AND l.undone_at IS NULL) AS "can_uncheck!: bool"
           FROM completions c JOIN todos t ON t.id = c.todo_id
           WHERE c.undone_at IS NULL AND t.deleted_at IS NULL AND c.completed_at >= ?
           ORDER BY c.completed_at DESC, c.id DESC"#,
        since
    )
    .fetch_all(&state.db)
    .await?;

    Ok(Json(lists))
}

/// Adds a todo. A repeat starts on its first scheduled day on or after `due_date`.
#[utoipa::path(
    post,
    path = "/api/todos",
    security(("bearer" = [])),
    request_body = TodoInput,
    responses(
        (status = 201, body = Todo),
        (status = 400, description = "Invalid input; `error` says why"),
        (status = 401, description = "Not logged in"),
    )
)]
pub async fn create_todo(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(input): Json<TodoInput>,
) -> Result<(StatusCode, Json<Todo>), AppError> {
    let input = validate(&state.db, input).await?;
    let schedule = Schedule::new(input.due_date, input.rule)?;
    let now = state.now();
    let created_at = stamp(now);
    let (unit, every, weekdays, start, until) = (
        schedule.unit(),
        schedule.every(),
        schedule.weekdays(),
        schedule.start(),
        schedule.until(),
    );

    let id = sqlx::query!(
        "INSERT INTO todos (title, notes, assignee_id, points, due_date, occurrence_date,
                            repeat_unit, repeat_every, repeat_weekdays, repeat_start, repeat_until,
                            created_by, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        input.title,
        input.notes,
        input.assignee_id,
        input.points,
        schedule.due_date,
        schedule.occurrence_date,
        unit,
        every,
        weekdays,
        start,
        until,
        user.id,
        created_at
    )
    .execute(&state.db)
    .await?
    .last_insert_rowid();

    let todo = fetch_row(&state.db, id).await?.into_todo(now.date_naive());
    Ok((StatusCode::CREATED, Json(todo)))
}

/// Replaces a todo's fields. Keeping a repeat's rule and due date keeps its
/// schedule (including a moved occurrence); changing either starts the series
/// again from the due date. Points already earned don't change.
#[utoipa::path(
    put,
    path = "/api/todos/{id}",
    security(("bearer" = [])),
    params(("id" = i64, Path, description = "Todo id")),
    request_body = TodoInput,
    responses(
        (status = 200, body = Todo),
        (status = 400, description = "Invalid input; `error` says why"),
        (status = 401, description = "Not logged in"),
        (status = 404, description = "No such todo, or it was deleted"),
    )
)]
pub async fn update_todo(
    State(state): State<AppState>,
    CurrentUser(_user): CurrentUser,
    Path(id): Path<i64>,
    Json(input): Json<TodoInput>,
) -> Result<Json<Todo>, AppError> {
    let input = validate(&state.db, input).await?;
    let mut tx = begin_write(&state).await?;
    let existing = fetch_row(&mut *tx, id).await?;

    let schedule = match (existing.rule(), input.rule) {
        (Some(old), Some(new))
            if old.unit == new.unit
                && old.every == new.every
                && old.weekdays == new.weekdays
                && input.due_date == existing.due_date =>
        {
            // Same schedule: only the end date can change.
            if new
                .until
                .zip(existing.occurrence_date)
                .is_some_and(|(until, occurrence)| until < occurrence)
            {
                return Err(bad("the end date is before the next occurrence"));
            }
            Schedule {
                due_date: existing.due_date,
                occurrence_date: existing.occurrence_date,
                rule: Some(Rule {
                    until: new.until,
                    ..old
                }),
            }
        }
        (_, rule) => Schedule::new(input.due_date, rule)?,
    };
    let (unit, every, weekdays, start, until) = (
        schedule.unit(),
        schedule.every(),
        schedule.weekdays(),
        schedule.start(),
        schedule.until(),
    );

    sqlx::query!(
        "UPDATE todos
         SET title = ?, notes = ?, assignee_id = ?, points = ?, due_date = ?, occurrence_date = ?,
             repeat_unit = ?, repeat_every = ?, repeat_weekdays = ?, repeat_start = ?, repeat_until = ?
         WHERE id = ?",
        input.title,
        input.notes,
        input.assignee_id,
        input.points,
        schedule.due_date,
        schedule.occurrence_date,
        unit,
        every,
        weekdays,
        start,
        until,
        id
    )
    .execute(&mut *tx)
    .await?;

    let todo = fetch_row(&mut *tx, id).await?;
    tx.commit().await?;
    Ok(Json(todo.into_todo(state.now().date_naive())))
}

/// Hides a todo. The row stays, so points already earned keep their history.
#[utoipa::path(
    delete,
    path = "/api/todos/{id}",
    security(("bearer" = [])),
    params(("id" = i64, Path, description = "Todo id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 401, description = "Not logged in"),
        (status = 404, description = "No such todo, or it was already deleted"),
    )
)]
pub async fn delete_todo(
    State(state): State<AppState>,
    CurrentUser(_user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    let deleted_at = stamp(state.now());
    let result = sqlx::query!(
        "UPDATE todos SET deleted_at = ? WHERE id = ? AND deleted_at IS NULL",
        deleted_at,
        id
    )
    .execute(&state.db)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Marks the todo (or a repeat's current occurrence) done and awards the
/// points to the logged-in user, split with `with_id` if given. A repeat
/// moves on to its first scheduled day after today (or after the occurrence,
/// if done early).
#[utoipa::path(
    post,
    path = "/api/todos/{id}/complete",
    security(("bearer" = [])),
    params(("id" = i64, Path, description = "Todo id")),
    request_body(content = Option<CompleteRequest>, description = "Optional; send `{}` or nothing when done alone"),
    responses(
        (status = 200, body = Todo),
        (status = 400, description = "`with_id` is unknown or yourself"),
        (status = 401, description = "Not logged in"),
        (status = 404, description = "No such todo, or it was deleted"),
        (status = 409, description = "Already done"),
    )
)]
pub async fn complete_todo(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
    body: Option<Json<CompleteRequest>>,
) -> Result<Json<Todo>, AppError> {
    let with_id = body.and_then(|Json(body)| body.with_id);
    if let Some(other) = with_id {
        if other == user.id {
            return Err(bad("\"with\" must be the other person"));
        }
        if !user_exists(&state.db, other).await? {
            return Err(bad("unknown user in \"with\""));
        }
    }
    let now = state.now();
    let today = now.date_naive();
    let completed_at = stamp(now);

    let mut tx = begin_write(&state).await?;
    let row = fetch_row(&mut *tx, id).await?;
    if row.done {
        return Err(AppError::Conflict("already done"));
    }
    let for_date = row.occurrence_date.or(row.due_date).unwrap_or(today);

    let completion_id = sqlx::query!(
        "INSERT INTO completions (todo_id, for_date, completed_by, with_id, completed_at)
         VALUES (?, ?, ?, ?, ?)",
        id,
        for_date,
        user.id,
        with_id,
        completed_at
    )
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();

    for (user_id, delta) in split_points(row.points, user.id, with_id) {
        sqlx::query!(
            "INSERT INTO point_ledger (user_id, delta, reason, ref_id, created_at)
             VALUES (?, ?, 'completion', ?, ?)",
            user_id,
            delta,
            completion_id,
            completed_at
        )
        .execute(&mut *tx)
        .await?;
    }

    // A repeat moves on; if the series has ended, it stays done on its last day.
    if let Some(next) = row
        .rule()
        .and_then(|rule| rule.next_after(for_date.max(today)))
    {
        sqlx::query!(
            "UPDATE todos SET due_date = ?, occurrence_date = ? WHERE id = ?",
            next,
            next,
            id
        )
        .execute(&mut *tx)
        .await?;
    }

    let row = fetch_row(&mut *tx, id).await?;
    tx.commit().await?;
    Ok(Json(row.into_todo(today)))
}

/// Undoes the todo's latest completion: the points come back off with
/// cancelling ledger rows, and a repeat goes back to the occurrence it covered.
#[utoipa::path(
    delete,
    path = "/api/todos/{id}/complete",
    security(("bearer" = [])),
    params(("id" = i64, Path, description = "Todo id")),
    responses(
        (status = 200, body = Todo),
        (status = 401, description = "Not logged in"),
        (status = 404, description = "No such todo, or it was deleted"),
        (status = 409, description = "Nothing to uncheck"),
    )
)]
pub async fn uncheck_todo(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<Todo>, AppError> {
    let now = state.now();
    let undone_at = stamp(now);

    let mut tx = begin_write(&state).await?;
    let row = fetch_row(&mut *tx, id).await?;
    let latest = sqlx::query!(
        r#"SELECT id AS "id!", for_date AS "for_date: NaiveDate" FROM completions
           WHERE todo_id = ? AND undone_at IS NULL
           ORDER BY id DESC LIMIT 1"#,
        id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::Conflict("nothing to uncheck"))?;

    sqlx::query!(
        "UPDATE completions SET undone_at = ?, undone_by = ? WHERE id = ?",
        undone_at,
        user.id,
        latest.id
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO point_ledger (user_id, delta, reason, ref_id, created_at)
         SELECT user_id, -delta, reason, ref_id, ?
         FROM point_ledger
         WHERE reason = 'completion' AND ref_id = ? AND delta > 0",
        undone_at,
        latest.id
    )
    .execute(&mut *tx)
    .await?;

    if row.rule().is_some() {
        sqlx::query!(
            "UPDATE todos SET due_date = ?, occurrence_date = ? WHERE id = ?",
            latest.for_date,
            latest.for_date,
            id
        )
        .execute(&mut *tx)
        .await?;
    }

    let row = fetch_row(&mut *tx, id).await?;
    tx.commit().await?;
    Ok(Json(row.into_todo(now.date_naive())))
}

/// Repeats only: skips the current occurrence with no points and no
/// completion. An overdue repeat skips to today at the earliest.
#[utoipa::path(
    post,
    path = "/api/todos/{id}/skip",
    security(("bearer" = [])),
    params(("id" = i64, Path, description = "Todo id")),
    responses(
        (status = 200, body = Todo),
        (status = 400, description = "Not a repeating todo"),
        (status = 401, description = "Not logged in"),
        (status = 404, description = "No such todo, or it was deleted"),
        (status = 409, description = "Already done, or this is the last occurrence"),
    )
)]
pub async fn skip_todo(
    State(state): State<AppState>,
    CurrentUser(_user): CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<Todo>, AppError> {
    let today = state.now().date_naive();
    let mut tx = begin_write(&state).await?;
    let row = fetch_row(&mut *tx, id).await?;
    let (rule, occurrence) = repeat_parts(&row)?;

    let yesterday = today.pred_opt().unwrap_or(today);
    let next = rule
        .next_after(occurrence.max(yesterday))
        .ok_or(AppError::Conflict(
            "this is the last occurrence: delete the todo or change its end date",
        ))?;
    sqlx::query!(
        "UPDATE todos SET due_date = ?, occurrence_date = ? WHERE id = ?",
        next,
        next,
        id
    )
    .execute(&mut *tx)
    .await?;

    let row = fetch_row(&mut *tx, id).await?;
    tx.commit().await?;
    Ok(Json(row.into_todo(today)))
}

/// Repeats only: shows the current occurrence on another day, before the
/// following occurrence. The schedule carries on as before once it's done.
#[utoipa::path(
    post,
    path = "/api/todos/{id}/move",
    security(("bearer" = [])),
    params(("id" = i64, Path, description = "Todo id")),
    request_body = MoveRequest,
    responses(
        (status = 200, body = Todo),
        (status = 400, description = "Not a repeating todo, or the date is on or after the following occurrence"),
        (status = 401, description = "Not logged in"),
        (status = 404, description = "No such todo, or it was deleted"),
        (status = 409, description = "Already done"),
    )
)]
pub async fn move_todo(
    State(state): State<AppState>,
    CurrentUser(_user): CurrentUser,
    Path(id): Path<i64>,
    Json(request): Json<MoveRequest>,
) -> Result<Json<Todo>, AppError> {
    let today = state.now().date_naive();
    let mut tx = begin_write(&state).await?;
    let row = fetch_row(&mut *tx, id).await?;
    let (rule, occurrence) = repeat_parts(&row)?;

    if let Some(following) = rule.next_after(occurrence)
        && request.date >= following
    {
        return Err(bad(format!(
            "pick a day before the following occurrence on {following}"
        )));
    }
    sqlx::query!(
        "UPDATE todos SET due_date = ? WHERE id = ?",
        request.date,
        id
    )
    .execute(&mut *tx)
    .await?;

    let row = fetch_row(&mut *tx, id).await?;
    tx.commit().await?;
    Ok(Json(row.into_todo(today)))
}

/// The rule and current occurrence of an open repeating todo.
fn repeat_parts(row: &TodoRow) -> Result<(Rule, NaiveDate), AppError> {
    let rule = row.rule().ok_or_else(|| {
        bad("only repeating todos can be skipped or moved; edit the due date instead")
    })?;
    if row.done {
        return Err(AppError::Conflict("already done"));
    }
    let occurrence = row.occurrence_date.ok_or_else(|| {
        AppError::Internal(format!("repeating todo {} has no occurrence", row.id))
    })?;
    Ok((rule, occurrence))
}

#[cfg(test)]
mod tests {
    use axum::http::{Method, StatusCode};
    use chrono::TimeZone;
    use serde_json::{Value, json};

    use super::DEFAULT_POINTS;

    use crate::routes::testing::{PARTNER, SEAN, call, get, login, seeded_state};
    use crate::state::AppState;

    // December 2026: Sat 12, Sun 13, Mon 14, Tue 15, Wed 16, Thu 17, Fri 18,
    // Sat 19, Sun 20, Mon 21, Tue 22. Weeks run Sunday to Saturday.

    /// Sets "now" to noon on the given December 2026 day.
    macro_rules! on_day {
        ($state:expr, $day:literal) => {
            $state.clock = || {
                chrono::Local
                    .with_ymd_and_hms(2026, 12, $day, 12, 0, 0)
                    .unwrap()
            };
        };
    }

    async fn setup() -> (AppState, String, String) {
        let mut state = seeded_state().await;
        on_day!(state, 14);
        let sean = login(&state, SEAN).await;
        let partner = login(&state, PARTNER).await;
        (state, sean, partner)
    }

    async fn create(state: &AppState, token: &str, body: Value) -> Value {
        let (status, todo) = call(state, Method::POST, "/api/todos", Some(token), Some(body)).await;
        assert_eq!(status, StatusCode::CREATED, "{todo}");
        todo
    }

    async fn post(
        state: &AppState,
        token: &str,
        uri: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        call(state, Method::POST, uri, Some(token), body).await
    }

    async fn uncheck(state: &AppState, token: &str, id: &Value) -> (StatusCode, Value) {
        call(
            state,
            Method::DELETE,
            &format!("/api/todos/{id}/complete"),
            Some(token),
            None,
        )
        .await
    }

    /// (Sean's balance, Partner's balance).
    async fn balances(state: &AppState) -> (i64, i64) {
        let balance = |user: i64| async move {
            sqlx::query_scalar!(
                r#"SELECT COALESCE(SUM(delta), 0) AS "sum!: i64" FROM point_ledger WHERE user_id = ?"#,
                user
            )
            .fetch_one(&state.db)
            .await
            .unwrap()
        };
        (balance(SEAN).await, balance(PARTNER).await)
    }

    fn titles(list: &Value) -> Vec<&str> {
        list.as_array()
            .unwrap()
            .iter()
            .map(|todo| todo["title"].as_str().unwrap())
            .collect()
    }

    fn laundry() -> Value {
        json!({ "title": "Laundry", "due_date": "2026-12-14",
                "repeat": { "unit": "week", "every": 1, "weekdays": ["mon", "thu"] } })
    }

    #[tokio::test]
    async fn new_todos_use_defaults_and_sort_into_lists() {
        let (state, sean, _) = setup().await;
        for (title, due) in [
            ("Someday", Value::Null),
            ("Today", json!("2026-12-14")),
            ("Overdue", json!("2026-12-13")),
            ("Saturday", json!("2026-12-19")),
            ("Next Sunday", json!("2026-12-20")),
        ] {
            create(&state, &sean, json!({ "title": title, "due_date": due })).await;
        }

        let (status, lists) = get(&state, "/api/todos").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(titles(&lists["today"]), ["Overdue", "Today"]);
        assert_eq!(titles(&lists["week"]), ["Saturday"]);
        assert_eq!(titles(&lists["upcoming"]), ["Next Sunday", "Someday"]);
        let first = &lists["today"][0];
        assert_eq!(first["points"], DEFAULT_POINTS);
        assert_eq!(first["assignee_id"], Value::Null);
        assert_eq!(first["created_by"], SEAN);
        assert_eq!(first["list"], "today");
    }

    #[tokio::test]
    async fn the_done_list_covers_sunday_to_saturday() {
        let (mut state, sean, _) = setup().await;
        let first = create(&state, &sean, json!({ "title": "Saturday chore" })).await;
        let second = create(&state, &sean, json!({ "title": "Sunday chore" })).await;

        on_day!(state, 12);
        post(
            &state,
            &sean,
            &format!("/api/todos/{}/complete", first["id"]),
            None,
        )
        .await;
        on_day!(state, 13);
        post(
            &state,
            &sean,
            &format!("/api/todos/{}/complete", second["id"]),
            None,
        )
        .await;

        // Saturday the 19th is still the week that started on Sunday the 13th.
        on_day!(state, 19);
        let (_, lists) = get(&state, "/api/todos").await;
        assert_eq!(titles(&lists["done"]), ["Sunday chore"]);

        // A new week starts on Sunday the 20th.
        on_day!(state, 20);
        let (_, lists) = get(&state, "/api/todos").await;
        assert!(titles(&lists["done"]).is_empty());
    }

    #[tokio::test]
    async fn changes_need_a_login_but_reading_does_not() {
        let (state, _, _) = setup().await;
        let (status, _) = call(
            &state,
            Method::POST,
            "/api/todos",
            None,
            Some(json!({ "title": "x" })),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, _) = post(&state, "bad-token", "/api/todos/1/complete", None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, _) = get(&state, "/api/todos").await;
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn invalid_input_is_rejected() {
        let (state, sean, _) = setup().await;
        let week = |extra: Value| {
            let mut body = json!({ "title": "x", "due_date": "2026-12-14",
                                   "repeat": { "unit": "week", "every": 1, "weekdays": ["mon"] } });
            for (key, value) in extra.as_object().unwrap() {
                body["repeat"][key] = value.clone();
            }
            body
        };
        for body in [
            json!({ "title": "   " }),
            json!({ "title": "x".repeat(201) }),
            json!({ "title": "x", "points": 0 }),
            json!({ "title": "x", "points": 1001 }),
            json!({ "title": "x", "assignee_id": 99 }),
            json!({ "title": "x", "repeat": { "unit": "day", "every": 1 } }),
            week(json!({ "weekdays": [] })),
            week(json!({ "every": 0 })),
            week(json!({ "every": 100 })),
            week(json!({ "until": "2026-12-13" })),
            week(json!({ "unit": "day" })),
            // Every Sunday from Monday the 14th until Saturday the 19th: no days.
            week(json!({ "weekdays": ["sun"], "until": "2026-12-19" })),
        ] {
            let (status, error) = call(
                &state,
                Method::POST,
                "/api/todos",
                Some(&sean),
                Some(body.clone()),
            )
            .await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{body} gave {error}");
            assert!(error["error"].is_string());
        }
        // Not a real date: rejected while reading the JSON.
        let (status, _) = call(
            &state,
            Method::POST,
            "/api/todos",
            Some(&sean),
            Some(json!({ "title": "x", "due_date": "2026-02-30" })),
        )
        .await;
        assert!(status.is_client_error());
    }

    #[tokio::test]
    async fn completing_gives_the_completer_the_points() {
        let (state, _, partner) = setup().await;
        let todo = create(
            &state,
            &partner,
            json!({ "title": "Trash", "assignee_id": SEAN, "due_date": "2026-12-14" }),
        )
        .await;
        let uri = format!("/api/todos/{}/complete", todo["id"]);

        // Partner does Sean's todo, sending no body at all.
        let (status, done) = post(&state, &partner, &uri, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(done["done"], true);
        assert_eq!(done["list"], Value::Null);
        assert_eq!(balances(&state).await, (0, DEFAULT_POINTS));

        let (status, error) = post(&state, &partner, &uri, Some(json!({}))).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["error"], "already done");
        assert_eq!(balances(&state).await, (0, DEFAULT_POINTS));

        let (_, lists) = get(&state, "/api/todos").await;
        assert!(titles(&lists["today"]).is_empty());
        let entry = &lists["done"][0];
        assert_eq!(entry["title"], "Trash");
        assert_eq!(entry["completed_by"], PARTNER);
        assert_eq!(entry["points"], DEFAULT_POINTS);
        assert_eq!(entry["for_date"], "2026-12-14");
        assert_eq!(entry["can_uncheck"], true);
    }

    #[tokio::test]
    async fn doing_it_together_splits_the_points() {
        let (state, sean, _) = setup().await;
        let five = create(&state, &sean, json!({ "title": "Dishes", "points": 5 })).await;
        let one = create(&state, &sean, json!({ "title": "Tiny", "points": 1 })).await;

        let (status, _) = post(
            &state,
            &sean,
            &format!("/api/todos/{}/complete", five["id"]),
            Some(json!({ "with_id": SEAN })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, _) = post(
            &state,
            &sean,
            &format!("/api/todos/{}/complete", five["id"]),
            Some(json!({ "with_id": 99 })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);

        let (status, _) = post(
            &state,
            &sean,
            &format!("/api/todos/{}/complete", five["id"]),
            Some(json!({ "with_id": PARTNER })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(balances(&state).await, (3, 2));

        // One point can't be split: the completer gets it and no zero row is written.
        let (status, _) = post(
            &state,
            &sean,
            &format!("/api/todos/{}/complete", one["id"]),
            Some(json!({ "with_id": PARTNER })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(balances(&state).await, (4, 2));
    }

    #[tokio::test]
    async fn unchecking_takes_the_points_back_and_keeps_history() {
        let (state, sean, partner) = setup().await;
        let todo = create(&state, &sean, json!({ "title": "Vacuum", "points": 7 })).await;
        let uri = format!("/api/todos/{}/complete", todo["id"]);
        post(&state, &sean, &uri, Some(json!({ "with_id": PARTNER }))).await;
        assert_eq!(balances(&state).await, (4, 3));

        let (status, open) = uncheck(&state, &partner, &todo["id"]).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(open["done"], false);
        assert_eq!(balances(&state).await, (0, 0));
        let rows = sqlx::query_scalar!("SELECT COUNT(*) FROM point_ledger")
            .fetch_one(&state.db)
            .await
            .unwrap();
        assert_eq!(
            rows, 4,
            "two awards and two cancelling rows; nothing deleted"
        );
        let undone_by = sqlx::query_scalar!("SELECT undone_by FROM completions")
            .fetch_one(&state.db)
            .await
            .unwrap();
        assert_eq!(undone_by, Some(PARTNER));

        let (status, _) = uncheck(&state, &partner, &todo["id"]).await;
        assert_eq!(status, StatusCode::CONFLICT);

        // It can be done again afterwards.
        let (status, _) = post(&state, &partner, &uri, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(balances(&state).await, (0, 7));
    }

    #[tokio::test]
    async fn a_repeat_moves_on_when_done_early_or_late() {
        let (mut state, sean, _) = setup().await;
        let todo = create(&state, &sean, laundry()).await;
        assert_eq!(todo["due_date"], "2026-12-14");
        assert_eq!(todo["repeat"]["weekdays"], json!(["mon", "thu"]));
        let uri = format!("/api/todos/{}/complete", todo["id"]);

        let (_, todo) = post(&state, &sean, &uri, None).await;
        assert_eq!(todo["due_date"], "2026-12-17");
        assert_eq!(todo["done"], false);
        assert_eq!(todo["list"], "week");

        // Done early on Wednesday for Thursday: moves to Monday.
        on_day!(state, 16);
        let (_, todo) = post(&state, &sean, &uri, None).await;
        assert_eq!(todo["due_date"], "2026-12-21");

        // Done late on Tuesday for Monday: moves to Thursday.
        on_day!(state, 22);
        let (_, todo) = post(&state, &sean, &uri, None).await;
        assert_eq!(todo["due_date"], "2026-12-24");
        assert_eq!(todo["occurrence_date"], "2026-12-24");
        assert_eq!(balances(&state).await, (3 * DEFAULT_POINTS, 0));
    }

    #[tokio::test]
    async fn a_missed_repeat_stays_one_item_and_pays_once() {
        let (mut state, sean, _) = setup().await;
        let todo = create(
            &state,
            &sean,
            json!({ "title": "Dishes", "due_date": "2026-12-14",
                                                "repeat": { "unit": "day", "every": 1 } }),
        )
        .await;
        on_day!(state, 17);
        let (_, lists) = get(&state, "/api/todos").await;
        assert_eq!(titles(&lists["today"]), ["Dishes"]);

        let (_, todo) = post(
            &state,
            &sean,
            &format!("/api/todos/{}/complete", todo["id"]),
            None,
        )
        .await;
        assert_eq!(todo["due_date"], "2026-12-18");
        assert_eq!(balances(&state).await, (DEFAULT_POINTS, 0));
    }

    #[tokio::test]
    async fn unchecking_a_repeat_goes_back_to_its_occurrence() {
        let (state, sean, _) = setup().await;
        let todo = create(&state, &sean, laundry()).await;
        post(
            &state,
            &sean,
            &format!("/api/todos/{}/complete", todo["id"]),
            None,
        )
        .await;

        let (status, todo) = uncheck(&state, &sean, &todo["id"]).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(todo["due_date"], "2026-12-14");
        assert_eq!(todo["occurrence_date"], "2026-12-14");
        assert_eq!(todo["list"], "today");
        assert_eq!(balances(&state).await, (0, 0));
    }

    #[tokio::test]
    async fn skipping_moves_to_the_next_occurrence_without_points() {
        let (mut state, sean, _) = setup().await;
        let laundry = create(&state, &sean, laundry()).await;
        let one_off = create(&state, &sean, json!({ "title": "Once" })).await;

        // "No laundry this Thursday", said on Wednesday after Monday's was done.
        post(
            &state,
            &sean,
            &format!("/api/todos/{}/complete", laundry["id"]),
            None,
        )
        .await;
        on_day!(state, 16);
        let (status, todo) = post(
            &state,
            &sean,
            &format!("/api/todos/{}/skip", laundry["id"]),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(todo["due_date"], "2026-12-21");
        assert_eq!(balances(&state).await, (DEFAULT_POINTS, 0));

        let (status, _) = post(
            &state,
            &sean,
            &format!("/api/todos/{}/skip", one_off["id"]),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);

        // An overdue daily repeat skips to today at the earliest.
        let dishes = create(
            &state,
            &sean,
            json!({ "title": "Dishes", "due_date": "2026-12-14",
                                                  "repeat": { "unit": "day", "every": 1 } }),
        )
        .await;
        let (_, todo) = post(
            &state,
            &sean,
            &format!("/api/todos/{}/skip", dishes["id"]),
            None,
        )
        .await;
        assert_eq!(todo["due_date"], "2026-12-16");

        // The last occurrence can't be skipped.
        let ending = create(
            &state,
            &sean,
            json!({ "title": "Ending", "due_date": "2026-12-17",
            "repeat": { "unit": "week", "every": 1, "weekdays": ["thu"], "until": "2026-12-20" } }),
        )
        .await;
        let (status, _) = post(
            &state,
            &sean,
            &format!("/api/todos/{}/skip", ending["id"]),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn moving_an_occurrence_keeps_the_schedule() {
        let (mut state, sean, _) = setup().await;
        let todo = create(&state, &sean, laundry()).await;
        let id = &todo["id"];
        post(&state, &sean, &format!("/api/todos/{id}/complete"), None).await;
        on_day!(state, 16);

        // Thursday's laundry on Wednesday instead.
        let (status, _) = post(
            &state,
            &sean,
            &format!("/api/todos/{id}/move"),
            Some(json!({ "date": "2026-12-21" })),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::BAD_REQUEST,
            "can't move past the following Monday"
        );
        let (status, todo) = post(
            &state,
            &sean,
            &format!("/api/todos/{id}/move"),
            Some(json!({ "date": "2026-12-16" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(todo["due_date"], "2026-12-16");
        assert_eq!(todo["occurrence_date"], "2026-12-17");
        assert_eq!(todo["list"], "today");

        // Done on Wednesday: Thursday doesn't come back.
        let (_, todo) = post(&state, &sean, &format!("/api/todos/{id}/complete"), None).await;
        assert_eq!(todo["due_date"], "2026-12-21");

        // Unchecking puts it back on its scheduled Thursday.
        let (_, todo) = uncheck(&state, &sean, id).await;
        assert_eq!(todo["due_date"], "2026-12-17");
        assert_eq!(todo["occurrence_date"], "2026-12-17");
    }

    #[tokio::test]
    async fn a_finished_series_stays_done() {
        let (state, sean, _) = setup().await;
        let todo = create(
            &state,
            &sean,
            json!({ "title": "Last", "due_date": "2026-12-14",
            "repeat": { "unit": "week", "every": 1, "weekdays": ["mon"], "until": "2026-12-14" } }),
        )
        .await;
        let (_, todo) = post(
            &state,
            &sean,
            &format!("/api/todos/{}/complete", todo["id"]),
            None,
        )
        .await;
        assert_eq!(todo["done"], true);
        assert_eq!(todo["due_date"], "2026-12-14");
        let (_, lists) = get(&state, "/api/todos").await;
        assert!(titles(&lists["today"]).is_empty());
    }

    #[tokio::test]
    async fn editing_keeps_or_restarts_the_schedule() {
        let (mut state, sean, _) = setup().await;
        let todo = create(&state, &sean, laundry()).await;
        let id = &todo["id"];
        post(&state, &sean, &format!("/api/todos/{id}/complete"), None).await;
        on_day!(state, 16);
        post(
            &state,
            &sean,
            &format!("/api/todos/{id}/move"),
            Some(json!({ "date": "2026-12-16" })),
        )
        .await;

        // Same rule and due date: the moved occurrence survives a rename.
        let mut edit = laundry();
        edit["title"] = json!("Laundry (towels)");
        edit["due_date"] = json!("2026-12-16");
        edit["points"] = json!(8);
        let (status, todo) = call(
            &state,
            Method::PUT,
            &format!("/api/todos/{id}"),
            Some(&sean),
            Some(edit.clone()),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{todo}");
        assert_eq!(todo["title"], "Laundry (towels)");
        assert_eq!(todo["points"], 8);
        assert_eq!(todo["due_date"], "2026-12-16");
        assert_eq!(todo["occurrence_date"], "2026-12-17");

        // A new rule restarts from the due date: Fridays from Wednesday the 16th.
        edit["repeat"]["weekdays"] = json!(["fri"]);
        let (_, todo) = call(
            &state,
            Method::PUT,
            &format!("/api/todos/{id}"),
            Some(&sean),
            Some(edit.clone()),
        )
        .await;
        assert_eq!(todo["due_date"], "2026-12-18");
        assert_eq!(todo["occurrence_date"], "2026-12-18");

        // Turning the repeat off leaves a one-off on the given date.
        edit["repeat"] = Value::Null;
        let (_, todo) = call(
            &state,
            Method::PUT,
            &format!("/api/todos/{id}"),
            Some(&sean),
            Some(edit),
        )
        .await;
        assert_eq!(todo["repeat"], Value::Null);
        assert_eq!(todo["occurrence_date"], Value::Null);
        assert_eq!(todo["due_date"], "2026-12-16");
        assert_eq!(todo["done"], false);

        // Points already earned keep their original value.
        assert_eq!(balances(&state).await, (DEFAULT_POINTS, 0));
    }

    #[tokio::test]
    async fn deleting_hides_the_todo_but_keeps_the_points() {
        let (state, sean, _) = setup().await;
        let todo = create(&state, &sean, json!({ "title": "Gone" })).await;
        let id = &todo["id"];
        post(&state, &sean, &format!("/api/todos/{id}/complete"), None).await;

        let (status, _) = call(
            &state,
            Method::DELETE,
            &format!("/api/todos/{id}"),
            Some(&sean),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = call(
            &state,
            Method::DELETE,
            &format!("/api/todos/{id}"),
            Some(&sean),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, _) = uncheck(&state, &sean, id).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let (_, lists) = get(&state, "/api/todos").await;
        assert!(lists["done"].as_array().unwrap().is_empty());
        assert_eq!(balances(&state).await, (DEFAULT_POINTS, 0));
    }

    #[tokio::test]
    async fn two_phones_completing_at_once_award_points_once() {
        let (state, sean, partner) = setup().await;
        let todo = create(&state, &sean, json!({ "title": "Race" })).await;
        let uri = format!("/api/todos/{}/complete", todo["id"]);
        let (a, b) = tokio::join!(
            post(&state, &sean, &uri, None),
            post(&state, &partner, &uri, None)
        );
        let mut statuses = [a.0, b.0];
        statuses.sort();
        assert_eq!(statuses, [StatusCode::OK, StatusCode::CONFLICT]);
        let (s, p) = balances(&state).await;
        assert_eq!(s + p, DEFAULT_POINTS);
    }
}
