mod data;

use std::{fmt, str::FromStr};

use chrono::{DateTime, Days, FixedOffset, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::{Error, Result};

use self::data::YEARS;

struct Year {
    bs: i32,
    baisakh_one: NaiveDate,
    month_lengths: [u8; 12],
}

impl Year {
    const fn new(bs: i32, (year, month, day): (i32, u32, u32), month_lengths: [u8; 12]) -> Self {
        Self {
            bs,
            baisakh_one: NaiveDate::from_ymd_opt(year, month, day).expect("valid calendar anchor"),
            month_lengths,
        }
    }

    fn last_ad(&self) -> NaiveDate {
        let length = self
            .month_lengths
            .iter()
            .map(|&days| u64::from(days))
            .sum::<u64>();
        self.baisakh_one + Days::new(length - 1)
    }

    fn contains_day(&self, month: u32, day: u32) -> bool {
        (1..=12).contains(&month)
            && day > 0
            && day <= u32::from(self.month_lengths[(month - 1) as usize])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BusinessDate(NaiveDate);

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Calendar {
    Bs,
    Ad,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct CalendarDates {
    pub ad: String,
    pub bs: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BsDate {
    year: i32,
    month: u32,
    day: u32,
}

impl BusinessDate {
    pub fn parse(calendar: Calendar, value: &str) -> Result<Self> {
        let (year, month, day) = parts(value)?;
        match calendar {
            Calendar::Ad => {
                let date = NaiveDate::from_ymd_opt(year, month, day)
                    .ok_or(Error::InvalidInput("Invalid Gregorian date."))?;
                let business = Self(date);
                business.bs()?;
                Ok(business)
            }
            Calendar::Bs => {
                let year = YEARS
                    .iter()
                    .find(|entry| entry.bs == year)
                    .ok_or(Error::DateOutOfRange)?;
                if !year.contains_day(month, day) {
                    return Err(Error::InvalidInput(
                        "That day does not exist in the selected BS month. Check the year, month and day.",
                    ));
                }
                let earlier_months = year.month_lengths[..(month - 1) as usize]
                    .iter()
                    .map(|&days| u64::from(days))
                    .sum::<u64>();
                Ok(Self(
                    year.baisakh_one + Days::new(earlier_months + u64::from(day - 1)),
                ))
            }
        }
    }

    pub fn calendars(self) -> CalendarDates {
        let BsDate { year, month, day } = self.bs().expect("validated business date");
        CalendarDates {
            ad: self.to_string(),
            bs: format!("{year:04}-{month:02}-{day:02}"),
        }
    }

    pub fn validate_posting(self, now: DateTime<Utc>, allow_backdate: bool) -> Result<()> {
        let today = nepal_today(now);
        if self.0 > today {
            return Err(Error::FutureDate);
        }
        if self.0 < today && !allow_backdate {
            return Err(Error::BackdateConfirmation);
        }
        Ok(())
    }

    pub(crate) fn fiscal_start_year(self, start_month: u32, start_day: u32) -> Result<i32> {
        let date = self.bs().expect("validated business date");
        let start_year = date.year - i32::from((date.month, date.day) < (start_month, start_day));
        if YEARS
            .iter()
            .find(|year| year.bs == start_year)
            .is_some_and(|year| !year.contains_day(start_month, start_day))
        {
            return Err(Error::FiscalBoundaryUnavailable {
                year: start_year,
                month: start_month,
                day: start_day,
            });
        }
        Ok(start_year)
    }

    pub(crate) fn fiscal_period(
        year: u32,
        month: u32,
        day: u32,
        through: Option<Self>,
    ) -> Result<(Self, Self)> {
        let boundary = |year| {
            Self::parse(Calendar::Bs, &format!("{year:04}-{month:02}-{day:02}")).map_err(|error| {
                match error {
                    Error::InvalidInput(_) => Error::FiscalBoundaryUnavailable { year, month, day },
                    other => other,
                }
            })
        };
        let year = i32::try_from(year).map_err(|_| Error::DateOutOfRange)?;
        let start = boundary(year)?;
        let end = match through {
            Some(through) if through.fiscal_start_year(month, day)? == year => through,
            Some(_) => {
                return Err(Error::InvalidInput(
                    "The end date is outside the selected fiscal year.",
                ));
            }
            None => {
                let next = boundary(year.checked_add(1).ok_or(Error::DateOutOfRange)?)?;
                Self(next.0 - Days::new(1))
            }
        };
        Ok((start, end))
    }

    fn bs(self) -> Result<BsDate> {
        let year = YEARS
            .iter()
            .rev()
            .find(|year| self.0 >= year.baisakh_one)
            .ok_or(Error::DateOutOfRange)?;
        let mut remaining = self.0.signed_duration_since(year.baisakh_one).num_days();
        for (month, &days) in year.month_lengths.iter().enumerate() {
            if remaining < i64::from(days) {
                return Ok(BsDate {
                    year: year.bs,
                    month: month as u32 + 1,
                    day: remaining as u32 + 1,
                });
            }
            remaining -= i64::from(days);
        }
        Err(Error::DateOutOfRange)
    }
}

pub fn nepal_today(now: DateTime<Utc>) -> NaiveDate {
    now.with_timezone(&FixedOffset::east_opt(5 * 3600 + 45 * 60).expect("valid Nepal offset"))
        .date_naive()
}

pub(crate) fn valid_fiscal_boundary(month: u32, day: u32) -> bool {
    YEARS.iter().all(|year| year.contains_day(month, day))
}

pub(crate) fn valid_saved_fiscal_boundary(month: u32, day: u32) -> bool {
    // Adding published years can narrow the set of recurring days. Saved policies
    // remain readable and issuance separately checks the applicable fiscal year.
    YEARS.iter().any(|year| year.contains_day(month, day))
}

pub fn supported_dates() -> (CalendarDates, CalendarDates) {
    (
        BusinessDate(YEARS.first().expect("calendar start").baisakh_one).calendars(),
        BusinessDate(YEARS.last().expect("calendar end").last_ad()).calendars(),
    )
}

fn parts(value: &str) -> Result<(i32, u32, u32)> {
    let invalid = Error::InvalidInput("Use a date in YYYY-MM-DD format.");
    let bytes = value.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes[..4]
            .iter()
            .chain(&bytes[5..7])
            .chain(&bytes[8..])
            .all(u8::is_ascii_digit)
    {
        return Err(invalid);
    }
    let year = value[..4].parse().expect("four ASCII digits");
    let month = value[5..7].parse().expect("two ASCII digits");
    let day = value[8..].parse().expect("two ASCII digits");
    if year == 0 || !(1..=12).contains(&month) || day == 0 {
        return Err(Error::InvalidInput("Invalid year, month or day."));
    }
    Ok((year, month, day))
}

impl FromStr for BusinessDate {
    type Err = Error;
    fn from_str(value: &str) -> Result<Self> {
        Self::parse(Calendar::Ad, value)
    }
}

impl fmt::Display for BusinessDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.format("%Y-%m-%d").fmt(f)
    }
}

impl<'de> Deserialize<'de> for BusinessDate {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

impl Serialize for BusinessDate {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ac02_every_bs_day_and_month_boundary_maps_to_its_anchored_ad_day() {
        for years in YEARS.windows(2) {
            let [left, right] = years else { unreachable!() };
            assert_eq!(right.bs, left.bs + 1);
            assert_eq!(right.baisakh_one, left.last_ad().succ_opt().unwrap());
        }
        for year in YEARS {
            let mut expected = year.baisakh_one;
            for (index, &length) in year.month_lengths.iter().enumerate() {
                assert!((29..=32).contains(&length));
                let month = index + 1;
                for day in 1..=length {
                    let bs = format!("{}-{month:02}-{day:02}", year.bs);
                    let date = BusinessDate::parse(Calendar::Bs, &bs).unwrap();
                    assert_eq!(date.to_string(), expected.to_string());
                    assert_eq!(
                        BusinessDate::parse(Calendar::Ad, &expected.to_string())
                            .unwrap()
                            .calendars()
                            .bs,
                        bs
                    );
                    expected = expected.succ_opt().unwrap();
                }
                let invalid_day = format!("{}-{month:02}-{:02}", year.bs, length + 1);
                assert!(
                    matches!(
                        BusinessDate::parse(Calendar::Bs, &invalid_day),
                        Err(Error::InvalidInput(_))
                    ),
                    "{invalid_day}"
                );
            }
        }
    }

    #[test]
    fn ac02_fiscal_transitions_for_all_supported_years() {
        for year in YEARS {
            for (month, day) in [(4, 1), (7, 29), (12, 30), (1, 1)] {
                let bs = format!("{}-{month:02}-{day:02}", year.bs);
                let start = BusinessDate::parse(Calendar::Bs, &bs).unwrap();
                assert_eq!(start.fiscal_start_year(month, day).unwrap(), year.bs);
                let previous = BusinessDate(start.0.pred_opt().unwrap());
                if previous.0 >= YEARS[0].baisakh_one {
                    assert_eq!(previous.fiscal_start_year(month, day).unwrap(), year.bs - 1);
                }
            }
        }
    }
}
