use laravel::head::{self, Head};
use laravel::prelude::*;
use laravel::view::View;

use crate::models::Journal;

pub async fn show(journal: Journal) -> View {
    head::merge(Head::new().title(&journal.name));

    view("public.journal", data! { journal })
}
