-- Every point change, plus or minus. A balance is SUM(delta) for a user and is
-- never stored. A completion writes one row per person who earns points, with
-- ref_id = completions.id; unchecking writes the matching negative rows with
-- the same reason and ref_id. Redemptions (milestone 1.5) point at their voucher.
CREATE TABLE point_ledger (
    id         INTEGER PRIMARY KEY,
    user_id    INTEGER NOT NULL REFERENCES users (id),
    delta      INTEGER NOT NULL CHECK (delta <> 0),
    reason     TEXT    NOT NULL CHECK (reason IN ('completion', 'redemption', 'adjustment')),
    -- The row this change came from. Not a foreign key, because the table it
    -- points at depends on the reason. Adjustments may have none.
    ref_id     INTEGER CHECK (ref_id IS NOT NULL OR reason = 'adjustment'),
    created_at TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

-- Balances and the day/week leaderboard.
CREATE INDEX point_ledger_by_user ON point_ledger (user_id, created_at);
-- Finding the rows to cancel when a completion is unchecked.
CREATE INDEX point_ledger_by_ref ON point_ledger (reason, ref_id);
