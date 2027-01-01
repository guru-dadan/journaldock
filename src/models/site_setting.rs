use laravel::model::model;
use laravel::time::Timestamp;

use crate::models::Locale;

/// The settings of this installation, in a table with a single row.
#[model]
pub struct SiteSetting {
    pub id: u64,
    pub locale: Locale,
    /// When the first administrator was created. From then on, the setup is closed.
    pub setup_completed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl SiteSetting {
    pub const ID: u64 = 1;

    pub async fn current() -> laravel::Result<Self> {
        Self::find_or_fail(Self::ID).await
    }
}
