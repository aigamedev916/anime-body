use crate::Item;
use std::fmt;

/// Reason for a failure. `to_string()` gives an English description
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Error {
    /// The data file cannot be read (a different file, truncated, or another version)
    Data(String),
    /// Unknown item name
    UnknownItem(String),
    /// A value out of range. `by` lists the other items that narrow the range, with their values. `min` to `max` can be used as is, without changing the `by` items
    OutOfRange { item: &'static Item, value: f64, min: f64, max: f64, by: Vec<(&'static Item, f64)> },
    /// Scaling all girths together would take some item out of range
    Factor { value: f64, min: f64, max: f64 },
    /// The body could not be fitted to the given girths (should not happen within range)
    NotReached,
}

impl Error {
    /// Number returned by the C entry points
    pub fn code(&self) -> i32 {
        match self {
            Error::Data(_) => 1,
            Error::UnknownItem(_) => 2,
            Error::OutOfRange { .. } | Error::Factor { .. } => 3,
            Error::NotReached => 4,
        }
    }
}

/// Rounds a range inward to units of 0.001, so that the written numbers can be used as they are
pub(crate) fn inward((min, max): (f64, f64)) -> (f64, f64) {
    ((min * 1000.0 - 1e-6).ceil() / 1000.0, (max * 1000.0 + 1e-6).floor() / 1000.0)
}

fn round(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

impl std::error::Error for Error {}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let unit = |i: &Item| i.unit();
        match self {
            Error::Data(why) => write!(f, "Cannot read the data file: {why}"),
            Error::UnknownItem(name) => {
                let known: Vec<&str> = crate::ITEMS.iter().map(|i| i.name).collect();
                write!(f, "There is no item named \"{name}\". The items are {}", known.join(", "))
            }
            Error::OutOfRange { item, value, min, max, by } => {
                let kind = if item.whole() { "a whole number " } else { "" };
                write!(f, "{} ({}) must be {kind}between {min} and {max}{}", item.name, item.label, unit(item))?;
                for (i, (other, value)) in by.iter().enumerate() {
                    let lead = if i == 0 { " when " } else { " and " };
                    write!(f, "{lead}{} ({}) is {}{}", other.name, other.label, round(*value), unit(other))?;
                }
                let now = if by.is_empty() { "the value given is" } else { "it is now" };
                write!(f, " ({now} {}{})", round(*value), unit(item))
            }
            Error::Factor { value, min, max } => {
                write!(f, "The factor for all girths must be between {min} and {max} from the current values (the value given is {value})")
            }
            Error::NotReached => write!(f, "Could not build a body with the given girths"),
        }
    }
}
