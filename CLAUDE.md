# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

A smart mirror dashboard. A Raspberry Pi 5 (4 GB) runs one Rust server that serves one React web app to two kinds of client: the mirror (Chromium kiosk on a portrait 32" monitor, at `/mirror`) and two phones (phone browser, at `/`). The phones add and complete todos, earn and spend points, and switch the mirror's page live. Everything runs on home Wi-Fi, with no cloud service.

Source-of-truth docs. Read the relevant one before starting work:

- [docs/PLAN.md](docs/PLAN.md): the full plan. It covers the design, feature list by phase, data model, API, sync model, tech-stack reasoning, and open questions.
- [docs/Smart Mirror Phases.md](docs/Smart%20Mirror%20Phases.md): the working tracker. It shows the **current milestone**, each milestone's task list and "Done when" criteria, and the decisions log. Tick tasks and update the status table as work completes, and add new decisions to the log. (PLAN.md links to it as `PHASES.md`. That link is stale.)
- [docs/DashboardUI.png](docs/DashboardUI.png): the chosen mirror design (Home page, Week ahead panel) at 2160 × 3840. Match it when you build mirror UI.
- [docs/design/transitions.md](docs/design/transitions.md): the chosen page transition (Ebb and rise), with timings, easings and build rules. Follow it when the mirror changes pages (milestone 1.8).

## Current state

- Milestone **1.7 Personal pages** is under way: the Sean and Partner pages became a Calendar page (`frontend/src/mirror/CalendarPanel.tsx` at `/mirror/calendar`, month grid, `?show=<user id>|shared` filter) and a Todos and rewards page (`frontend/src/mirror/TodosPanel.tsx` at `/mirror/todos`: To do split into Today and the next two weeks, Done below it, each in two columns, Rewards in two columns, point balances at the bottom, no weather), which replaced the Todos page's panel. Milestone **1.6 Calendar**: `src/calendar.rs` (parser with repeats expanded, merge, feed fetch behind `CalendarSource`), the 45-minute job in `src/jobs/calendar.rs`, `GET /api/events` (`src/routes/events.rs`), and events in the Halo panel are built; it waits for the real Google calendars' secret links (`CALENDAR_*_ICS` in `backend/.env`). Before that, milestone **1.5 Rewards**: tables (`migrations/0005_rewards.sql`), endpoints in `src/routes/rewards.rs`, and the phone's Rewards tab (`frontend/src/phone/RewardsScreen.tsx`) are built; only a try on a real phone is left. 1.4 Points (the leaderboard was dropped) is built: `GET /api/points` (`src/routes/points.rs`) and the mirror's Todos page (now part of the Todos and rewards page); only a check on the real mirror screen is left. 1.3 Todos is done: tables, PIN login, repeat rules in `src/repeat.rs`, todo endpoints in `src/routes/todos.rs`, and the phone UI in `frontend/src/phone/`. Weeks run Sunday to Saturday. Swagger UI is at `/docs` (Authorize with a token from `POST /api/login`). 0.2 Pi setup is paused until the Pi is out. 0.1 is done except the README stub, which is postponed. 1.1 (server skeleton) and 1.2 (top section) are built and run in dev; only the 1.1 "deploy to the Pi" step is left. The Home page's Halo panel shows todos and calendar events.
- Phone testing: `npm run dev -- --host` in `frontend/` (home Wi-Fi only), then open `http://<PC's LAN IP>:5173/`. The dev PC needs WSL mirrored networking and firewall rules for port 5173; they, and how to remove them, are listed in the Phase 1 notes of the tracker.
- `cheatsheets/` is a standalone Rust learning sandbox (a terminal demo plus `RUST_CHEAT_SHEET.md`), not product code, and the whole folder is gitignored. Its code is heavily commented for teaching, so keep that style there. Run it with `cargo run --manifest-path cheatsheets/Cargo.toml`.
- Dev: copy `backend/.env.example` to `backend/.env` and set `WEATHER_LATITUDE` and `WEATHER_LONGITUDE` (weather stays off without them) and `USER1_PIN`/`USER2_PIN` (users are created on first start only, into an empty table). Run `cargo run` in `backend/` and `npm run dev` in `frontend/`, then open `http://localhost:5173/mirror`. Vite proxies `/api` and `/ws` to `127.0.0.1:8080`. Use the IP and not `localhost`, because Node may resolve `localhost` to IPv6.
- SQL: write queries with sqlx's `query!`/`query_as!` macros, which check them at build time against `DATABASE_URL` (`sqlite:mirror.db` in `.env`). After changing a query or adding a migration, run `sqlx migrate run` and `cargo sqlx prepare -- --all-targets` in `backend/`, and commit `backend/.sqlx/`. Install the CLI with `cargo install sqlx-cli --version '^0.9' --no-default-features --features sqlite,rustls`.
- Backend checks, in `backend/`: `cargo test`, `cargo clippy --all-targets`, `cargo fmt`. Tests call the router in memory against an in-memory SQLite; helpers are in `src/routes/testing.rs`, and tests set `AppState::clock` to fix "today".
- Frontend checks, in `frontend/`: `npm run build` (type-checks too) and `npm run lint`.
- API types: after changing a handler or response type, annotate it with `#[utoipa::path]`, list it in `ApiDoc` in `backend/src/routes/mod.rs`, then run `npm run gen:api` in `frontend/`. That regenerates `src/api/openapi.json` and `src/api/schema.d.ts`; commit both.
- Production-style run: `npm run build` in `frontend/`, then `cargo run` in `backend/`. Axum serves `frontend/dist` (`STATIC_DIR`) at `http://127.0.0.1:8080/mirror`.
- Pi build: `SQLX_OFFLINE=true cross build --release --target aarch64-unknown-linux-gnu` in `backend/` (needs Docker running; `Cross.toml` passes `SQLX_OFFLINE` into the container so the macros use `.sqlx/`). The output is `backend/target/aarch64-unknown-linux-gnu/release/mirror-server`. On the Pi, set `BIND_ADDR=0.0.0.0:8080` so phones can connect.
- There's no CI yet; GitHub Actions comes in milestone 1.9.

## Architecture (planned and decided)

**One Axum binary** serves `/api/*` (REST JSON), `/ws` (WebSocket), `/docs` (Swagger UI), and the built React app (`frontend/dist` via tower-http `ServeDir`) on port 8080. Don't split it into separate services, and don't add a native UI. Both are logged decisions.

**Layout** (from PLAN.md):
- `backend/src/`: `main.rs`, `routes/` (todos, points, rewards, calendar, weather, remote), `db/`, and `jobs/`. Migrations go in `backend/migrations/`.
- `frontend/src/`: `mirror/` (the four mirror pages), `phone/` (lists, forms, remote), `api/` (generated types and TanStack Query hooks), and `shared/` (clock, weather, todo components).

**Backend stack:** Axum, Tokio, sqlx + SQLite (`sqlx migrate`, compile-time checked SQL), serde, utoipa + utoipa-swagger-ui, dotenvy, tracing, reqwest, icalendar, chrono. Shared resources such as the DB pool live in `AppState`. One `AppError` enum implements `IntoResponse` and turns errors into JSON. Background refresh loops use `tokio::spawn` + `tokio::time::interval`: weather every 35 min (Open-Meteo, untested) and the calendar every 45 min, both cached server-side. Tests call the router in memory with `tower::ServiceExt::oneshot`.

**Frontend stack:** Vite + React + TypeScript, React Router, TanStack Query, CSS Modules + CSS variables. TS API types are **generated** from utoipa's OpenAPI with openapi-typescript. Don't hand-write them.

**Points, rewards, and the ledger.** This invariant spans several modules:
- A balance is never stored. It is `SUM(delta)` over `point_ledger`, and every change is a row with a `reason` (completion, redemption, or adjustment) and a `ref_id`.
- Completing a todo writes the `completions` row and the ledger row **in one transaction**. Unchecking adds a negative ledger row instead of deleting anything.
- Whoever completes a todo gets the points, even if it was assigned to the other person.
- Redeeming a reward checks the balance, writes a negative ledger row, and creates a `redemptions` voucher. `used_at` is set later when the voucher is used.
- Points never expire or reset. There's no leaderboard for now (dropped Dec 12, 2026).
- Tables: `users`, `todos` (with `assignee_id`, where null means shared), `completions`, `point_ledger`, `rewards`, `redemptions`. Columns are listed in PLAN.md.

**Auth:** the phone picks a user and enters a 4-digit PIN. `POST /api/login` returns a random token, which the phone stores and sends as `Authorization: Bearer`. A custom extractor gives each handler the current user. This auth only prevents mix-ups between the two users on the home LAN. It is not a defense against attackers, so treat any exposure beyond the LAN (Tailscale in phase 2) as a separate security change.

**Live sync:** after each write, the server sends a data-free event (`todos_changed`, `points_changed`, `rewards_changed`, `remote`) over a Tokio broadcast channel to every `/ws` client. Clients invalidate the matching TanStack Query cache and refetch, so REST stays the only source of truth. Clients reconnect and refetch everything after a drop. The mirror's state (page, paused or rotating, screen power) is held in server memory and changed with `POST /api/remote` (`goto`, `next`, `pause`, `resume`).

**Calendar:** Google Calendar, behind a `CalendarSource` trait. The server reads three calendars (Sean, Partner, Shared) through their secret iCal links, which live in `backend/.env` and must stay out of git and logs. The calendar an event comes from decides whose it is. TimeTree is dropped (Dec 13, 2026).

**Mirror design:** a pure black background. Laid out on a 1440 × 2560 grid scaled 1.5× to 2160 × 3840. The middle stays empty so the glass shows your reflection.
- The fixed Editorial top has a gold small-caps weekday, a large serif date, the time in italics, a gold rule, current weather, and a 5-day forecast.
- The Halo bottom panel rotates every 10 s through Today, Week ahead, and Coming up, with page dots.
- Fonts are Fraunces (serif) and Inter (all-caps labels), with warm off-white text and gold accent `#e9cba7`. Define them as CSS variables.
- There are four pages (Home, Calendar, Todos and rewards, Todos). Only the bottom panel changes between them, except the Calendar page, which drops the weather and fills the middle with the month. Per-person markers tag events and todos.

**Build and deploy:** development runs in WSL2 on Windows, with the Axum server and Vite dev server side by side (Vite proxies `/api` and `/ws`). Pi builds are cross-compiled with `cross` for `aarch64-unknown-linux-gnu`, then the binary and `frontend/dist` are copied over. A systemd service runs the server, and the kiosk opens `http://localhost:8080/mirror`. RAM is the main constraint on the 4 GB Pi, so justify any new dependency or background process against it.

**Unsettled:** PLAN.md lists open questions (point splitting, reward permissions, point resets, event-to-person mapping, and others) and placeholder values (such as the rotation interval; todos default to 20 points). Ask instead of guessing when a task depends on one of them.

## Repository rules

1. **Check what exists and keep the end goal in view.** Before writing or changing code, search the repository for existing implementations and check how callers use them. Reuse or extend suitable code. Keep the current phase's deliverable in scope, and make sure the change supports the intended feature or product outcome.
2. **Make the smallest production-ready change.** Use a simple folder structure with clear module responsibilities. Keep related code together, use meaningful names and straightforward control flow, and add layers or dependencies only when they solve a concrete need. Verify that the changed behavior works through the normal entry point.
3. **Review every code change for security.** Review new and modified code before handing it off. Check the risks relevant to the change, including input validation, access control, secrets, sensitive data, and new dependencies. Fix issues the change introduces and flag any unresolved risks.

When using an agentic workflow, pass these rules to every agent before it starts, and review the combined changes against them.
