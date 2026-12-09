//! Weather from Open-Meteo (free, no API key): the types the API returns, and
//! the fetch that turns Open-Meteo's response into them.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::config::WeatherConfig;

/// What `GET /api/weather` returns. Temperatures are in `unit`.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct Weather {
    pub unit: Unit,
    pub current: CurrentWeather,
    /// Today's high and low.
    pub today: DayRange,
    /// The next 5 days, starting tomorrow.
    pub forecast: Vec<DailyForecast>,
}

#[derive(Clone, Copy, Debug, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Fahrenheit,
    Celsius,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct CurrentWeather {
    pub temperature: f64,
    pub condition: Condition,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DayRange {
    pub high: f64,
    pub low: f64,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct DailyForecast {
    /// Local date at the configured location, `YYYY-MM-DD`.
    pub date: String,
    pub high: f64,
    pub low: f64,
    pub condition: Condition,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct Condition {
    /// Short text for the mirror, such as "Partly cloudy".
    pub label: String,
    pub icon: Icon,
}

/// Which icon the mirror draws.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Icon {
    Clear,
    ClearNight,
    PartlyCloudy,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Thunder,
}

/// Fetches the current conditions and a 6-day forecast (today + 5).
pub async fn fetch(client: &reqwest::Client, config: &WeatherConfig) -> Result<Weather, String> {
    let latitude = config.latitude.to_string();
    let longitude = config.longitude.to_string();
    let response: OpenMeteoResponse = client
        .get("https://api.open-meteo.com/v1/forecast")
        .query(&[
            ("latitude", latitude.as_str()),
            ("longitude", longitude.as_str()),
            ("current", "temperature_2m,weather_code,is_day"),
            (
                "daily",
                "weather_code,temperature_2m_max,temperature_2m_min",
            ),
            ("temperature_unit", config.unit.as_str()),
            // Daily values follow the location's own calendar days.
            ("timezone", "auto"),
            ("forecast_days", "6"),
        ])
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("request failed: {e}"))?
        .json()
        .await
        .map_err(|e| format!("unexpected response: {e}"))?;

    let unit = match config.unit {
        crate::config::TemperatureUnit::Fahrenheit => Unit::Fahrenheit,
        crate::config::TemperatureUnit::Celsius => Unit::Celsius,
    };
    from_open_meteo(response, unit)
}

// Only the fields we ask for in `fetch`.
#[derive(Deserialize)]
struct OpenMeteoResponse {
    current: OpenMeteoCurrent,
    daily: OpenMeteoDaily,
}

#[derive(Deserialize)]
struct OpenMeteoCurrent {
    temperature_2m: f64,
    weather_code: u8,
    is_day: u8,
}

#[derive(Deserialize)]
struct OpenMeteoDaily {
    time: Vec<String>,
    weather_code: Vec<u8>,
    temperature_2m_max: Vec<f64>,
    temperature_2m_min: Vec<f64>,
}

fn from_open_meteo(r: OpenMeteoResponse, unit: Unit) -> Result<Weather, String> {
    let d = r.daily;
    let days = d.time.len();
    if days < 6
        || d.weather_code.len() != days
        || d.temperature_2m_max.len() != days
        || d.temperature_2m_min.len() != days
    {
        return Err(format!("expected 6 matching daily entries, got {days}"));
    }

    let forecast = (1..6)
        .map(|i| DailyForecast {
            date: d.time[i].clone(),
            high: d.temperature_2m_max[i],
            low: d.temperature_2m_min[i],
            condition: condition(d.weather_code[i], true),
        })
        .collect();

    Ok(Weather {
        unit,
        current: CurrentWeather {
            temperature: r.current.temperature_2m,
            condition: condition(r.current.weather_code, r.current.is_day == 1),
        },
        today: DayRange {
            high: d.temperature_2m_max[0],
            low: d.temperature_2m_min[0],
        },
        forecast,
    })
}

/// Maps a WMO weather code (what Open-Meteo returns) to a label and icon.
fn condition(code: u8, is_day: bool) -> Condition {
    use Icon::*;
    let (label, icon) = match code {
        0 if is_day => ("Sunny", Clear),
        0 => ("Clear", ClearNight),
        1 => ("Mostly clear", if is_day { Clear } else { ClearNight }),
        2 => ("Partly cloudy", PartlyCloudy),
        3 => ("Cloudy", Cloudy),
        45 | 48 => ("Fog", Fog),
        51..=55 => ("Drizzle", Rain),
        56 | 57 => ("Freezing drizzle", Rain),
        61 => ("Light rain", Rain),
        63 => ("Rain", Rain),
        65 => ("Heavy rain", Rain),
        66 | 67 => ("Freezing rain", Rain),
        71 => ("Light snow", Snow),
        73 => ("Snow", Snow),
        75 => ("Heavy snow", Snow),
        77 => ("Snow grains", Snow),
        80..=82 => ("Showers", Rain),
        85 => ("Flurries", Snow),
        86 => ("Snow showers", Snow),
        95 => ("Thunderstorm", Thunder),
        96 | 99 => ("Thunderstorm, hail", Thunder),
        _ => ("Unknown", Cloudy),
    };
    Condition {
        label: label.to_string(),
        icon,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "latitude": 0, "longitude": 0,
        "current": { "time": "2026-12-08T20:00", "temperature_2m": 41.2, "weather_code": 2, "is_day": 0 },
        "daily": {
            "time": ["2026-12-08","2026-12-09","2026-12-10","2026-12-11","2026-12-12","2026-12-13"],
            "weather_code": [2, 2, 0, 63, 3, 85],
            "temperature_2m_max": [46.0, 44.0, 49.0, 47.0, 40.0, 34.0],
            "temperature_2m_min": [33.0, 31.0, 35.0, 38.0, 29.0, 24.0]
        }
    }"#;

    #[test]
    fn parses_open_meteo_response() {
        let raw: OpenMeteoResponse = serde_json::from_str(SAMPLE).unwrap();
        let w = from_open_meteo(raw, Unit::Fahrenheit).unwrap();

        assert_eq!(w.current.temperature, 41.2);
        assert_eq!(w.current.condition.label, "Partly cloudy");
        assert_eq!((w.today.high, w.today.low), (46.0, 33.0));
        assert_eq!(w.forecast.len(), 5);
        assert_eq!(w.forecast[0].date, "2026-12-09");
        assert_eq!(w.forecast[1].condition.label, "Sunny");
        assert_eq!(w.forecast[4].condition.icon, Icon::Snow);
    }

    #[test]
    fn rejects_short_forecast() {
        let short = SAMPLE.replace(r#","2026-12-13""#, "");
        let raw: OpenMeteoResponse = serde_json::from_str(&short).unwrap();
        assert!(from_open_meteo(raw, Unit::Fahrenheit).is_err());
    }
}
