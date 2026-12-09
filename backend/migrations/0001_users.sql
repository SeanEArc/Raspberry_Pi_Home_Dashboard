-- Sean and the partner. See the data model in docs/PLAN.md.
-- `pin` is the 4-digit PIN that tells the two phones apart. It only prevents
-- mix-ups on the home LAN and is not a security boundary (see CLAUDE.md, Auth).
CREATE TABLE users (
    id    INTEGER PRIMARY KEY,
    name  TEXT    NOT NULL UNIQUE,
    color TEXT    NOT NULL,
    pin   TEXT    NOT NULL CHECK (length(pin) = 4 AND pin NOT GLOB '*[^0-9]*')
);
