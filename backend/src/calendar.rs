//! Calendar events from Google Calendar, read through each calendar's secret
//! iCal link: the types the API returns, the `.ics` parser (with repeating
//! events expanded), and the feed fetch.
//!
//! The secret links are passwords. They never appear in logs, errors or
//! `Debug` output; feeds are named by their label ("Sean", "Shared").

use std::collections::HashMap;
use std::fmt;
use std::time::Duration;

use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, TimeDelta, TimeZone, Utc};
use icalendar::{
    Calendar, CalendarDateTime, Component, DatePerhapsTime, Event as IcsEvent, EventLike,
    EventStatus, rrule::Tz,
};
use serde::Serialize;
use utoipa::ToSchema;

/// What `GET /api/events` returns: one occurrence of an event.
#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
pub struct Event {
    /// Unique per occurrence, for list keys.
    pub id: String,
    pub title: String,
    /// Local start: `YYYY-MM-DDTHH:MM`, or `YYYY-MM-DD` for all-day events.
    pub start: String,
    /// Local end, in the same form as `start`. Exclusive: an all-day event on
    /// Dec 14 ends `2026-12-15`.
    pub end: String,
    pub all_day: bool,
    /// Whose event it is, from the calendar it is on. `null` means shared.
    pub owner_id: Option<i64>,
}

impl Event {
    /// The first day the event touches.
    pub fn first_day(&self) -> &str {
        &self.start[..10]
    }

    /// The last day the event touches (inclusive).
    pub fn last_day(&self) -> String {
        let end_day = NaiveDate::parse_from_str(&self.end[..10], "%Y-%m-%d")
            .expect("end is always a formatted date");
        // An exclusive end at midnight (or an all-day end) does not touch that day.
        let touches_end_day = !self.all_day && &self.end[10..] != "T00:00";
        if touches_end_day || self.end[..10] == self.start[..10] {
            self.end[..10].to_string()
        } else {
            (end_day - TimeDelta::days(1))
                .format("%Y-%m-%d")
                .to_string()
        }
    }
}

/// The local dates a fetch keeps events for: `start` up to, not including, `end`.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub start: NaiveDate,
    pub end: NaiveDate,
}

/// A place events come from. Today that is an `.ics` feed; the Google Calendar
/// API could replace it later (for writing events) without touching callers.
pub trait CalendarSource {
    /// Who the source is, for logs. Never the URL.
    fn label(&self) -> &str;

    /// Every event occurrence that overlaps `window`.
    async fn events(&self, client: &reqwest::Client, window: Window) -> Result<Vec<Event>, String>;
}

/// One calendar's secret iCal link and whose events it holds.
pub struct IcsFeed {
    pub label: String,
    pub url: String,
    /// `None` for the shared calendar.
    pub owner_id: Option<i64>,
}

// Written by hand so the URL can never end up in a log line.
impl fmt::Debug for IcsFeed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IcsFeed")
            .field("label", &self.label)
            .field("owner_id", &self.owner_id)
            .finish_non_exhaustive()
    }
}

/// Google feeds hold the calendar's whole history, a few MB at most. Anything
/// far bigger is refused rather than read into the Pi's memory.
const MAX_FEED_BYTES: usize = 10 * 1024 * 1024;

pub const FETCH_TIMEOUT: Duration = Duration::from_secs(20);

impl CalendarSource for IcsFeed {
    fn label(&self) -> &str {
        &self.label
    }

    async fn events(&self, client: &reqwest::Client, window: Window) -> Result<Vec<Event>, String> {
        let text = fetch_text(client, &self.url).await?;
        let parsed = parse(&text, window, self.owner_id, Tz::LOCAL)?;
        if parsed.skipped > 0 {
            tracing::warn!(
                calendar = %self.label,
                skipped = parsed.skipped,
                "some events could not be read"
            );
        }
        Ok(parsed.events)
    }
}

