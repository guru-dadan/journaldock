use laravel::prelude::*;
use laravel::view::View;

use crate::models::{Journal, SiteSetting};

pub async fn show() -> laravel::Result<View> {
    if SiteSetting::current().await?.setup_completed_at.is_none() {
        return Ok(view("public.not-set-up", ()));
    }

    let journals = Journal::query()
        .order_by(Journal::name)
        .order_by(Journal::id)
        .get()
        .await?;

    Ok(view("public.home", data! { journals }))
}
