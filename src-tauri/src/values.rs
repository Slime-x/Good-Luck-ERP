use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// Signed NPR in paisa. Use nonnegative() at boundaries that require unsigned amounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Money(i64);

/// Aggregate paisa across posted events. Individual amounts remain bounded by Money.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoneyTotal(i128);

impl MoneyTotal {
    pub const fn from_paisa(paisa: i128) -> Self {
        Self(paisa)
    }

    pub const fn paisa(self) -> i128 {
        self.0
    }
}

impl fmt::Display for MoneyTotal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        format_exact(f, self.0, 2)
    }
}

impl Serialize for MoneyTotal {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// Signed whole pairs. Stock quantities and stock movements can impose different sign rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pairs(i64);

/// Signed millionths of a material unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MaterialQuantity(i64);

/// Signed change across a material reporting window, in millionths of a unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterialQuantityTotal(i128);

impl MaterialQuantityTotal {
    pub(crate) fn difference(closing: MaterialQuantity, opening: MaterialQuantity) -> Self {
        Self(i128::from(closing.millionths()) - i128::from(opening.millionths()))
    }
}

impl fmt::Display for MaterialQuantityTotal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        format_exact(f, self.0, 6)
    }
}

impl Serialize for MaterialQuantityTotal {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

const MATERIAL_SCALE: i128 = 1_000_000;

impl Money {
    pub const fn from_paisa(paisa: i64) -> Self {
        Self(paisa)
    }

    pub const fn paisa(self) -> i64 {
        self.0
    }

    pub fn nonnegative(self) -> Result<Self> {
        require_nonnegative(self.0)?;
        Ok(self)
    }

    pub fn checked_add(self, other: Self) -> Result<Self> {
        self.0.checked_add(other.0).map(Self).ok_or(Error::Overflow)
    }

    pub fn checked_sub(self, other: Self) -> Result<Self> {
        self.0.checked_sub(other.0).map(Self).ok_or(Error::Overflow)
    }

    pub fn checked_times_pairs(self, pairs: Pairs) -> Result<Self> {
        self.0.checked_mul(pairs.0).map(Self).ok_or(Error::Overflow)
    }

    pub fn checked_times_material(self, quantity: MaterialQuantity) -> Result<Self> {
        nearest(i128::from(self.0) * i128::from(quantity.0), MATERIAL_SCALE).map(Self)
    }
}

impl Pairs {
    pub const fn from_pairs(pairs: i64) -> Self {
        Self(pairs)
    }

    pub const fn pairs(self) -> i64 {
        self.0
    }

    pub fn nonnegative(self) -> Result<Self> {
        require_nonnegative(self.0)?;
        Ok(self)
    }

    pub fn checked_add(self, other: Self) -> Result<Self> {
        self.0.checked_add(other.0).map(Self).ok_or(Error::Overflow)
    }

    pub fn checked_sub(self, other: Self) -> Result<Self> {
        self.0.checked_sub(other.0).map(Self).ok_or(Error::Overflow)
    }
}

impl MaterialQuantity {
    pub const fn from_millionths(millionths: i64) -> Self {
        Self(millionths)
    }

    pub const fn millionths(self) -> i64 {
        self.0
    }

    pub fn nonnegative(self) -> Result<Self> {
        require_nonnegative(self.0)?;
        Ok(self)
    }

    pub fn checked_add(self, other: Self) -> Result<Self> {
        self.0.checked_add(other.0).map(Self).ok_or(Error::Overflow)
    }

    pub fn checked_sub(self, other: Self) -> Result<Self> {
        self.0.checked_sub(other.0).map(Self).ok_or(Error::Overflow)
    }
}

/// D03 cumulative estimate before returns. Subtract the previous rounded total when recording a delta.
pub fn cumulative_estimated_margin(
    face: Money,
    cost: Option<Money>,
    cash: Money,
    waiver: Money,
) -> Result<Option<Money>> {
    face.nonnegative()?;
    cash.nonnegative()?;
    waiver.nonnegative()?;
    let cleared = cash.checked_add(waiver)?;
    if cleared > face {
        return Err(Error::InvalidInput(
            "Cash and waiver exceed the obligation.",
        ));
    }
    let Some(cost) = cost else { return Ok(None) };
    cost.nonnegative()?;
    if face.0 == 0 {
        return Money::from_paisa(0).checked_sub(cost).map(Some);
    }
    let face = i128::from(face.0);
    let numerator = i128::from(cash.0) * face - i128::from(cost.0) * i128::from(cleared.0);
    nearest(numerator, face).map(|paisa| Some(Money(paisa)))
}

fn nearest(numerator: i128, denominator: i128) -> Result<i64> {
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    let rounded = if remainder.abs() >= denominator / 2 + denominator % 2 {
        quotient + numerator.signum()
    } else {
        quotient
    };
    i64::try_from(rounded).map_err(|_| Error::Overflow)
}

fn require_nonnegative(value: i64) -> Result<()> {
    if value < 0 {
        return Err(Error::InvalidInput("The value must be zero or greater."));
    }
    Ok(())
}

fn parse_exact(value: &str, places: u32) -> Result<i64> {
    let invalid = || Error::InvalidInput("Use digits with the supported number of decimal places.");
    let negative = value.starts_with('-');
    let digits = value.strip_prefix('-').unwrap_or(value);
    let (whole, fraction) = match digits.split_once('.') {
        Some((whole, fraction)) if !fraction.is_empty() => (whole, fraction),
        Some(_) => return Err(invalid()),
        None => (digits, ""),
    };
    if whole.is_empty()
        || fraction.len() > places as usize
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|byte| byte.is_ascii_digit())
    {
        return Err(invalid());
    }
    let whole: u64 = whole.parse().map_err(|_| Error::Overflow)?;
    let fraction_places = fraction.len() as u32;
    let fraction: u32 = if fraction.is_empty() {
        0
    } else {
        fraction.parse().expect("at most six ASCII digits")
    };
    let magnitude = i128::from(whole) * 10_i128.pow(places)
        + i128::from(fraction) * 10_i128.pow(places - fraction_places);
    let signed = if negative { -magnitude } else { magnitude };
    i64::try_from(signed).map_err(|_| Error::Overflow)
}

fn format_exact(f: &mut fmt::Formatter<'_>, value: i128, places: u32) -> fmt::Result {
    let magnitude = value.unsigned_abs();
    if value < 0 {
        f.write_str("-")?;
    }
    let scale = 10_u128.pow(places);
    write!(f, "{}", magnitude / scale)?;
    if places > 0 {
        write!(f, ".{:0width$}", magnitude % scale, width = places as usize)?;
    }
    Ok(())
}

macro_rules! decimal_contract {
    ($kind:ident, $places:literal) => {
        impl FromStr for $kind {
            type Err = Error;
            fn from_str(value: &str) -> Result<Self> {
                parse_exact(value, $places).map(Self)
            }
        }

        impl fmt::Display for $kind {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                format_exact(f, i128::from(self.0), $places)
            }
        }

        impl<'de> Deserialize<'de> for $kind {
            fn deserialize<D: serde::Deserializer<'de>>(
                deserializer: D,
            ) -> std::result::Result<Self, D::Error> {
                String::deserialize(deserializer)?
                    .parse()
                    .map_err(serde::de::Error::custom)
            }
        }

        impl Serialize for $kind {
            fn serialize<S: serde::Serializer>(
                &self,
                serializer: S,
            ) -> std::result::Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }
    };
}

decimal_contract!(Money, 2);
decimal_contract!(Pairs, 0);
decimal_contract!(MaterialQuantity, 6);
