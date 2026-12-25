//! What a machine says of its chucks' jaws (`machine.axis.jaws`). Left out,
//! they are the Carvera Air's ([`Jaws::AIR`]); a chuck whose jaws are taken
//! off, or not told step by step, is said to have none, and is then one
//! cylinder as wide as it is typed to sweep.

use serde::{Serialize, Serializer};
use serde_json::Value;

use super::Jaws;

/// The word of a chuck that has none.
const NONE: &str = "none";

/// The jaws as they are typed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SaidJaws {
    None,
    Steps(Jaws),
}

impl SaidJaws {
    /// As a file or the page says it.
    pub(super) fn read(value: &Value) -> Result<SaidJaws, String> {
        if value.as_str() == Some(NONE) { Ok(SaidJaws::None) } else { Jaws::read(value).map(SaidJaws::Steps) }
    }

    /// The jaws of a machine that says `said` of them.
    pub(super) fn of(said: Option<SaidJaws>) -> Option<Jaws> {
        match said {
            None => Some(Jaws::AIR),
            Some(SaidJaws::None) => None,
            Some(SaidJaws::Steps(jaws)) => Some(jaws),
        }
    }
}

impl From<Jaws> for SaidJaws {
    fn from(jaws: Jaws) -> SaidJaws {
        SaidJaws::Steps(jaws)
    }
}

impl Serialize for SaidJaws {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            SaidJaws::None => NONE.serialize(to),
            SaidJaws::Steps(jaws) => jaws.serialize(to),
        }
    }
}
