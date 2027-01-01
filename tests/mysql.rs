//! Checks that the framework features JournalDock relies on work on its supported MySQL.

use laravel::db;
use laravel::queue::{Queueable, job};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel::workflow::{Run, workflow};

fn on_database_drivers() -> Application {
    app::testing::configure()
        .with_env("QUEUE_CONNECTION", "database")
        .with_env("SESSION_DRIVER", "database")
        .with_env("CACHE_STORE", "database")
        .create()
}

fn on_saved_data() -> Application {
    app::configure().for_testing(env!("CARGO_MANIFEST_DIR")).create()
}

#[derive(Queueable)]
struct Noop {
    number: i64,
}

#[job]
impl Noop {
    async fn handle(self) -> laravel::Result<()> {
        tracing::debug!(number = self.number, "handled");
        Ok(())
    }
}

#[derive(Queueable)]
struct Reminder {}

#[workflow]
impl Reminder {
    async fn handle(self, run: &Run) -> laravel::Result<()> {
        run.sleep(3.days()).await?;
        run.step("remind", async { Ok::<_, laravel::Error>(()) }).await?;

        Ok(())
    }
}

#[laravel::test]
async fn mysql_is_a_supported_version(_app: Application) -> laravel::Result<()> {
    let version = db::query!("SELECT VERSION()")
        .scalar::<String>()
        .await?
        .unwrap_or_default();
    let mut parts = version.split('.').map(|part| part.parse::<u32>().unwrap_or(0));
    let found = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));

    assert!(found >= (9, 7), "MySQL {version}");
    assert!(!version.contains("MariaDB"), "{version}");

    Ok(())
}

#[laravel::test(app = on_database_drivers)]
async fn sessions_are_saved(app: Application) -> laravel::Result<()> {
    app.get("/").await.assert_ok();

    assert_eq!(db::table("sessions").count().await?, 1);

    Ok(())
}

#[laravel::test(app = on_database_drivers)]
async fn queued_jobs_are_saved_and_run(app: Application) -> laravel::Result<()> {
    Noop { number: 1 }.dispatch().await?;
    assert_eq!(db::table("jobs").count().await?, 1);

    app.command("queue:work --stop-when-empty").await.assert_successful();

    assert_eq!(db::table("jobs").count().await?, 0);
    assert_eq!(db::table("failed_jobs").count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_workflow_waits_for_its_deadline(app: Application) {
    let run = app.workflow(Reminder {}).await;
    run.assert_sleeping();

    app.travel(3.days());
    run.advance().await;

    run.assert_step_ran("remind");
    run.assert_completed();
}

// MySQL's full-text index only sees committed rows, so this test doesn't run in a transaction...
#[laravel::test(app = on_saved_data)]
async fn full_text_search_finds_saved_rows(_app: Application) -> laravel::Result<()> {
    db::query!("DROP TABLE IF EXISTS full_text_checks").statement().await?;
    db::query!("CREATE TABLE full_text_checks (id INT PRIMARY KEY, title TEXT, FULLTEXT (title))")
        .statement()
        .await?;
    db::query!("INSERT INTO full_text_checks VALUES (1, 'Pembelajaran bahasa daerah'), (2, 'Kimia organik')")
        .insert()
        .await?;

    let found = db::table("full_text_checks")
        .filter(db::search(["title"], "bahasa C++"))
        .count()
        .await;
    db::query!("DROP TABLE full_text_checks").statement().await?;

    assert_eq!(found?, 1);

    Ok(())
}

// Two requests only compete when each has its own connection, so this test saves its data...
#[laravel::test(app = on_saved_data)]
async fn only_one_of_two_setups_succeeds(app: Application) -> laravel::Result<()> {
    use app::actions::setup::create_admin;
    use app::models::{Locale, SiteSetting, User};

    app.command("migrate --force").await.assert_successful();

    let password = laravel::hash::Password::from("rahasia-sekali");
    let results = tokio::join!(
        create_admin("Satu", "satu@example.com", &password, Locale::En),
        create_admin("Dua", "dua@example.com", &password, Locale::En),
    );

    let emails = ["satu@example.com", "dua@example.com"];
    let saved = User::query().filter(User::email.is_in(emails)).count().await;
    User::query().filter(User::email.is_in(emails)).delete().await?;
    let mut settings = SiteSetting::current().await?;
    laravel::model::update!(settings {
        setup_completed_at: None::<laravel::time::Timestamp>
    })
    .await?;

    let created = [results.0?, results.1?].into_iter().flatten().count();
    assert_eq!((created, saved?), (1, 1));

    Ok(())
}
