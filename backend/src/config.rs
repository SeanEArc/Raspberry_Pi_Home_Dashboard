//! Settings read from environment variables. `main` loads `.env` first (dotenvy),
//! so in development they live in `backend/.env`. See `.env.example`.

use std::{env, net::SocketAddr, path::PathBuf};

pub struct Config {
    /// Where the server listens. Loopback by default; the Pi sets `0.0.0.0:8080`
    /// so phones on the LAN can reach it.
    pub bind_addr: SocketAddr,
    /// Path of the SQLite database file. Created on first start.
    pub database_path: PathBuf,
    /// The built React app (`frontend/dist`).
    pub static_dir: PathBuf,
    /// `None` when the location is not set: the weather job then stays off.
    pub weather: Option<WeatherConfig>,
    /// The two people, used only to fill an empty `users` table on first start.
    /// `None` when the PINs are not set.
    pub seed_users: Option<[SeedUser; 2]>,
    /// The calendars' secret iCal links that are set. Empty means the calendar
    /// job stays off.
    pub calendars: Vec<CalendarLink>,
}

pub struct SeedUser {
    pub name: String,
    pub pin: String,
}

/// Whose calendar a secret iCal link is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CalendarOwner {
    User1,
    User2,
    Shared,
}

/// A calendar's secret iCal link. The URL is a password: no `Debug`, and it is
/// never put in an error message or log.
pub struct CalendarLink {
    pub owner: CalendarOwner,
    pub url: String,
}

pub struct WeatherConfig {
    pub latitude: f64,
    pub longitude: f64,
    pub unit: TemperatureUnit,
}

#[derive(Clone, Copy)]
pub enum TemperatureUnit {
    Fahrenheit,
    Celsius,
}

impl TemperatureUnit {
    /// The value Open-Meteo expects for `temperature_unit`.
    pub fn as_str(self) -> &'static str {
        match self {
            TemperatureUnit::Fahrenheit => "fahrenheit",
            TemperatureUnit::Celsius => "celsius",
        }
    }
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Ok(Config {
            bind_addr: parse_var("BIND_ADDR", "127.0.0.1:8080")?,
            database_path: var_or("DATABASE_PATH", "mirror.db").into(),
            static_dir: var_or("STATIC_DIR", "../frontend/dist").into(),
            weather: weather_from_env()?,
            seed_users: seed_users_from_env()?,
            calendars: calendars_from_env()?,
        })
    }
}

fn weather_from_env() -> Result<Option<WeatherConfig>, String> {
    // Unset or blank (as in .env.example) means weather is off.
    let set = |name| env::var(name).ok().filter(|v| !v.trim().is_empty());
    let (Some(lat), Some(lon)) = (set("WEATHER_LATITUDE"), set("WEATHER_LONGITUDE")) else {
        return Ok(None);
    };
    let latitude: f64 = lat
        .parse()
        .map_err(|_| "WEATHER_LATITUDE is not a number")?;
    let longitude: f64 = lon
        .parse()
        .map_err(|_| "WEATHER_LONGITUDE is not a number")?;
    if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
        return Err("WEATHER_LATITUDE or WEATHER_LONGITUDE is out of range".into());
    }
    let unit = match var_or("WEATHER_UNIT", "fahrenheit").to_lowercase().as_str() {
        "fahrenheit" => TemperatureUnit::Fahrenheit,
        "celsius" => TemperatureUnit::Celsius,
        other => {
            return Err(format!(
                "WEATHER_UNIT must be fahrenheit or celsius, not {other:?}"
            ));
        }
    };
    Ok(Some(WeatherConfig {
        latitude,
        longitude,
        unit,
    }))
}

fn seed_users_from_env() -> Result<Option<[SeedUser; 2]>, String> {
    let user = |n: u8, default_name: &str| -> Result<Option<SeedUser>, String> {
        let pin = var_or(&format!("USER{n}_PIN"), "");
        if pin.trim().is_empty() {
            return Ok(None);
        }
        if pin.len() != 4 || !pin.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!("USER{n}_PIN must be 4 digits"));
        }
        let name = var_or(&format!("USER{n}_NAME"), default_name)
            .trim()
            .to_string();
        if name.is_empty() || name.chars().count() > 40 {
            return Err(format!("USER{n}_NAME must be 1 to 40 characters"));
        }
        Ok(Some(SeedUser { name, pin }))
    };
    match (user(1, "Sean")?, user(2, "Partner")?) {
        (Some(a), Some(b)) if a.name == b.name => {
            Err("USER1_NAME and USER2_NAME must differ".into())
        }
        (Some(a), Some(b)) => Ok(Some([a, b])),
        (None, None) => Ok(None),
        _ => Err("set both USER1_PIN and USER2_PIN, or neither".into()),
    }
}

fn calendars_from_env() -> Result<Vec<CalendarLink>, String> {
    let mut links = Vec::new();
    for (name, owner) in [
        ("CALENDAR_USER1_ICS", CalendarOwner::User1),
        ("CALENDAR_USER2_ICS", CalendarOwner::User2),
        ("CALENDAR_SHARED_ICS", CalendarOwner::Shared),
    ] {
        let url = var_or(name, "").trim().to_string();
        if url.is_empty() {
            continue;
        }
        // Never echo the value: it is a secret link.
        if !url.starts_with("https://") {
            return Err(format!("{name} must be an https:// link"));
        }
        links.push(CalendarLink { owner, url });
    }
    Ok(links)
}

fn var_or(name: &str, default: &str) -> String {
    env::var(name).unwrap_or_else(|_| default.to_string())
}

fn parse_var<T: std::str::FromStr>(name: &str, default: &str) -> Result<T, String> {
    var_or(name, default)
        .parse()
        .map_err(|_| format!("{name} is not valid"))
}