/// Downloads a feed, up to `MAX_FEED_BYTES`. Errors never include the URL.
async fn fetch_text(client: &reqwest::Client, url: &str) -> Result<String, String> {
    // reqwest puts the URL in its errors; strip it.
    let fail = |e: reqwest::Error| format!("request failed: {}", e.without_url());
    let mut response = client
        .get(url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(fail)?;
    let too_big = || format!("feed is larger than {} MB", MAX_FEED_BYTES / 1024 / 1024);
    if response
        .content_length()
        .is_some_and(|len| len > MAX_FEED_BYTES as u64)
    {
        return Err(too_big());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(fail)? {
        if body.len() + chunk.len() > MAX_FEED_BYTES {
            return Err(too_big());
        }
        body.extend_from_slice(&chunk);
    }
    String::from_utf8(body).map_err(|_| "feed is not UTF-8 text".to_string())
}

/// Events read from one feed, plus how many could not be read (an unknown
/// time zone, a bad date or rule). One bad event never drops the whole feed.
#[derive(Debug)]
pub struct Parsed {
    pub events: Vec<Event>,
    pub skipped: usize,
}

/// A start or end, after time zones are resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum When {
    Date(NaiveDate),
    Time(DateTime<Utc>),
}

/// Repeats are expanded up to this many occurrences per event inside the
/// window (a daily event over the ~9-week window needs ~63).
const MAX_OCCURRENCES: u16 = 500;

/// Reads an `.ics` feed and returns every occurrence overlapping `window`,
/// with times in `zone` (the server's local time in production).
pub fn parse(ics: &str, window: Window, owner_id: Option<i64>, zone: Tz) -> Result<Parsed, String> {
    let calendar: Calendar = ics.parse().map_err(|_| "feed is not a valid calendar")?;
    let mut skipped = 0;

    // Group by UID: the series itself, and its moved or cancelled instances.
    let mut masters: Vec<&IcsEvent> = Vec::new();
    let mut overrides: HashMap<&str, Vec<&IcsEvent>> = HashMap::new();
    for event in calendar.events() {
        match (event.get_uid(), event.get_recurrence_id()) {
            (Some(uid), Some(_)) => overrides.entry(uid).or_default().push(event),
            _ => masters.push(event),
        }
    }

    let mut events = Vec::new();
    // Moved instances shown on their own: their series is missing from the
    // feed (rare) or could not be read.
    let mut orphans: Vec<&IcsEvent> = Vec::new();
    for master in masters {
        let uid = master.get_uid().unwrap_or_default();
        let series_overrides = overrides.remove(uid).unwrap_or_default();
        match expand(master, &series_overrides, window, zone) {
            Some(occurrences) => {
                for (start, end, source) in occurrences {
                    events.push(to_event(uid, source, start, end, owner_id, zone));
                }
            }
            None => {
                skipped += 1;
                orphans.extend(series_overrides);
            }
        }
    }

    orphans.extend(overrides.into_values().flatten());
    for event in orphans {
        if is_cancelled(event) {
            continue;
        }
        match span(event, zone) {
            Some((start, end)) if overlaps(start, end, window, zone) => {
                let uid = event.get_uid().unwrap_or_default();
                events.push(to_event(uid, event, start, end, owner_id, zone));
            }
            Some(_) => {}
            None => skipped += 1,
        }
    }

    events.sort_by(|a, b| (&a.start, &a.title).cmp(&(&b.start, &b.title)));
    // Ids must be unique within a feed, or `merge` would drop all but one
    // (two events without a UID at the same time, a moved instance landing on
    // another occurrence). Repeats get a counter.
    let mut seen: HashMap<String, u32> = HashMap::new();
    for event in &mut events {
        let count = seen.entry(event.id.clone()).or_insert(0);
        *count += 1;
        if *count > 1 {
            event.id = format!("{}#{count}", event.id);
        }
    }
    Ok(Parsed { events, skipped })
}

/// Every occurrence of `master` in the window, with moved instances swapped
/// in and cancelled ones removed. `None` if the event cannot be read.
fn expand<'a>(
    master: &'a IcsEvent,
    overrides: &[&'a IcsEvent],
    window: Window,
    zone: Tz,
) -> Option<Vec<(When, When, &'a IcsEvent)>> {
    let (start, end) = span(master, zone)?;
    let duration = duration(start, end);

    // Instances replaced by an override, keyed by the start they replace.
    let mut replaced: HashMap<When, &IcsEvent> = HashMap::new();
    for event in overrides {
        // An override whose date cannot be read is ignored; the series still shows.
        if let Some(when) = event.get_recurrence_id().and_then(|id| to_when(id, zone)) {
            replaced.insert(when, event);
        }
    }

    let mut out = Vec::new();
    if !is_cancelled(master) {
        let starts = if master.property_value("RRULE").is_some()
            || master.multi_properties().contains_key("RDATE")
        {
            occurrence_starts(master, start, duration, window, zone)?
        } else {
            vec![start]
        };
        for occurrence in starts {
            if replaced.contains_key(&occurrence) {
                continue;
            }
            let occurrence_end = add(occurrence, duration);
            if overlaps(occurrence, occurrence_end, window, zone) {
                out.push((occurrence, occurrence_end, master));
            }
        }
    }

    // A moved instance shows at its new time, even if it moved into the
    // window from outside it.
    for event in replaced.into_values() {
        if is_cancelled(event) {
            continue;
        }
        if let Some((start, end)) = span(event, zone)
            && overlaps(start, end, window, zone)
        {
            out.push((start, end, event));
        }
    }
    Some(out)
}

/// Starts of a repeating event that can overlap the window. Always bounded:
/// never runs the rule's open-ended iterator.
fn occurrence_starts(
    master: &IcsEvent,
    start: When,
    duration: TimeDelta,
    window: Window,
    zone: Tz,
) -> Option<Vec<When>> {
    // Start early by the event's length, to catch occurrences already under way.
    let from = local_midnight(window.start, zone)? - duration - TimeDelta::seconds(1);
    let to = local_midnight(window.end, zone)?;
    let set = master.get_recurrence().ok()?.after(from).before(to);
    let result = set.all(MAX_OCCURRENCES);
    Some(
        result
            .dates
            .into_iter()
            .map(|dt| match start {
                // All-day repeats are expanded at midnight; keep just the date.
                When::Date(_) => When::Date(dt.date_naive()),
                When::Time(_) => When::Time(dt.with_timezone(&Utc)),
            })
            .collect(),
    )
}

/// Start and end of an event. A missing end means a zero-length timed event,
/// or a one-day all-day event (RFC 5545).
fn span(event: &IcsEvent, zone: Tz) -> Option<(When, When)> {
    let start = to_when(event.get_start()?, zone)?;
    let end = event.get_end().and_then(|e| to_when(e, zone)).or_else(|| {
        let length = parse_duration(event.property_value("DURATION")?)?;
        Some(add(start, length))
    });
    let end = match (start, end) {
        (When::Date(s), Some(When::Date(e))) if e > s => When::Date(e),
        (When::Date(s), _) => When::Date(s + TimeDelta::days(1)),
        (When::Time(s), Some(When::Time(e))) if e >= s => When::Time(e),
        (When::Time(s), _) => When::Time(s),
    };
    Some((start, end))
}

/// An RFC 5545 duration such as `PT1H30M`, `P3D` or `P1W`, used when an event
/// gives its length instead of an end. Negative durations are not accepted.
fn parse_duration(value: &str) -> Option<TimeDelta> {
    let rest = value.trim().strip_prefix('+').unwrap_or(value.trim());
    let rest = rest.strip_prefix('P')?;
    let (date_part, time_part) = rest.split_once('T').unwrap_or((rest, ""));
    let mut total = TimeDelta::zero();
    for (part, units) in [
        (date_part, &[('W', 7 * 86_400), ('D', 86_400)][..]),
        (time_part, &[('H', 3_600), ('M', 60), ('S', 1)][..]),
    ] {
        let mut number = String::new();
        for c in part.chars() {
            if c.is_ascii_digit() {
                number.push(c);
                continue;
            }
            let seconds = units.iter().find(|(unit, _)| *unit == c)?.1;
            let n: i64 = number.parse().ok()?;
            total += TimeDelta::seconds(n.checked_mul(seconds)?);
            number.clear();
        }
        if !number.is_empty() {
            return None;
        }
    }
    Some(total)
}

fn to_when(value: DatePerhapsTime, zone: Tz) -> Option<When> {
    match value {
        DatePerhapsTime::Date(date) => Some(When::Date(date)),
        DatePerhapsTime::DateTime(CalendarDateTime::Floating(naive)) => {
            local_time(naive, zone).map(|dt| When::Time(dt.with_timezone(&Utc)))
        }
        // UTC, or a named zone (Google uses IANA names such as America/Chicago).
        DatePerhapsTime::DateTime(dt) => dt.try_into_utc().map(When::Time),
    }
}

fn duration(start: When, end: When) -> TimeDelta {
    match (start, end) {
        (When::Date(s), When::Date(e)) => e - s,
        (When::Time(s), When::Time(e)) => e - s,
        _ => TimeDelta::zero(),
    }
}

fn add(when: When, delta: TimeDelta) -> When {
    match when {
        When::Date(d) => When::Date(d + delta),
        When::Time(t) => When::Time(t + delta),
    }
}

/// Whether `[start, end)` touches the window. A zero-length event counts at its start.
fn overlaps(start: When, end: When, window: Window, zone: Tz) -> bool {
    match (start, end) {
        (When::Date(s), When::Date(e)) => s < window.end && e > window.start,
        (When::Time(s), When::Time(e)) => {
            let (Some(from), Some(to)) = (
                local_midnight(window.start, zone),
                local_midnight(window.end, zone),
            ) else {
                return false;
            };
            s < to && (e > from || (e == s && s >= from))
        }
        _ => false,
    }
}

fn local_time(naive: NaiveDateTime, zone: Tz) -> Option<DateTime<Tz>> {
    // `earliest` picks a side of a repeated hour. A time skipped by a DST change
    // (in some zones that is midnight) moves to the hour after the gap.
    zone.from_local_datetime(&naive).earliest().or_else(|| {
        zone.from_local_datetime(&(naive + TimeDelta::hours(1)))
            .earliest()
    })
}

fn local_midnight(date: NaiveDate, zone: Tz) -> Option<DateTime<Tz>> {
    local_time(date.and_hms_opt(0, 0, 0)?, zone)
}

fn is_cancelled(event: &IcsEvent) -> bool {
    event.get_status() == Some(EventStatus::Cancelled)
}

fn to_event(
    uid: &str,
    source: &IcsEvent,
    start: When,
    end: When,
    owner_id: Option<i64>,
    zone: Tz,
) -> Event {
    let format = |when: When| match when {
        When::Date(d) => d.format("%Y-%m-%d").to_string(),
        When::Time(t) => t.with_timezone(&zone).format("%Y-%m-%dT%H:%M").to_string(),
    };
    let start = format(start);
    let title = source
        .get_summary()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or("(No title)");
    // Google always sets a UID; other feeds might not.
    let key = if uid.is_empty() { title } else { uid };
    Event {
        id: format!("{key}@{start}"),
        title: title.to_string(),
        all_day: !start.contains('T'),
        end: format(end),
        start,
        owner_id,
    }
}

/// Combines every feed's events. An event on both personal calendars (one
/// person invited the other) becomes one shared event. Sorted by start.
pub fn merge(feeds: impl IntoIterator<Item = Vec<Event>>) -> Vec<Event> {
    let mut by_id: HashMap<String, Event> = HashMap::new();
    for event in feeds.into_iter().flatten() {
        match by_id.get_mut(&event.id) {
            Some(existing) if existing.owner_id != event.owner_id => existing.owner_id = None,
            Some(_) => {}
            None => {
                by_id.insert(event.id.clone(), event);
            }
        }
    }
    let mut events: Vec<Event> = by_id.into_values().collect();
    events.sort_by(|a, b| (&a.start, &a.title, &a.id).cmp(&(&b.start, &b.title, &b.id)));
    events
}

/// The events touching any day from `from` to `to`, inclusive.
pub fn between(events: &[Event], from: NaiveDate, to: NaiveDate) -> Vec<Event> {
    let (from, to) = (
        from.format("%Y-%m-%d").to_string(),
        to.format("%Y-%m-%d").to_string(),
    );
    events
        .iter()
        .filter(|e| e.first_day() <= to.as_str() && e.last_day() >= from)
        .cloned()
        .collect()
}

/// The fetch window for "today": from the start of the mirror's month grid
/// (the Sunday on or before the 1st) or yesterday, whichever is earlier,
/// through about six weeks ahead, so the Calendar page can show the whole
/// month and Coming up the rest of it.
pub fn window_for(today: NaiveDate) -> Window {
    let first = today.with_day(1).unwrap_or(today);
    let grid_start = first - TimeDelta::days(first.weekday().num_days_from_sunday().into());
    Window {
        start: grid_start.min(today - TimeDelta::days(1)),
        end: today + TimeDelta::days(46),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Shaped like Google's feed: TZID times, UTC times, all-day dates, a weekly
    // series with an EXDATE, a moved instance and a cancelled instance.
    const FEED: &str = "BEGIN:VCALENDAR\r
VERSION:2.0\r
PRODID:-//Google Inc//Google Calendar 70.9054//EN\r
X-WR-TIMEZONE:America/Chicago\r
BEGIN:VEVENT\r
UID:dentist@google.com\r
DTSTART;TZID=America/Chicago:20261214T093000\r
DTEND;TZID=America/Chicago:20261214T103000\r
SUMMARY:Dentist\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:call@google.com\r
DTSTART:20261214T200000Z\r
DTEND:20261214T203000Z\r
SUMMARY:Call\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:holiday@google.com\r
DTSTART;VALUE=DATE:20261215\r
DTEND;VALUE=DATE:20261216\r
SUMMARY:Day off\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:trip@google.com\r
DTSTART;VALUE=DATE:20261210\r
DTEND;VALUE=DATE:20261213\r
SUMMARY:Trip\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:old@google.com\r
DTSTART:20250101T150000Z\r
DTEND:20250101T160000Z\r
SUMMARY:Long ago\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:called-off@google.com\r
DTSTART:20261216T150000Z\r
DTEND:20261216T160000Z\r
STATUS:CANCELLED\r
SUMMARY:Called off\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:standup@google.com\r
DTSTART;TZID=America/Chicago:20261102T080000\r
DTEND;TZID=America/Chicago:20261102T081500\r
RRULE:FREQ=WEEKLY;BYDAY=MO\r
EXDATE;TZID=America/Chicago:20261221T080000\r
SUMMARY:Standup\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:standup@google.com\r
RECURRENCE-ID;TZID=America/Chicago:20261214T080000\r
DTSTART;TZID=America/Chicago:20261215T100000\r
DTEND;TZID=America/Chicago:20261215T101500\r
SUMMARY:Standup (moved)\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:standup@google.com\r
RECURRENCE-ID;TZID=America/Chicago:20261228T080000\r
DTSTART;TZID=America/Chicago:20261228T080000\r
DTEND;TZID=America/Chicago:20261228T081500\r
STATUS:CANCELLED\r
SUMMARY:Standup\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:bad-zone@google.com\r
DTSTART;TZID=Not/AZone:20261214T090000\r
SUMMARY:Unreadable\r
END:VEVENT\r
END:VCALENDAR\r
";

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn window() -> Window {
        Window {
            start: date(2026, 12, 12),
            end: date(2027, 1, 10),
        }
    }

    fn parsed() -> Parsed {
        parse(FEED, window(), Some(1), Tz::America__Chicago).unwrap()
    }

    fn starts(events: &[Event], title: &str) -> Vec<String> {
        events
            .iter()
            .filter(|e| e.title == title)
            .map(|e| e.start.clone())
            .collect()
    }

    #[test]
    fn reads_timed_and_all_day_events_in_local_time() {
        let events = parsed().events;
        let dentist = events.iter().find(|e| e.title == "Dentist").unwrap();
        assert_eq!(dentist.start, "2026-12-14T09:30");
        assert_eq!(dentist.end, "2026-12-14T10:30");
        assert!(!dentist.all_day);
        assert_eq!(dentist.owner_id, Some(1));

        // 20:00 UTC is 14:00 in Chicago.
        assert_eq!(starts(&events, "Call"), ["2026-12-14T14:00"]);

        let day_off = events.iter().find(|e| e.title == "Day off").unwrap();
        assert_eq!(
            (day_off.start.as_str(), day_off.end.as_str()),
            ("2026-12-15", "2026-12-16")
        );
        assert!(day_off.all_day);
    }

    #[test]
    fn keeps_only_the_window_and_drops_cancelled_events() {
        let events = parsed().events;
        // The trip ends on the window's first day, so it still shows.
        assert_eq!(starts(&events, "Trip"), ["2026-12-10"]);
        assert!(starts(&events, "Long ago").is_empty());
        assert!(starts(&events, "Called off").is_empty());
    }

    #[test]
    fn expands_repeats_with_exceptions_and_moved_instances() {
        let events = parsed().events;
        // Dec 14 moved to Dec 15, Dec 21 removed by EXDATE, Dec 28 cancelled.
        assert_eq!(starts(&events, "Standup"), ["2027-01-04T08:00"]);
        assert_eq!(starts(&events, "Standup (moved)"), ["2026-12-15T10:00"]);
    }

    #[test]
    fn skips_unreadable_events_without_failing_the_feed() {
        let parsed = parsed();
        assert_eq!(parsed.skipped, 1);
        assert!(starts(&parsed.events, "Unreadable").is_empty());
    }

    #[test]
    fn reads_duration_when_there_is_no_end() {
        let feed = "BEGIN:VCALENDAR\r
VERSION:2.0\r
BEGIN:VEVENT\r
UID:camp\r
DTSTART;VALUE=DATE:20261220\r
DURATION:P3D\r
SUMMARY:Camp\r
END:VEVENT\r
BEGIN:VEVENT\r
UID:meeting\r
DTSTART:20261214T150000Z\r
DURATION:PT1H30M\r
SUMMARY:Meeting\r
END:VEVENT\r
END:VCALENDAR\r
";
        let events = parse(feed, window(), None, Tz::UTC).unwrap().events;
        assert_eq!(events[0].end, "2026-12-14T16:30");
        assert_eq!(events[1].end, "2026-12-23");
        assert_eq!(parse_duration("P1W"), Some(TimeDelta::days(7)));
        assert_eq!(parse_duration("P1DT2H"), Some(TimeDelta::hours(26)));
        assert_eq!(parse_duration("-PT1H"), None);
        assert_eq!(parse_duration("PT1X"), None);
    }

    #[test]
    fn events_without_uid_at_the_same_time_both_show() {
        let feed = "BEGIN:VCALENDAR\r
VERSION:2.0\r
BEGIN:VEVENT\r
DTSTART:20261214T150000Z\r
SUMMARY:Gym\r
END:VEVENT\r
BEGIN:VEVENT\r
DTSTART:20261214T150000Z\r
SUMMARY:Gym\r
END:VEVENT\r
BEGIN:VEVENT\r
DTSTART:20261214T150000Z\r
SUMMARY:Dentist\r
END:VEVENT\r
END:VCALENDAR\r
";
        let events = parse(feed, window(), None, Tz::UTC).unwrap().events;
        assert_eq!(merge([events]).len(), 3);
    }

    #[test]
    fn midnight_skipped_by_dst_still_has_a_window() {
        // Santiago springs forward at midnight: Sep 6, 2026 starts at 01:00.
        let zone = Tz::America__Santiago;
        assert!(local_midnight(date(2026, 9, 6), zone).is_some());
    }

    #[test]
    fn rejects_text_that_is_not_a_calendar() {
        assert!(parse("<html>Sign in</html>", window(), None, Tz::UTC).is_err());
    }

    #[test]
    fn shared_invites_merge_into_one_event() {
        let sean = parse(FEED, window(), Some(1), Tz::America__Chicago).unwrap();
        let partner = parse(FEED, window(), Some(2), Tz::America__Chicago).unwrap();
        let only_sean = vec![Event {
            id: "solo@2026-12-20".into(),
            title: "Solo".into(),
            start: "2026-12-20".into(),
            end: "2026-12-21".into(),
            all_day: true,
            owner_id: Some(1),
        }];
        let merged = merge([sean.events.clone(), partner.events, only_sean]);
        assert_eq!(merged.len(), sean.events.len() + 1);
        let dentist = merged.iter().find(|e| e.title == "Dentist").unwrap();
        assert_eq!(dentist.owner_id, None);
        let solo = merged.iter().find(|e| e.title == "Solo").unwrap();
        assert_eq!(solo.owner_id, Some(1));
        assert!(merged.windows(2).all(|w| w[0].start <= w[1].start));
    }

    #[test]
    fn window_starts_at_the_month_grid_or_yesterday() {
        let day = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        // Dec 1, 2026 is a Tuesday: the grid starts on Sunday, Nov 29.
        let mid_month = window_for(day("2026-12-14"));
        assert_eq!(mid_month.start, day("2026-11-29"));
        assert_eq!(mid_month.end, day("2027-01-29"));
        // Nov 1, 2026 is a Sunday, so on Nov 1 yesterday comes first.
        assert_eq!(window_for(day("2026-11-01")).start, day("2026-10-31"));
    }

    #[test]
    fn between_uses_the_days_an_event_touches() {
        let events = parsed().events;
        let on_13th: Vec<_> = between(&events, date(2026, 12, 13), date(2026, 12, 13));
        // The trip's end is exclusive (Dec 13), so it does not touch the 13th.
        assert!(on_13th.is_empty());
        let on_15th = between(&events, date(2026, 12, 15), date(2026, 12, 15));
        let titles: Vec<_> = on_15th.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, ["Day off", "Standup (moved)"]);
    }

    #[test]
    fn overnight_event_touches_both_days() {
        let event = Event {
            id: "x".into(),
            title: "Late show".into(),
            start: "2026-12-14T22:00".into(),
            end: "2026-12-15T01:00".into(),
            all_day: false,
            owner_id: None,
        };
        assert_eq!(event.last_day(), "2026-12-15");
        let to_midnight = Event {
            end: "2026-12-15T00:00".into(),
            ..event
        };
        assert_eq!(to_midnight.last_day(), "2026-12-14");
    }

    #[tokio::test]
    async fn fetch_errors_never_show_the_secret_link() {
        // Nothing listens on port 9, so the request fails (refused, or timed out
        // where a firewall drops it). reqwest's own error text holds the URL.
        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(300))
            .build()
            .unwrap();
        let err = fetch_text(
            &client,
            "http://127.0.0.1:9/calendar/ical/private-s3cr3t/basic.ics",
        )
        .await
        .unwrap_err();
        assert!(!err.contains("s3cr3t"), "{err}");

        let feed = IcsFeed {
            label: "Sean".into(),
            url: "https://example.invalid/private-s3cr3t".into(),
            owner_id: Some(1),
        };
        assert!(!format!("{feed:?}").contains("s3cr3t"));
    }
}
