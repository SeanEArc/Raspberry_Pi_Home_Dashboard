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

fn var_or(name: &str, default: &str) -> String {
    env::var(name).unwrap_or_else(|_| default.to_string())
}

fn parse_var<T: std::str::FromStr>(name: &str, default: &str) -> Result<T, String> {
    var_or(name, default)
        .parse()
        .map_err(|_| format!("{name} is not valid"))
}
