-- Todos and their completions. Rules and repeat behaviour: docs/PLAN.md,
-- "Todos, points and rewards". Dates are `YYYY-MM-DD` text in the server's
-- local time zone; timestamps are UTC ISO 8601 text.
CREATE TABLE todos (
    id              INTEGER PRIMARY KEY,
    title           TEXT    NOT NULL CHECK (length(trim(title)) BETWEEN 1 AND 200),
    notes           TEXT    CHECK (notes IS NULL OR length(notes) <= 2000),
    -- NULL means shared: either person can do it.
    assignee_id     INTEGER REFERENCES users (id),
    points          INTEGER NOT NULL DEFAULT 5 CHECK (points BETWEEN 1 AND 1000),
    -- The day it shows. For a repeat, the day the next occurrence shows.
    due_date        TEXT    CHECK (due_date IS NULL OR date(due_date) IS due_date),
    -- Repeats only: the scheduled date of the next occurrence. Differs from
    -- due_date only when that occurrence was moved.
    occurrence_date TEXT    CHECK (occurrence_date IS NULL OR date(occurrence_date) IS occurrence_date),
    -- NULL means a one-off todo.
    repeat_unit     TEXT    CHECK (repeat_unit IN ('day', 'week')),
    repeat_every    INTEGER CHECK (repeat_every >= 1),
    -- Bitmask, Monday = 1, Tuesday = 2, ... Sunday = 64. Weekly repeats only.
    repeat_weekdays INTEGER CHECK (repeat_weekdays BETWEEN 1 AND 127),
    -- Anchors which days (or weeks) count.
    repeat_start    TEXT    CHECK (repeat_start IS NULL OR date(repeat_start) IS repeat_start),
    repeat_until    TEXT    CHECK (repeat_until IS NULL OR date(repeat_until) IS repeat_until),
    created_by      INTEGER NOT NULL REFERENCES users (id),
    created_at      TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    -- Soft delete: the row stays so earned points keep their history.
    deleted_at      TEXT,

    -- Either every repeat column is empty (a one-off), or the rule is complete
    -- and the todo has a due date. Weekdays are set for weekly repeats only.
    CHECK (
        (repeat_unit IS NULL
            AND repeat_every IS NULL AND repeat_weekdays IS NULL
            AND repeat_start IS NULL AND repeat_until IS NULL
            AND occurrence_date IS NULL)
        OR (repeat_unit IS NOT NULL
            AND repeat_every IS NOT NULL AND repeat_start IS NOT NULL
            AND due_date IS NOT NULL AND occurrence_date IS NOT NULL
            AND (repeat_unit = 'week') = (repeat_weekdays IS NOT NULL)
            AND (repeat_until IS NULL OR repeat_until >= repeat_start))
    )
);

CREATE INDEX todos_open_by_due ON todos (due_date) WHERE deleted_at IS NULL;

-- One row per time someone finished a todo (or one occurrence of a repeat).
-- Unchecking sets undone_at instead of deleting, so the history stays.
CREATE TABLE completions (
    id           INTEGER PRIMARY KEY,
    todo_id      INTEGER NOT NULL REFERENCES todos (id),
    -- The occurrence it covered: the due date (for a repeat, the scheduled
    -- occurrence date), or the completion date if the todo had none.
    for_date     TEXT    NOT NULL CHECK (date(for_date) IS for_date),
    completed_by INTEGER NOT NULL REFERENCES users (id),
    -- The other person, when it was done together and the points are split.
    with_id      INTEGER REFERENCES users (id) CHECK (with_id IS NULL OR with_id <> completed_by),
    completed_at TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    undone_at    TEXT,
    undone_by    INTEGER REFERENCES users (id),
    CHECK ((undone_at IS NULL) = (undone_by IS NULL))
);

-- At most one active completion per occurrence, so a double tap or both
-- phones at once can't award points twice.
CREATE UNIQUE INDEX completions_one_active
    ON completions (todo_id, for_date) WHERE undone_at IS NULL;
