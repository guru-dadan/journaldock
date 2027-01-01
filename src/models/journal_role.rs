use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Journal, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Manager,
    Editor,
    SectionEditor,
    Reviewer,
    Copyeditor,
    Author,
}

/// A user's role in one journal. A user may have several roles in the same journal.
#[model]
pub struct JournalRole {
    pub id: u64,
    pub journal_id: u64,
    pub user_id: u64,
    pub role: Role,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub journal: BelongsTo<Journal>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
