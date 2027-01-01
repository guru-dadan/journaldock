use laravel::prelude::*;
use serde::{Deserialize, Serialize};

/// A language that the interface is available in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Locale {
    En,
    Id,
}

impl Locale {
    pub const ALL: [Self; 2] = [Self::En, Self::Id];

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Id => "id",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|locale| locale.code() == code)
    }
}
