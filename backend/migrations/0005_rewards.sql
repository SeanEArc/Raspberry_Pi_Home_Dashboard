-- Rewards and vouchers. See "Todos, points and rewards" in docs/PLAN.md.
-- Either person creates rewards and either can redeem one, as often as their
-- balance allows. A reward is never deleted: turning it off (active = 0) hides
-- it from redeeming but keeps old vouchers pointing at it.
CREATE TABLE rewards (
    id         INTEGER PRIMARY KEY,
    title      TEXT    NOT NULL CHECK (length(trim(title)) BETWEEN 1 AND 200),
    cost       INTEGER NOT NULL CHECK (cost BETWEEN 1 AND 100000),
    active     INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_by INTEGER NOT NULL REFERENCES users (id),
    created_at TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

-- A voucher. Redeeming writes one negative point_ledger row (reason
-- 'redemption', ref_id = redemptions.id). Undoing an unused voucher marks it
-- undone and writes the matching positive row, so it sums to zero, the same
-- way unchecking a todo works. Either person can use or undo any voucher.
CREATE TABLE redemptions (
    id             INTEGER PRIMARY KEY,
    reward_id      INTEGER NOT NULL REFERENCES rewards (id),
    user_id        INTEGER NOT NULL REFERENCES users (id),
    -- The cost when redeemed; editing the reward later doesn't change it.
    cost_at_redeem INTEGER NOT NULL CHECK (cost_at_redeem >= 1),
    redeemed_at    TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    used_at        TEXT,
    used_by        INTEGER REFERENCES users (id),
    undone_at      TEXT,
    undone_by      INTEGER REFERENCES users (id),
    CHECK ((used_at IS NULL) = (used_by IS NULL)),
    CHECK ((undone_at IS NULL) = (undone_by IS NULL)),
    CHECK (used_at IS NULL OR undone_at IS NULL)
);

CREATE INDEX redemptions_live ON redemptions (redeemed_at) WHERE undone_at IS NULL;
