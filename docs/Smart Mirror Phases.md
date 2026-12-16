# Smart Mirror Phases

A working tracker for building the mirror. Update a milestone's status as you go, tick tasks off, and add notes, ideas and decisions as they come up. The full reasoning lives in [PLAN.md](PLAN.md).

## Status overview

Current focus: **1.6 Calendar** (works with Sean's calendar: timed, all-day, repeating and Private events show, and Week ahead fits; waiting for the Partner and Shared links in `backend/.env`). 1.5 Rewards is built and checked in a browser; it waits for a try on a real phone. 1.4 Points is built; only a look at the Todos page on the real mirror screen is left. The leaderboard was dropped. 1.3 Todos is done and tested on a real phone. 0.2 Pi setup is paused until the Pi is out. 1.1 and 1.2 are built and run in dev; only the 1.1 deploy step waits for the Pi. Change a status as you go; the task lists for each milestone are in the phase sections below.

| # | Milestone | Status | Done when |
| --- | --- | --- | --- |
| 0.1 | Dev setup and repo | In progress | Repo has `backend/` and `frontend/`, both run locally |
| 0.2 | Pi setup | Not started | Pi boots into Chromium kiosk showing a test page |
| 1.1 | Server skeleton | In progress | Axum serves `/api/health` and the React build, on the Pi |
| 1.2 | Top section: date, time and weather | Done | Mirror shows live time, date, weather and forecast |
| 1.3 | Todos: planning, database and UI | Done | You can add, complete and uncheck todos from a phone |
| 1.4 | Points | In progress | Completing a todo adds points; Todos page shows each person's balance |
| 1.5 | Rewards | In progress | Create, redeem and use a reward; points deduct |
| 1.6 | Calendar (Google, read as ICS) | In progress | Today's events show in the schedule, tagged by person |
| 1.7 | Personal pages | In progress | A Calendar page shows the month; a Todos and rewards page (design to come) |
| 1.8 | Live sync and remote | Not started | A phone change shows on the mirror in under a second; phone can switch pages |
| 1.9 | MVP polish and backups | Not started | Nightly backup runs; you both use it for a full week |
| 2 | Phase 2 | Not started | See Phase 2 below |
| 3 | Phase 3 | Not started | See Phase 3 below |

## Phase 0: Setup

Get the tools and hardware ready before writing the mirror itself.

### 0.1 Dev setup and repo

- [x] On the Windows PC: set up WSL2 (Ubuntu) and Docker Desktop with the WSL backend; keep the repo inside WSL
- [x] Create one monorepo with two folders: `backend/` (cargo new) and `frontend/` (Vite React TS)
- [x] Vite dev server forwards `/api` and `/ws` to Axum on your PC
- [x] In WSL, install `cross` and build a hello binary for `aarch64-unknown-linux-gnu`
- [ ] Write a README stub: what the project is and how to run it *(postponed: write it once more pieces exist, such as the real server, the Pi deploy and the env config, so it documents actual commands)*

### 0.2 Pi setup

- [ ] Flash Raspberry Pi OS (64-bit) and enable SSH
- [ ] Give the Pi a fixed IP with a DHCP reservation in the router; set its hostname to `mirror`
- [ ] Rotate the display to portrait on the 32" monitor (2160 × 3840 if it's 4K; drop to 1440 × 2560 if the kiosk feels sluggish)
- [ ] Boot into Chromium kiosk showing a test page
- [ ] Hide the mouse cursor in the kiosk (for example with `unclutter`, or the kiosk's own setting). The mirror page doesn't hide it, so it stays visible during development
- [ ] Copy the hello binary to the Pi and run it as a systemd service

Notes:

-

## Phase 1: MVP

The MVP is done when you both use the mirror and your phones for todos and points for a full week without touching a laptop.

### 1.1 Server skeleton

- [x] Axum app with `AppState`, `tracing` logging, and config from `.env` (dotenvy)
- [x] SQLite with sqlx: connection pool and first migration (`users` table)
- [x] `GET /api/health` returns OK
- [x] Serve the React build with tower-http `ServeDir`; `/mirror` and `/` routes in React Router
- [x] `AppError` type that turns errors into JSON responses
- [ ] Deploy to the Pi and open it in the kiosk *(waits for 0.2 Pi setup)*
- [ ] At deploy, lengthen how often the frontend asks the backend, since the data changes rarely: `refetchInterval` in `frontend/src/api/` (todos, points and rewards every 1 min; events and weather every 5 min). Events and weather can go to 15 to 30 min, since the server only fetches them every 45 and 35 min. Lengthen todos, points and rewards only once 1.8 live sync is in; until then, polling is how the other screen sees a change

### 1.2 Top section: date, time and weather

- [x] Clock and date component (updates every second)
- [x] Background job fetches weather every 15 minutes and caches it
- [x] `GET /api/weather` returns current conditions and a 5-day forecast
- [x] Layout shell: Editorial top (date, time, weather, forecast) and Halo rotating panel at the bottom
- [x] Design tokens as CSS variables (fonts, colors, sizes)

### 1.3 Todos: planning, database and UI

- [x] Plan the todo rules (who can assign, scopes, default points) and sketch the database tables before coding *(rules, lists and tables are in PLAN.md, "Todos, points and rewards")*
- [x] Build the `point_ledger` migration here, not in 1.4: completing a todo must write the ledger rows in the same transaction
- [x] Migrations for `todos` and `completions` (plus `sessions` for login tokens)
- [x] PIN login: `POST /api/login` returns a token; Bearer token extractor gives handlers the current user *(also `GET /api/users` for the picker and `GET /api/me` to check a saved token)*
- [x] Repeating todos: repeat rule on todos, completion advances due_date, skip or move the next occurrence, end date (moved up from Phase 2)
- [x] Endpoints: list, create, update, delete, complete, uncheck, skip, move
- [x] utoipa OpenAPI + Swagger UI at `/docs`; generate TS types with openapi-typescript
- [x] Phone UI: today, this week, upcoming lists; add todo form with points, assignee and repeat; tap to complete, with an optional "did it with" partner *(built in `frontend/src/phone/`; tested on a real phone Dec 12, 2026)*
- [x] Tests for create, complete and uncheck, including split points and repeat advance, skip, move and uncheck

### 1.4 Points

- [x] ~~`point_ledger` migration~~; completion and ledger row written in one transaction *(both built in 1.3)*
- [x] Unchecking writes a negative ledger row *(built in 1.3)*
- [x] `GET /api/points` (balances, no login so the mirror can read them) ~~and `GET /api/leaderboard?range=day|week`~~ *(leaderboard dropped)*
- [x] Weeks run Sunday to Saturday: the phone's This week and Done lists follow it
- [x] Home page shows todos: Today's To do, Week ahead's next 7 days (matching its day strip), and Coming up's due this week and later this month
- [ ] Todos mirror page at `/mirror/todos`: open todos today and this week, done today and this week with who did them, and each person's balance *(built and checked in a browser; tick after a look on the mirror screen)*

### 1.5 Rewards

- [x] `rewards` and `redemptions` migrations
- [x] Create, edit and list rewards (turn one off instead of deleting it); redeem checks the balance and deducts points in one transaction
- [x] Use a voucher; undo an unused one to get the points back
- [x] Phone: Rewards tab with your balance, a Redeem button (asks first), vouchers with Use it and Undo *(built in `frontend/src/phone/`; tick after trying it on a phone)*

### 1.6 Calendar (Google, read as ICS)

- [x] Move existing TimeTree events into Google Calendar (by hand, once)
- [x] Set up the Sean, Partner and Shared calendars, shared with each other; copy each one's secret iCal link into `backend/.env`
- [x] Put the calendar behind one `CalendarSource` trait, so the ICS reader can be swapped for the Google Calendar API later
- [x] Background job fetches and parses the three feeds every 15 to 30 minutes; keeps the last good copy when a fetch fails
- [x] Each event is tagged by the calendar it comes from (Sean, Partner or Shared); the same UID on both personal calendars becomes one Shared event
- [x] Check whether events marked Private in Google show their details in the secret feed *(they do: a Private event's title shows on the mirror, Dec 13, 2026)*
- [x] `GET /api/events?from=&to=` returns events tagged with person
- [x] Events listed in the Today schedule and Week ahead strip, with a marker per person
- [x] Coming up lists events later this month (Shared only)
- [x] Check the mirror with real feeds: a repeating event, an all-day event, a moved and a deleted single occurrence; confirm the server log never shows a link

Notes:

- Links go in `backend/.env` as `CALENDAR_USER1_ICS`, `CALENDAR_USER2_ICS` and `CALENDAR_SHARED_ICS` (see `.env.example`). USER1 is the first user by id, USER2 the second. Restart the server after changing them.
- The server keeps the start of this month's grid (the Sunday on or before the 1st) through about six weeks ahead, refreshed every 45 minutes. `GET /api/events` answers 503 until the first fetch, and the mirror shows that as no events.
- Times are shown in the server's time zone, so the Pi's time zone must be set (as for todos).

### 1.7 Personal pages

- [ ] Calendar page at `/mirror/calendar`: this month as a Sunday-to-Saturday grid filling the middle, today highlighted, the clock kept and the weather dropped; shows all three calendars, or one of them with `?show=<user id>` or `?show=shared` (chips above the grid) *(built; check on the mirror screen)*
- [ ] Todos and rewards page at `/mirror/todos`: To do (Today, then the next two weeks, each todo with its points) and Done below it, each in two columns, Rewards (one heading, two columns, with who can afford each), and point balances at the bottom; the clock stays, the weather goes *(built; check on the mirror screen)*
- [ ] Page rotation on the mirror with a configurable interval

### 1.8 Live sync and remote

- [ ] `/ws` WebSocket with a Tokio broadcast channel
- [ ] Broadcast `todos_changed`, `points_changed`, `rewards_changed` after writes
- [ ] Clients invalidate TanStack Query caches on events and reconnect after drops
- [ ] Mirror state in memory; `POST /api/remote` for goto, next, pause, resume
- [ ] Phone Remote tab showing the current page
- [ ] Animate page switches on the mirror with Ebb and rise (spec: `docs/design/transitions.md`)

### 1.9 MVP polish and backups

- [ ] Nightly SQLite backup (copy the file with a date stamp, keep 14)
- [ ] Server and kiosk restart automatically after a crash or power cut
- [ ] Check RAM use on the Pi and note it here
- [ ] One full week of real use; write down what to change
- [ ] Add rustfmt, clippy, and a GitHub Actions workflow that runs `cargo test`, `cargo clippy` and the web build

Notes:

- **Testing on a phone:** run `npm run dev -- --host` in `frontend/` (only on home Wi-Fi), start the backend, and open `http://<PC's LAN IP>:5173/` on the phone. Vite passes `/api` to the backend, so the backend stays on `127.0.0.1:8080`.
- **Dev PC changes made for phone testing (Dec 12, 2026). Undo them when phone development is done, at the latest once the Pi serves the app.** Run the commands in Windows PowerShell as administrator:
  - Windows firewall rule "Vite dev (5173)", inbound TCP 5173, Private networks only. Remove: `Remove-NetFirewallRule -DisplayName "Vite dev (5173)"`
  - Hyper-V (WSL) firewall rule `ViteDev5173`, inbound TCP 5173, **all networks**. Remove: `Remove-NetFirewallHyperVRule -Name ViteDev5173`. Until then, limit it to home: `Set-NetFirewallHyperVRule -Name ViteDev5173 -Profiles Private`
  - WSL mirrored networking in `%USERPROFILE%\.wslconfig` (`networkingMode=mirrored`). It's harmless to keep. To undo, delete the file and run `wsl --shutdown`. With it on, WSL and Windows share ports
  - Windows service `PEMHTTPD-x64` (Apache from the EDB PostgreSQL installer) stopped and set to Manual. It listened on `0.0.0.0:8080` for the whole network and blocked the backend. Leave it off unless Postgres Enterprise Manager is needed; to restore: `Set-Service PEMHTTPD-x64 -StartupType Automatic; Start-Service PEMHTTPD-x64`
  - The home network profile was switched from Public to Private. That's the right setting at home; keep it

## Phase 2: Calendar, routines and control

- [x] ~~Repeating todos~~ *(moved into 1.3)*
- [ ] Screen on and off from the phone, plus a night schedule *(this is where the electricity savings are: the 32" monitor draws roughly 30 to 50 W, about $40 to $65 a year left on all day, against about $4 for the Pi and well under a cent for the frontend polling)*
- [ ] Tailscale on the Pi and both phones; HTTPS through Tailscale
- [ ] Installable phone app (PWA) with vite-plugin-pwa
- [ ] Settings page: names, colors, rotation interval, default points

Notes:

-

## Phase 3: Voice and game extras

- [ ] Pick a USB microphone and speaker
- [ ] Wake word and speech-to-text (Whisper tiny or base) as a separate process
- [ ] Keyword commands first: "next page", "what's on today"
- [ ] llama.cpp server with a 1B model; turn speech into structured commands from a fixed list
- [ ] Text-to-speech replies (Piper)
- [ ] Measure RAM with everything running; decide if the mirror needs a native UI or a bigger Pi
- [ ] Streaks, badges and a weekly winner

Notes:

-

## Ideas and decisions

### Ideas backlog

- Motion sensor to wake the screen
- Other screen sizes or a landscape layout
- More household members
- Media mode: the phone remote sends a YouTube or web link and the mirror shows it full screen, with a Back to dashboard button

### Decisions log

| Date | Decision | Why |
| --- | --- | --- |
| Dec 7, 2026 | Rust (Axum) backend, React + TypeScript frontend | Rust experience for future jobs; small RAM footprint on the 4 GB Pi |
| Dec 7, 2026 | One server for dashboard, todos and points | Simpler on a Pi; no benefit from a separate API |
| Dec 7, 2026 | Editorial top, Halo bottom design, portrait 32" | Picked from the design canvas |
| Dec 7, 2026 | Calendar through an ICS feed first; TimeTree decided later | TimeTree has no official public API |
| Dec 13, 2026 | The calendar moves from TimeTree to Google Calendar; TimeTree is dropped from the plan. Three calendars (Sean, Partner, Shared), read through their secret iCal links; the calendar decides whose an event is | TimeTree has no official API and every workaround can break without notice; Google is official and has an API a phase 3 assistant can use |
| Dec 8, 2026 | Weather location and unit (°F default) live in `backend/.env`, not in code | The location is private; `.env` is gitignored |
| Dec 8, 2026 | Fonts are self-hosted from npm (`@fontsource-variable`), not loaded from Google Fonts | The mirror should not depend on an outside font server |
| Dec 12, 2026 | New todos default to 5 points (1 to 1,000 allowed) (changed Dec 14: 20 points) | Smaller numbers; rewards feel earned |
| Dec 12, 2026 | Doing a todo together splits its points evenly; the completer gets the odd point | Fair for joint chores; the total always equals the todo's value |
| Dec 12, 2026 | Today, Week and Upcoming come from the due date; no stored scope | One source of truth; todos move between lists on their own |
| Dec 12, 2026 | Anyone can edit, delete or uncheck any todo; delete is soft | Two people who trust each other; soft delete keeps the points history intact |
| Dec 12, 2026 | Repeating todos move into the MVP (1.3), on a fixed calendar; missed occurrences don't pile up; the next occurrence can be skipped or moved to another day | Daily chores like dishes are core to the week of real use |
| Dec 12, 2026 | Users are seeded from `.env` on first start; partner is a placeholder name for now | Keeps PINs out of git; the name can change later |
| Dec 12, 2026 | SQL uses sqlx's compile-time checked `query!` macros; the query data is committed in `backend/.sqlx/` | Typos and type mismatches fail the build; `cross` and CI build offline with `SQLX_OFFLINE=true` |
| Dec 12, 2026 | Users are seeded from `USER1_NAME`/`USER1_PIN` and `USER2_NAME`/`USER2_PIN`, only into an empty table; login tokens never expire | Simple for two people; a phone stays logged in until its session row is removed |
| Dec 12, 2026 | `GET /api/todos` needs no login; every change does | The mirror has no login and only reads |
| Dec 12, 2026 | Unchecking always undoes a todo's latest completion (the done list flags it with `can_uncheck`) | Undoing an older one would leave a repeat's next date wrong |
| Dec 12, 2026 | Skipping an overdue repeat lands on today at the earliest; the last occurrence of a series can't be skipped | Clears a backlog in one tap; a skipped last occurrence would leave a todo that is neither open nor done |
| Dec 12, 2026 | Move is for repeats only and must land before the following occurrence; one-offs change their due date by editing | Keeps one occurrence at a time without an exceptions table |
| Dec 12, 2026 | Editing a repeat with the same rule and due date keeps its schedule (and any move); changing either restarts it from the due date | Renaming or re-pointing a chore shouldn't reset it; a new rule needs a new anchor |
| Dec 12, 2026 | A one-off is done when completed for its current due date, so moving a done todo's due date reopens it | One rule for one-offs and repeats; "do it again next week" works by editing the date |
| Dec 12, 2026 | Swagger UI uses utoipa-swagger-ui's `vendored` feature | Its files come from crates.io instead of a GitHub download at build time, so `cross` builds need no network; adds about 2 MB to the binary, read only when `/docs` is opened |
| Dec 12, 2026 | Points never expire or reset; the balance builds up forever | Simple, and rewards can be saved up for |
| Dec 12, 2026 | Weeks run Sunday to Saturday, for the This week lists and Done this week | Matches a wall calendar; on Saturday This week is empty and everything later is Upcoming |
| Dec 12, 2026 | No leaderboard for now; the Todos page shows today and this week together, with each person's balance | Not wanted yet; a weekly winner could come back in Phase 3 |
| Dec 12, 2026 | The Todos page is at `/mirror/todos` until the mirror can switch pages (1.7, 1.8) | Lets it be built and checked now without the remote |
| Dec 12, 2026 | Either person creates rewards and either can redeem any of them, with no approval; a reward can be redeemed again and again while points last | Two people who trust each other, as with todos |
| Dec 12, 2026 | Rewards are turned off, never deleted; costs are 1 to 100,000 points; a voucher keeps the cost it was redeemed at | Old vouchers keep pointing at their reward; editing a cost doesn't change what was paid |
| Dec 12, 2026 | Either person can mark any voucher used, or undo an unused one; undoing marks it undone and adds a matching positive ledger row | Whoever hands over the reward can tap it; undo works like unchecking a todo, so nothing is deleted |
| Dec 12, 2026 | The phone asks before redeeming or undoing | Both move points, so a mis-tap shouldn't |
| Dec 13, 2026 | Repeating calendar events are expanded on the server with `icalendar`'s `recurrence` feature (brings `rrule` and `chrono-tz`); moved and cancelled single occurrences are applied | Repeats are most of a weekly calendar; about 1 MB of time zone data in the binary, negligible RAM |
| Dec 13, 2026 | `GET /api/events` needs no login, like `GET /api/todos` | The mirror has no login and only reads; the app is LAN-only |
| Dec 13, 2026 | An event on both personal calendars (same UID and start) shows once, as Shared | An invite from one person to the other is a joint plan |
| Dec 13, 2026 | Coming up lists events later this month, beside the todo lists | Birthdays and trips a few weeks out should be visible |
| Dec 13, 2026 | Coming up's "Due later this month" became "Done today or early": today's completions, plus this week's that came before their due date | Shows progress on the mirror; uses the done list `/api/todos` already returns, so no API change |
| Dec 13, 2026 | Events marked Private in Google are shown as-is: the owner's secret link includes their details (checked with a test event) | Everything on a personal calendar is meant for the mirror (PLAN.md) |
| Dec 13, 2026 | The server fetches calendars every 45 minutes and weather every 35 (was 15 for both); restarting the server fetches right away | Calendar and weather change slowly; fewer outside requests |
| Dec 13, 2026 | Week ahead shows only the 7-day calendar strip (up to 6 events a day); due todos stay on Today and Coming up | A calendar-only view; the strip has room for more events |
| Dec 13, 2026 | Week ahead becomes the "8-day lookout": 8 days in two rows of four, up to 4 events a day, each with its start time (none for all-day events); Coming up starts after day 8 (changed Dec 14: Coming up shows all Shared events this month) | Wider columns leave room for times and longer titles |
| Dec 14, 2026 | Coming up's "Events later this month" lists only Shared events (from the Shared calendar, or on both personal calendars), from today to the end of the month, even those the 8-day lookout also shows | Personal plans stay on Today and the 8-day lookout; the month view is for every joint plan this month |
| Dec 14, 2026 | The Sean and Partner pages become a Calendar page (the month, all calendars by default, filterable to one person's or the Shared calendar) and a Todos and rewards page | A month view is more useful than per-person pages; the filter keeps each person's view a tap away |
| Dec 14, 2026 | Todos and rewards page design: To do (Today, then the next two weeks), Done (this week) below it, each in two columns, then Rewards under one heading in two columns, then each person's points at the bottom. It replaces the Todos panel at `/mirror/todos` and drops the weather. A repeating todo shows only its next occurrence | One page shows what to do, what's done, and what the points can buy |
| Dec 14, 2026 | Points scaled up: new todos default to 20 points (existing dev todos set to 20) and the example reward costs are 10× (600 to 3,000). The ledger was left as is | Bigger numbers feel more rewarding; ledger rows are never edited |
| Dec 8, 2026 | TS API types are generated with `npm run gen:api`, which runs openapi-typescript through a pinned `npx` | openapi-typescript 7 does not yet accept TypeScript 6 as a peer, so it can't be a normal dev dependency |
| Dec 15, 2026 | The mirror's pages change with the Ebb and rise transition: the clock and gold rule stay fixed, the old page's blocks fade and drift up, then the new page's blocks rise into place, about 1.35 s in all. Spec in `docs/design/transitions.md` | Picked from six options in the mockup; it uses only opacity and transform, the lightest load for the Pi at 4K |
