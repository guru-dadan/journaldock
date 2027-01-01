use laravel::auth::policy;
use laravel::db::Builder;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{JournalRole, Locale, User};

#[model]
pub struct Journal {
    pub id: u64,
    pub name: String,
    /// The journal's public address, `/j/{slug}`. It never changes, because it gets published.
    pub slug: String,
    pub primary_locale: Locale,
    pub issn_print: Option<String>,
    pub issn_online: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub roles: HasMany<JournalRole>,
}

impl Journal {
    /// The journals whose dashboard the user may open.
    pub fn accessible_to(user: &User) -> Builder<Self> {
        let query = Self::query();

        if user.is_admin {
            query
        } else {
            query.has_where(Self::roles, JournalRole::user_id.eq(user.id))
        }
    }
}

pub struct JournalPolicy;

#[policy]
impl JournalPolicy {
    pub fn create(user: &User) -> bool {
        user.is_admin
    }
}

#[factory(Journal)]
pub struct JournalFactory;

impl JournalFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Journal> {
        create!(Journal {
            name: fake.sentence(),
            slug: fake.unique().slug(),
            primary_locale: Locale::En,
        })
    }
}
