use std::cmp::Ordering;
use std::fmt::{self, Display, Formatter};

use chrono::{Datelike, NaiveDate};
use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A span of time with an optional start and end, such as `2021-03–Present`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Period {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<DatePoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<DatePoint>,
}

impl Period {
    /// A period with both ends. Fails when the start is after the end or the
    /// start is `Present`.
    pub fn new(start: DatePoint, end: DatePoint) -> Result<Self, PeriodError> {
        Self::partial(Some(start), Some(end))
    }

    /// A period where either end may be missing, but not both. Fails under the
    /// same rules as [`Period::new`].
    pub fn partial(start: Option<DatePoint>, end: Option<DatePoint>) -> Result<Self, PeriodError> {
        let period = Self { start, end };
        if period.is_valid() {
            Ok(period)
        } else {
            Err(PeriodError)
        }
    }

    /// Whether the period has at least one end, does not start at `Present`,
    /// and does not start after it ends.
    pub fn is_valid(&self) -> bool {
        if self.start == Some(DatePoint::Present) || (self.start.is_none() && self.end.is_none()) {
            return false;
        }
        match (&self.start, &self.end) {
            (Some(start), Some(end)) => {
                end == &DatePoint::Present || start.sort_key() <= end.last_key()
            }
            _ => true,
        }
    }
}

impl Display for Period {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        if let Some(start) = &self.start {
            write!(formatter, "{start}")?;
        }
        formatter.write_str("–")?;
        if let Some(end) = &self.end {
            write!(formatter, "{end}")?;
        }
        Ok(())
    }
}

/// Returned when a [`Period`] breaks the rules in [`Period::is_valid`].
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "invalid period: provide at least one date, use Present only as the end, and do not start after the end"
)]
pub struct PeriodError;

/// A point in time at the precision the author wrote: a year, a month, a
/// day, or `Present` for an ongoing period.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DatePoint {
    Year(i32),
    YearMonth(i32, u8),
    Full(NaiveDate),
    Present,
}

impl DatePoint {
    /// A year and month, or `None` when `month` is not 1 to 12.
    pub fn year_month(year: i32, month: u8) -> Option<Self> {
        (1..=12)
            .contains(&month)
            .then_some(Self::YearMonth(year, month))
    }

    /// Parse a date point from text: a year, `YYYY-MM`, `YYYY-MM-DD`, or
    /// `Present` (case-insensitive). Shared by deserialization and pack
    /// validation of `date`-typed open fields.
    pub fn parse(text: &str) -> Option<Self> {
        if text.eq_ignore_ascii_case("present") {
            return Some(Self::Present);
        }
        if let Ok(year) = text.parse::<i32>() {
            return Some(Self::Year(year));
        }
        if let Ok(date) = NaiveDate::parse_from_str(text, "%Y-%m-%d") {
            return Some(Self::Full(date));
        }
        if let Some((year, month)) = text.split_once('-')
            && let (Ok(year), Ok(month)) = (year.parse(), month.parse())
        {
            return Self::year_month(year, month);
        }
        None
    }

    /// How precise the point is: 1 for a year, 2 for a month, 3 for a day,
    /// and 0 for `Present`.
    pub fn granularity(&self) -> u8 {
        match self {
            Self::Year(_) => 1,
            Self::YearMonth(_, _) => 2,
            Self::Full(_) => 3,
            Self::Present => 0,
        }
    }

    fn last_key(&self) -> (i32, u32, u32) {
        match self {
            Self::Year(year) => (*year, 12, 31),
            Self::YearMonth(year, month) => (*year, u32::from(*month), 31),
            _ => self.sort_key(),
        }
    }

    fn sort_key(&self) -> (i32, u32, u32) {
        match self {
            Self::Year(year) => (*year, 1, 1),
            Self::YearMonth(year, month) => (*year, u32::from(*month), 1),
            Self::Full(date) => (date.year(), date.month(), date.day()),
            Self::Present => (i32::MAX, 12, 31),
        }
    }
}

impl Display for DatePoint {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Year(value) => write!(formatter, "{value}"),
            Self::YearMonth(year, month) => write!(formatter, "{year:04}-{month:02}"),
            Self::Full(value) => write!(formatter, "{value}"),
            Self::Present => formatter.write_str("Present"),
        }
    }
}

impl Serialize for DatePoint {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for DatePoint {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct DatePointVisitor;

        impl Visitor<'_> for DatePointVisitor {
            type Value = DatePoint;

            fn expecting(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
                formatter.write_str("a year, YYYY-MM, YYYY-MM-DD, or `present`")
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                i32::try_from(value).map(DatePoint::Year).map_err(E::custom)
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                i32::try_from(value).map(DatePoint::Year).map_err(E::custom)
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                DatePoint::parse(value)
                    .ok_or_else(|| E::custom(format!("invalid date point `{value}`")))
            }
        }
        deserializer.deserialize_any(DatePointVisitor)
    }
}

impl PartialOrd for DatePoint {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.sort_key().cmp(&other.sort_key()))
    }
}
