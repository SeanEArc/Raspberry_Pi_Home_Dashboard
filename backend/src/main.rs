mod auth;
mod calendar;
mod config;
mod db;
mod error;
mod jobs;
mod repeat;
mod routes;
mod state;
mod weather;

use tracing_subscriber::EnvFilter;
use utoipa::OpenApi;

use crate::{
    calendar::IcsFeed,
    config::{CalendarLink, CalendarOwner, Config},
    state::AppState,
};

#[tokio::main]
async fn main() {
    // `mirror-server --openapi` prints the API spec and exits. The frontend's
    // `npm run gen:api` uses it to generate TypeScript types.
    if std::env::args().any(|arg| arg == "--openapi") {
        println!(
            "{}",
            routes::ApiDoc::openapi()
                .to_pretty_json()
                .expect("spec serializes")
        );
        return;
    }

    // A missing .env is fine: on the Pi the settings can come from systemd.
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    if let Err(e) = run().await {
        tracing::error!("{e}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let config = Config::from_env()?;

    let db = db::connect(&config.database_path)
        .await
        .map_err(|e| format!("database {}: {e}", config.database_path.display()))?;
    match &config.seed_users {
        Some(users) => {
            if db::seed_users(&db, users)
                .await
                .map_err(|e| format!("seeding users: {e}"))?
            {
                tracing::info!("created users {} and {}", users[0].name, users[1].name);
            }
        }
        None => tracing::warn!("USER1_PIN and USER2_PIN are not set; no users are created"),
    }
    let state = AppState::new(db);

    match config.weather {
        Some(weather) => {
            tokio::spawn(jobs::weather::run(state.clone(), weather));
        }
        None => {
            tracing::warn!("WEATHER_LATITUDE and WEATHER_LONGITUDE are not set; weather is off")
        }
    }

    let feeds = calendar_feeds(&state, config.calendars).await?;
    if feeds.is_empty() {
        tracing::warn!("no CALENDAR_*_ICS link is set; the calendar is off");
    } else {
        tokio::spawn(jobs::calendar::run(state.clone(), feeds));
    }

    let app = routes::router(state, &config.static_dir);
    let listener = tokio::net::TcpListener::bind(config.bind_addr)
        .await
        .map_err(|e| format!("cannot listen on {}: {e}", config.bind_addr))?;
    tracing::info!("listening on http://{}", config.bind_addr);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|e| format!("server error: {e}"))
}

/// Pairs each calendar link with its person: USER1 is the first user by id,
/// USER2 the second (the order they were seeded in). A personal calendar is
/// skipped while there are no users yet.
async fn calendar_feeds(
    state: &AppState,
    links: Vec<CalendarLink>,
) -> Result<Vec<IcsFeed>, String> {
    let users = sqlx::query_as!(auth::User, "SELECT id, name, color FROM users ORDER BY id")
        .fetch_all(&state.db)
        .await
        .map_err(|e| format!("reading users: {e}"))?;
    let mut feeds = Vec::new();
    for CalendarLink { owner, url } in links {
        let user = match owner {
            CalendarOwner::User1 => users.first(),
            CalendarOwner::User2 => users.get(1),
            CalendarOwner::Shared => {
                feeds.push(IcsFeed {
                    label: "Shared".into(),
                    url,
                    owner_id: None,
                });
                continue;
            }
        };
        match user {
            Some(user) => feeds.push(IcsFeed {
                label: user.name.clone(),
                url,
                owner_id: Some(user.id),
            }),
            None => tracing::warn!(?owner, "no such user yet; skipping that calendar"),
        }
    }
    Ok(feeds)
}

/// Resolves on Ctrl+C or SIGTERM (what systemd sends on stop), so in-flight
/// requests finish and SQLite closes cleanly.
async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.ok();
    };
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    };
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutting down");
}
