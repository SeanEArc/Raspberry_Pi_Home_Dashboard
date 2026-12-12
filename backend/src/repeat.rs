//! Repeat rules for todos: every N days, or every N weeks on chosen weekdays,
//! from a start date and up to an optional end date. See docs/PLAN.md,
//! "Repeating todos".

use chrono::{Datelike, Days, NaiveDate};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Day,
    Week,
}

impl Unit {
    /// The value stored in `todos.repeat_unit`.
    pub fn as_str(self) -> &'static str {
        match self {
            Unit::Day => "day",
            Unit::Week => "week",
        }
    }

    pub fn parse(value: &str) -> Option<Unit> {
        match value {
            "day" => Some(Unit::Day),
            "week" => Some(Unit::Week),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Weekday {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

const WEEKDAYS: [Weekday; 7] = [
    Weekday::Mon,
    Weekday::Tue,
    Weekday::Wed,
    Weekday::Thu,
    Weekday::Fri,
    Weekday::Sat,
    Weekday::Sun,
];

/// Weekdays as the bitmask stored in `todos.repeat_weekdays`: Monday = 1,
/// Tuesday = 2, ... Sunday = 64.
pub fn weekdays_to_mask(days: &[Weekday]) -> u8 {
    days.iter().fold(0, |mask, day| mask | 1 << *day as u8)
}

pub fn mask_to_weekdays(mask: u8) -> Vec<Weekday> {
    WEEKDAYS
        .into_iter()
        .filter(|day| mask & (1 << *day as u8) != 0)
        .collect()
}

/// The largest allowed N in "every N days/weeks". Keeps the date search short.
pub const MAX_EVERY: u32 = 99;

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub unit: Unit,
    pub every: u32,
    /// Weekly rules only; 0 for daily.
    pub weekdays: u8,
    /// Anchors which days (or weeks) count. Every N days counts from this day;
    /// every N weeks counts from the week (Monday to Sunday) it falls in.
    pub start: NaiveDate,
    pub until: Option<NaiveDate>,
}

impl Rule {
    pub fn is_scheduled(&self, date: NaiveDate) -> bool {
        if date < self.start || self.until.is_some_and(|until| date > until) {
            return false;
        }
        let every = i64::from(self.every.max(1));
        match self.unit {
            Unit::Day => (date - self.start).num_days() % every == 0,
            Unit::Week => {
                let on_weekday = self.weekdays & (1 << date.weekday().num_days_from_monday()) != 0;
                let weeks = (monday_of(date) - monday_of(self.start)).num_days() / 7;
                on_weekday && weeks % every == 0
            }
        }
    }

    /// The first scheduled date on or after `date`, or `None` once the series
    /// has ended.
    pub fn first_on_or_after(&self, date: NaiveDate) -> Option<NaiveDate> {
        let mut day = date.max(self.start);
        // Any span of N weeks plus one contains a scheduled day if one exists.
        for _ in 0..=7 * (self.every.min(MAX_EVERY) + 1) {
            if self.until.is_some_and(|until| day > until) {
                return None;
            }
            if self.is_scheduled(day) {
                return Some(day);
            }
            day = day.succ_opt()?;
        }
        None
    }

    /// The first scheduled date strictly after `date`.
    pub fn next_after(&self, date: NaiveDate) -> Option<NaiveDate> {
        self.first_on_or_after(date.succ_opt()?)
    }
}

fn monday_of(date: NaiveDate) -> NaiveDate {
    date - Days::new(u64::from(date.weekday().num_days_from_monday()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, month, day).unwrap()
    }

    fn weekly(every: u32, days: &[Weekday], start: NaiveDate) -> Rule {
        Rule {
            unit: Unit::Week,
            every,
            weekdays: weekdays_to_mask(days),
            start,
            until: None,
        }
    }

    // December 2026: Mon 14, Tue 15, Wed 16, Thu 17, Sat 19, Mon 21.

    #[test]
    fn weekday_mask_round_trips() {
        let days = [Weekday::Mon, Weekday::Thu, Weekday::Sun];
        assert_eq!(weekdays_to_mask(&days), 1 | 8 | 64);
        assert_eq!(mask_to_weekdays(1 | 8 | 64), days);
    }

    #[test]
    fn every_two_days_counts_from_start() {
        let rule = Rule {
            unit: Unit::Day,
            every: 2,
            weekdays: 0,
            start: d(12, 14),
            until: None,
        };
        assert!(rule.is_scheduled(d(12, 14)));
        assert!(!rule.is_scheduled(d(12, 15)));
        assert_eq!(rule.next_after(d(12, 14)), Some(d(12, 16)));
        assert_eq!(rule.next_after(d(12, 15)), Some(d(12, 16)));
        assert_eq!(rule.first_on_or_after(d(12, 1)), Some(d(12, 14)));
    }

    #[test]
    fn twice_a_week_on_mon_and_thu() {
        let rule = weekly(1, &[Weekday::Mon, Weekday::Thu], d(12, 14));
        assert_eq!(rule.next_after(d(12, 14)), Some(d(12, 17)));
        assert_eq!(rule.next_after(d(12, 16)), Some(d(12, 17)));
        assert_eq!(rule.next_after(d(12, 17)), Some(d(12, 21)));
    }

    #[test]
    fn every_other_saturday_is_anchored_to_the_start_week() {
        // Starting Wednesday the 16th: that week's Saturday (19th) counts,
        // the next week's (26th) does not.
        let rule = weekly(2, &[Weekday::Sat], d(12, 16));
        assert_eq!(rule.first_on_or_after(d(12, 16)), Some(d(12, 19)));
        assert_eq!(
            rule.next_after(d(12, 19)),
            Some(NaiveDate::from_ymd_opt(2027, 1, 2).unwrap())
        );
    }

    #[test]
    fn the_series_stops_at_its_end_date() {
        let rule = Rule {
            until: Some(d(12, 20)),
            ..weekly(1, &[Weekday::Mon, Weekday::Thu], d(12, 14))
        };
        assert_eq!(rule.next_after(d(12, 14)), Some(d(12, 17)));
        assert_eq!(rule.next_after(d(12, 17)), None);
    }

    #[test]
    fn large_intervals_still_find_the_next_date() {
        let rule = weekly(MAX_EVERY, &[Weekday::Sun], d(12, 14));
        let first = rule.first_on_or_after(d(12, 14)).unwrap();
        assert_eq!(first, d(12, 20));
        assert_eq!(rule.next_after(first), Some(first + Days::new(7 * 99)));
    }
}
