# Smart Mirror Dashboard: Plan and MVP

Dec 7, 2026 · Sean

## Summary

The MVP is a single Rust server on the Pi 5 that serves one web app to two screens: the mirror (Chromium in kiosk mode) and your phones. It shows four pages (Home, Calendar, Todos and rewards, Todos), stores todos, points and rewards in SQLite, and lets either phone add or complete todos and switch the mirror's page live.

Key decisions in this plan:

- **One backend, not two.** Todos, points and the dashboard live in one Rust service. It is small enough that a separate API adds work with no benefit on a Pi.
- **Web UI, not native.** A browser costs about 300 to 500 MB of RAM, but it lets the phone and the mirror share one UI. Rust keeps the backend at roughly 10 to 30 MB.
- **Calendar in Google Calendar, read as ICS.** The household calendar moves from TimeTree to Google Calendar. The server reads three calendars (Sean, Partner, Shared) through their secret iCal links, and the calendar an event is on says whose it is.
- **The LLM waits.** On 4 GB only a 1B-class model fits next to the browser, and it is slow. Plan it for phase 3 with a small model or a cloud fallback.

## Design basis

The layout follows the **Editorial top, Halo bottom** design from the [Smart Mirror Designs](https://claude.ai/artifact/WTcmMEquvaidgeW8ZGpU31#artboard-Editorial-Halo-32) canvas, which Sean picked as the final design.

What carries over from it:

- **Screen:** vertical 32" monitor at 2160 × 3840 (4K), laid out on a 1440 × 2560 grid scaled 1.5×. Pure black background so the glass stays reflective; the middle stays empty for your reflection.
- **Top (Editorial):** centered weekday in small gold caps, a large serif date, the time in italics, a short gold rule, current weather in one line, and a 5-day forecast strip.
- **Bottom (Halo):** a panel that rotates every 10 seconds through Today (schedule and to do side by side), Week ahead (7-day strip plus what's due), and Coming up (shared events later this month, due this week, and done today or early). Dots let you jump between them.
- **Look:** Fraunces serif for dates and text, Inter for small all-caps labels, warm off-white text, gold accent (#e9cba7).

For two people, events and todos get a per-person marker: one for Sean, one for the partner, both for shared items. The four pages below keep the Editorial top fixed and change only the bottom panel, so the mirror feels like one screen that changes focus.

## Feature list

Every feature from Sean's notes, grouped by area, with the phase it lands in.

| Area | Feature | Phase |
| --- | --- | --- |
| Display | Four pages: Home, Calendar, Todos and rewards, Todos | MVP |
| Display | Auto-rotate between pages on a timer, with a pause | MVP |
| Display | Clock, date and weather with 5-day forecast | MVP |
| Display | Screen sleep at night or when nobody is around | Phase 2 |
| Calendar | Read the Sean, Partner and Shared Google calendars and tag events by person | MVP (ICS feed) |
| Todos | Create a todo with title, owner (Sean, partner or shared), due date and points | MVP |
| Todos | Daily, weekly and upcoming views | MVP |
| Todos | Complete a todo: record who did it and when, and award the points | MVP |
| Todos | Repeating todos (every day, twice a week, every other Saturday) | MVP |
| Points | Running balance per person, from a ledger of every change | MVP |
| Points | Leaderboard for today and this week | Dropped for now (Dec 12, 2026); balances only |
| Rewards | Create rewards with a point cost, such as "1 free Canes run" for 1,000 points | MVP |
| Rewards | Redeem a reward, deduct the points, and mark it used later | MVP |
| Rewards | Streaks, badges and weekly winner | Phase 3 |
| Phone | View the dashboard and manage todos from a phone browser | MVP |
| Phone | Remote: switch the mirror's page, pause rotation, turn the screen off | MVP (page switch), Phase 2 (screen power) |
| Phone | Install to home screen like an app (PWA) | Phase 2 |
| Voice | Add todos and ask questions by voice | Phase 3 |
| Voice | Local LLM to understand commands | Phase 3 |

## The four pages

All four pages keep the Editorial top (date, time, weather, forecast). Only the bottom panel changes.

| Page | Bottom panel shows | Notes |
| --- | --- | --- |
| 1. Home | Both people's schedule and todos for today, then week ahead and coming up | The default page, matching the design as drawn. |
| 2. Calendar | This month as a grid filling the middle, today highlighted; the clock stays, the weather goes | All calendars by default; can show just Sean's, Partner's or the Shared calendar. Replaces the Sean page (Dec 14, 2026). At `/mirror/calendar`. |
| 3. Todos and rewards | Fills the middle below the clock (the weather goes): To do, in two parts: Today (due today or overdue) and the next two weeks, each todo with its points; then Done below it (this week, with who did it), each in two columns; then Rewards, one heading over two columns, cheapest first, each with its cost and a dot for whoever has enough points; then each person's point balance along the bottom | Replaces the Partner page (Dec 14, 2026). At `/mirror/todos`, where it replaced the Todos page's panel. |
| 4. Todos | Open todos for today and this week, todos completed today and this week with who did them, and each person's point balance | Page 3 now shows all of this; whether a fourth page stays is open. |

The bottom panel rotates every 10 seconds within a page, and the mirror moves to the next page every few cycles (interval adjustable). A phone can jump to a page and hold it there until released.

## Todos, points and rewards

Points are never stored as a single number that gets edited. Every change is a row in a points ledger, and a person's balance is the sum of their rows. That makes every point traceable, and undoing a completion is just one more row.

### Rules

1. Anyone can create a todo from a phone, set its points (default 20, allowed 1 to 1,000), and assign it to Sean, the partner, or both. A due date is optional.
2. Anyone can edit or delete any todo. Deleting hides the todo (`deleted_at`) instead of removing the row, so points already earned keep their history.
3. Whoever marks it done gets the points, even if it was assigned to the other person. The todo records who completed it and the date.
4. If you did it together, the completer can tag the other person ("with"), and the points are split evenly. The completer gets the odd point: 5 points become 3 for the completer and 2 for the other person, so the total always equals the todo's value.
5. Anyone can uncheck a completed todo. Unchecking marks the completion undone (`undone_at`) and adds negative ledger rows that cancel each original row, so the points come back off. Nothing is deleted.
6. A todo has at most one active (not undone) completion per due date. A unique index enforces this, so a double tap or both phones at once can't award points twice.

### Repeating todos

A todo can repeat on a fixed calendar, for example "wash dishes" every day, or "laundry" twice a week on Monday and Thursday. Every occurrence is worth the todo's points.

- **The rule:** every N days, or every N weeks on chosen weekdays, with an optional end date. Daily is every 1 day; twice a week is every 1 week on Mon and Thu; every other Saturday is every 2 weeks on Sat. The start date anchors which weeks count.
- **due_date is the next occurrence.** `occurrence_date` holds which scheduled date that is; the two match unless the occurrence was moved. Completing records the occurrence it covered (`for_date`), then moves both to the first scheduled date after today, the occurrence date and the due date. Done early on Wednesday for Thursday, laundry moves to Monday; done late on Tuesday for Monday, it moves to Thursday.
- **Missed occurrences don't pile up.** A missed repeat stays as one overdue item in Today until someone does it or skips it; it never becomes several items or extra points.
- **Unchecking** undoes the latest completion and moves due_date back to its `for_date`.
- **Skip** moves due_date to the next occurrence with no points and no completion, for "no laundry this Thursday".
- **Move** shifts the next occurrence to another day, for "laundry on Wednesday this week instead of Thursday". Only due_date changes, so after it's done the schedule carries on from Thursday as normal and Thursday doesn't come back. Only the next occurrence can be moved; moving one further ahead would need an exceptions table, which can come later if it's missed. Unchecking a moved occurrence puts it back on its scheduled date.
- **Stop** the series by setting an end date, turning repeat off, or deleting the todo. Points already earned stay.
- **Week ahead** and **Coming up** work out future occurrences from the rule, so a repeating todo shows on each day it's due.
7. Either person can create a reward with a cost, such as "1 free Canes run" for 1,000 points, and either can redeem it, as often as their points allow. A reward is turned off rather than deleted.
8. Redeeming a reward checks the balance, adds a negative ledger row, and creates a voucher marked unused. Tapping "Use it" later marks the voucher used; either person can. An unused voucher can be undone, which adds a matching positive ledger row.

### Lists: Today, Week and Upcoming

The lists come from the due date, so a todo moves between them on its own as days pass. "Today" uses the server's local date, so the Pi's time zone must be set correctly.

- **Today:** due today or overdue.
- **Week:** due after today and by Saturday. Weeks run Sunday to Saturday, so on Saturday this list is empty.
- **Upcoming:** due later, or no due date.
- Completed todos leave the open lists. The Todos page shows them as completed today and this week (since Sunday).

### Data model (SQLite)

| Table | Key columns | Purpose |
| --- | --- | --- |
| users | id, name, color, pin | Sean and the partner. A 4-digit PIN identifies who is using the phone. Seeded on first start from `.env` (names and PINs), so PINs never go in git. The partner starts as the placeholder "Partner". |
| sessions | token, user_id, created_at | Login tokens, so phones stay logged in across server restarts. |
| todos | id, title (1 to 200 chars), notes, assignee_id (null = shared), points (1 to 1,000, default 20), due_date (optional, `YYYY-MM-DD`; for a repeat, the day the next occurrence shows), occurrence_date (repeats only: the scheduled date of that occurrence; differs from due_date only when moved), repeat_unit (null = one-off, `day` or `week`), repeat_every (N, 1 or more), repeat_weekdays (bitmask Mon to Sun, for `week`), repeat_start, repeat_until (optional), created_by, created_at, deleted_at | What needs doing. There is no stored scope: the lists come from due_date. A repeating todo must have a due date. |
| completions | id, todo_id, for_date (the due date it covered, or the completion date if none), completed_by, with_id (optional, never the same as completed_by), completed_at, undone_at, undone_by | Who finished it, with whom, and when. A unique index on (todo_id, for_date) where undone_at is null stops double completions. |
| point_ledger | id, user_id, delta, reason (completion, redemption, adjustment), ref_id, created_at | Every point change, plus or minus. Balance = SUM(delta). A completion writes one row per person who earns points, with ref_id = completion id. Unchecking writes the matching negative rows with the same reason and ref_id, so each completion sums to zero once undone. |
| rewards | id, title, cost, created_by, active | The reward catalog. |
| redemptions | id, reward_id, user_id, cost_at_redeem, redeemed_at, used_at | Vouchers. used_at stays empty until the reward is used. |

Points never expire or reset: a balance builds up forever. A leaderboard (a query over point_ledger for a day or week) was dropped for now.

## Phone viewing and control

Phones connect to the same Axum server the mirror uses, over your home Wi-Fi, in the phone's browser. There is no app store app and no cloud service: the Pi is the server, the mirror is one client, and each phone is another client.

### 1. Finding the Pi

- Give the Pi a fixed address with a DHCP reservation in your router, for example `192.168.1.50`. This works on every phone.
- Raspberry Pi OS also announces itself as `mirror.local` (mDNS). iPhones resolve that name reliably; some Android phones do not, so the fixed IP is the fallback.
- Each of you opens `http://mirror.local:8080` once and uses "Add to Home Screen", so it opens like an app.

### 2. Who is using the phone

- The first time, the phone app asks "Who are you?" (Sean or the partner) and a 4-digit PIN.
- The server checks the PIN and returns a long random token. The phone keeps it in local storage and sends it with every request as an `Authorization: Bearer` header.
- In Axum, a custom extractor (the `Depends()` equivalent) reads that header and gives each handler the current user, so a completion credits the right person.
- This stops mix-ups between the two of you, not attackers. It is fine on a home network.

### 3. Reading and changing data (REST)

The phone uses normal JSON requests, like a FastAPI client:

| Action on the phone | Request |
| --- | --- |
| Load the Today, Week, Upcoming and done lists | `GET /api/todos` |
| Add a todo | `POST /api/todos` |
| Check a todo off | `POST /api/todos/{id}/complete` |
| Uncheck it | `DELETE /api/todos/{id}/complete` |
| See balances | `GET /api/points` |
| Redeem a reward | `POST /api/rewards/{id}/redeem` |
| Use a voucher | `POST /api/redemptions/{id}/use` |

Completing a todo writes the completion row and the points ledger row in one database transaction, so points can never get out of step with completions.

### 4. Keeping every screen in sync (WebSocket)

- The mirror and each phone open one WebSocket to `/ws` when they load, and keep it open.
- After any change, the server sends a small event on a Tokio broadcast channel to every connected screen, such as `{"type":"todos_changed"}` or `{"type":"points_changed"}`.
- Each screen's TanStack Query cache marks that data stale and refetches it. The event carries no data itself, so the REST API stays the only source of truth.
- If the connection drops (Wi-Fi blip, phone asleep), the client reconnects and refetches everything.

Example: Sean checks off "Take out trash" on the phone → `POST /api/todos/12/complete` → the server saves the completion and +20 points → it broadcasts `todos_changed` and `points_changed` → the mirror refetches and the todo disappears, all in under a second.

### 5. Controlling the mirror (remote)

- The server keeps the mirror's state in memory: current page, paused or rotating, and screen on or off.
- The phone's Remote tab shows that state and sends commands: `POST /api/remote` with a body like `{"action":"goto","page":"partner"}`, `{"action":"next"}`, `{"action":"pause"}` or `{"action":"resume"}`.
- The server updates the state and broadcasts `{"type":"remote",...}`. The mirror's React app listens for it and changes page; the other phone's Remote tab updates too.
- Screen on and off (phase 2): the server runs the display command on the Pi itself, likely `wlr-randr` to switch the HDMI output on the default Wayland desktop. This is a guess until tested on your Pi.

### 6. Away from home and installing as an app (phase 2)

- **Tailscale** puts both phones and the Pi on a private network that works anywhere, with no router ports opened.
- **HTTPS:** a full installable app (PWA, with offline support) needs HTTPS, which plain `http://` on your Wi-Fi does not give. Tailscale can issue a real HTTPS certificate for the Pi, which solves both problems at once. Until then, "Add to Home Screen" still works as a shortcut.

## Calendar

The calendar lives in Google Calendar; existing TimeTree events are moved over once, by hand. TimeTree is out of the plan: it has no official API, and every workaround relies on reverse-engineered endpoints that can break without notice. Google also has an official API, which a phase 3 assistant could use to add events.

- **Three calendars, two Google accounts.** Sean's and Partner's own calendars, shared with each other, plus a Shared (household) calendar that lives in one account and is shared with the other.
- **Event to person:** the calendar an event is on decides whose it is: Sean, Partner or Shared. No title tags.
- **How the mirror reads them:** each calendar's "Secret address in iCal format" goes in `backend/.env`, labeled with its person. A background job fetches and parses them every 15 to 30 minutes, with no OAuth or Google API. The secret links are passwords: keep them out of git and logs, and reset one in Google Calendar's settings if it leaks.
- **Duplicates:** an event one person invites the other to shows up on both personal calendars. Joint plans go on Shared; the server can also merge events with the same UID and tag them Shared.
- **Privacy:** everything on a personal calendar can show on the mirror. Check during 1.6 whether events marked Private in Google still show their details in the secret iCal feed.
- **Swappable source:** reading sits behind a `CalendarSource` trait, so the ICS reader can later be swapped for the Google Calendar API if the assistant needs to write events.

## Local LLM on 4 GB

A local LLM is possible on the 4 GB Pi 5, but only a 1B-class model, and it competes with the browser for memory. A benchmark of Gemma 3 on a Pi 5 measured the 1B model at about 1 GB of RAM and 18 to 22 tokens per second, and the 4B model at under 3 GB and 8 to 11 tokens per second ([source](https://dev.to/kunal_d6a8fea2309e1571ee7/gemma-3-on-a-raspberry-pi-5-i-benchmarked-googles-open-model-on-a-80-computer-2026-3c0e)). Those numbers are from the 8 GB board; the same author says 4 GB runs the 1B model but swaps with anything larger.

Rough memory budget on the 4 GB board (estimates):

| Part | RAM |
| --- | --- |
| Raspberry Pi OS Lite and services | about 300 MB |
| Chromium kiosk showing the dashboard | 300 to 500 MB |
| Rust server and SQLite | 10 to 30 MB |
| 1B model, 4-bit (llama.cpp) | about 1 GB |
| Speech-to-text (Whisper tiny or base) and text-to-speech (Piper) | 200 to 400 MB |
| Left over | about 1.5 GB |

What this means for the plan:

- **Keep the LLM's job narrow.** Turn "add take out trash for 20 points to Sean" into a structured command. A 1B model handles that well with a fixed list of allowed commands; it is weak at open questions.
- **Try simple matching first.** Many commands ("next page", "what's on today") need no LLM at all, just speech-to-text and keyword rules.
- **Have a fallback.** For open questions, an optional cloud API call is far faster and smarter. A future 8 GB or 16 GB Pi, or an AI HAT, would also lift the limit.
- **Run it as a separate process** (llama.cpp server) that the Rust server calls, so it can be turned off without touching the dashboard.

## Tech stack

The stack is a Rust backend built with **Axum**, the closest thing Rust has to FastAPI, plus a **React + TypeScript** frontend built with Vite. Axum serves the API, the WebSocket, and the built React files from one small binary on the Pi. The mirror opens `/mirror` in Chromium kiosk mode and phones open `/`.

### Why this stack

- **Rust + Axum for the backend.** The server runs 24/7 next to a browser and, later, an LLM, so every MB counts. An Axum server with SQLite idles at roughly 10 to 30 MB, versus roughly 60 to 100 MB for FastAPI under Uvicorn (both estimates). It ships as one binary with no Python environment to maintain on the Pi.
- **Honest tradeoff.** FastAPI would also fit in 4 GB, and you would ship faster with it. Rust is the pick because Sean wants Rust experience for future job opportunities, and this project is a real, end-to-end Rust service to show for it. The smaller footprint and crash resistance are a bonus. Expect the first few weeks to be slower while ownership and the compiler's errors click.
- **React + TypeScript for the frontend.** You already know the model, it runs fine in Chromium on a Pi 5 as a production build, and one codebase serves both the mirror and the phones.
- **SQLite for data.** One file, no database server using RAM, easy to back up by copying the file.

### Backend: FastAPI concepts in Axum

Each row maps something you know from FastAPI to the Rust crate (library) that does the same job.

| FastAPI concept | Rust equivalent | Notes |
| --- | --- | --- |
| `FastAPI()`, `APIRouter` | `axum::Router` | Routers nest like `include_router` |
| `@app.get("/todos")` | `.route("/todos", get(list_todos))` | Handlers are plain async functions |
| Path, Query, Body params | `Path<T>`, `Query<T>`, `Json<T>` extractors | Declared as function arguments, like FastAPI |
| Pydantic models | Structs with `#[derive(Serialize, Deserialize)]` (serde) | Add the `validator` crate for field rules |
| `Depends()` | `State<AppState>` and custom extractors | The DB pool lives in state; a custom extractor reads the user's PIN header |
| Uvicorn | Tokio runtime + `axum::serve` | Built in, no separate server |
| Auto `/docs` (Swagger) | utoipa + utoipa-swagger-ui | Opt-in: you annotate handlers, it generates OpenAPI |
| SQLAlchemy, Alembic | sqlx + `sqlx migrate` | You write SQL; sqlx checks it against the schema at compile time |
| `HTTPException` | An `AppError` enum that implements `IntoResponse` | One place to turn errors into JSON responses |
| BackgroundTasks, APScheduler | `tokio::spawn` + `tokio::time::interval` | Weather and calendar refresh loops |
| WebSocket routes | Axum's `ws` feature | Live updates and phone remote |
| Static files | tower-http `ServeDir` | Serves the React build |
| pydantic-settings, `.env` | dotenvy | Location, calendar URL, API keys |
| pytest + TestClient | `cargo test` + `tower::ServiceExt::oneshot` | Calls the router in memory, no network |

Other crates: reqwest (HTTP client for weather and calendar), icalendar (ICS parsing), chrono (dates), tracing (logging). Axum is at 0.8.9 and utoipa at 5.5 today ([axum](https://docs.rs/crate/axum/latest), [utoipa](https://docs.rs/crate/utoipa/latest)).

### Frontend

| Job | Pick | Why |
| --- | --- | --- |
| Build tool | Vite + React + TypeScript | Fast dev server; outputs static files for Axum to serve |
| Routing | React Router | `/mirror/*` for the four mirror pages, `/` for the phone app |
| Server data | TanStack Query | Caching and refetching; a WebSocket message tells it which data to refresh |
| API types | openapi-typescript, generated from utoipa's OpenAPI | Rust structs and TS types stay in sync, like FastAPI + a generated client |
| Styling | CSS Modules + CSS variables | Precise control to match the Editorial and Halo design; colors and fonts as variables |
| Installable phone app | vite-plugin-pwa | Phase 2 |

### Project layout

One repository with two folders:

- `backend/`: the Rust crate. `src/main.rs`, `src/routes/` (todos, points, rewards, calendar, weather, remote), `src/db/`, `src/jobs/`, `migrations/`.
- `frontend/`: the Vite app. `src/mirror/` (the four pages), `src/phone/` (lists, forms, remote), `src/api/` (generated types and query hooks), `src/shared/` (clock, weather, todo components).

### Building and running

- **Day to day:** run the Axum server and the Vite dev server on your Windows PC (inside WSL2); Vite forwards `/api` and `/ws` to Axum.
- **For the Pi:** compiling Rust on a 4 GB Pi takes many minutes, so build on your PC for the Pi's chip (`aarch64-unknown-linux-gnu`) with `cross`. Copy the binary and the `frontend/dist` folder over.
- **On the Pi:** a systemd service starts the server on boot, and the kiosk opens Chromium at `http://localhost:8080/mirror`.

### Learning Rust for this project

1. Read chapters 1 to 10 of The Rust Programming Language (the official free book). Ownership, structs, enums, `Result` and traits are what Axum uses most.
2. Work through the official Axum examples for JSON routes, state and WebSockets.
3. First milestone: `GET /api/health` and `GET`/`POST /api/todos` against SQLite, called from a bare React page on your phone.

A native Rust UI (Slint, egui) is no longer planned: React covers both screens, and the mirror page can still be rewritten natively later if the LLM needs the browser's RAM.

## MVP scope and roadmap

The MVP is done when both of you use the mirror and your phones for todos and points for a full week without touching a laptop.

### MVP build steps

In order (task lists live in [PHASES.md](PHASES.md)):

1. Dev setup and Pi setup: WSL2 on the Windows PC, monorepo, Pi OS, Chromium kiosk
2. Server skeleton: Axum, SQLite, serves the React build to the mirror and a phone
3. Top section: date, time, weather and 5-day forecast
4. Todos: planning, database and phone UI
5. Points ledger, balances and the Todos page
6. Rewards: create, redeem, mark used
7. Calendar: read the three Google calendars through their secret iCal links, behind a swappable calendar source
8. Sean and Partner pages
9. Live updates and phone remote
10. Polish: backups, auto-restart, CI

### Later phases

| Phase | Adds |
| --- | --- |
| Phase 2 | Screen on/off from the phone and on a schedule, installable phone app (PWA), Tailscale for away-from-home access |
| Phase 3 | Voice: wake word, speech-to-text, local 1B LLM for commands, text-to-speech; streaks, badges, weekly winner |
| Maybe | Motion sensor to wake the screen, 27" or landscape layouts, more household members |

## Open questions and assumptions

### Open questions

- [ ] Is the 32" monitor 4K (2160 × 3840), as the layout assumes?
- [ ] What is your partner's name, and what marker or color should each of you have?
- [x] Would you keep TimeTree with an unofficial workaround, or move the shared calendar to Google or iCloud? **Move to Google Calendar; TimeTree is dropped.**
- [x] How should an event be assigned to a person: separate calendars, or a tag in the title? **Separate calendars: Sean, Partner and Shared.**
- [x] If a shared todo is done by both of you together, do you split the points? **Yes, evenly; the completer gets the odd point.**
- [x] Can anyone create rewards for anyone, or only for themselves? Does a reward need the other person's OK to redeem? **Either person creates rewards for both; no approval needed.**
- [x] Do points ever expire or reset (weekly winner vs lifetime balance)? **No; the balance builds up forever.**
- [x] What should the Todos page show first: today, this week, or both? **Both. Weeks run Sunday to Saturday.**
- [ ] Is the mirror only for home Wi-Fi, or do you want phone access from outside the house?

### Assumptions in this plan

- Page rotation of 20 seconds is a placeholder. (The default todo value is settled at 20 points.)
- Memory figures for Chromium, the OS, and speech tools are estimates, not measured on your Pi.
- Open-Meteo as the weather source and the screen power command are untested guesses.

## Sources

- [Gemma 3 on a Raspberry Pi 5 benchmark](https://dev.to/kunal_d6a8fea2309e1571ee7/gemma-3-on-a-raspberry-pi-5-i-benchmarked-googles-open-model-on-a-80-computer-2026-3c0e)
- [Smart Mirror Designs canvas](https://claude.ai/artifact/WTcmMEquvaidgeW8ZGpU31#artboard-Editorial-Shared)

