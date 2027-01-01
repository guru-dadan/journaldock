use app::http::handlers::setup::access;
use app::models::{Locale, SiteSetting, User};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel::url;

const ADMIN: [(&str, &str); 4] = [
    ("name", "Siti Aminah"),
    ("email", "Siti@Example.com"),
    ("password", "rahasia-sekali"),
    ("password_confirmation", "rahasia-sekali"),
];

fn allowed() -> serde_json::Value {
    json!({ "setup_allowed": true })
}

#[laravel::test]
async fn the_setup_makes_the_first_administrator(app: Application) -> laravel::Result<()> {
    let link = url::temporary_signed_route(access::show, 30.minutes(), ())?;
    let opened = app.get(&link).await;
    opened.assert_redirect_to("/setup");

    app.get("/setup")
        .with_cookies_from(&opened)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Setup/Language");

    let chosen = app
        .put("/setup")
        .with_cookies_from(&opened)
        .form([("locale", "id")])
        .await;
    chosen.assert_redirect_to("/setup/admin");

    app.get("/setup/admin")
        .with_cookies_from(&opened)
        .await
        .assert_inertia()
        .component("Setup/Admin")
        .equals("locale", "id");

    let created = app.post("/setup/admin").with_cookies_from(&opened).form(ADMIN).await;
    let admin = User::query().first().await?.expect("an administrator");
    created
        .assert_redirect_to("/dashboard/journals/create")
        .assert_authenticated_as(&admin);

    assert!(admin.is_admin);
    assert_eq!(admin.email, "siti@example.com");
    assert_eq!(admin.locale, Some(Locale::Id));
    let settings = SiteSetting::current().await?;
    assert_eq!(settings.locale, Locale::Id);
    assert!(settings.setup_completed_at.is_some());

    // The setup is closed from now on, also for the person who did it...
    app.get(&link).await.assert_not_found();
    for path in ["/setup", "/setup/admin"] {
        app.get(path).with_session(allowed()).await.assert_not_found();
    }
    app.post("/setup/admin")
        .with_session(allowed())
        .form(ADMIN)
        .await
        .assert_not_found();
    assert_eq!(User::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn the_setup_needs_the_link(app: Application) -> laravel::Result<()> {
    app.get("/setup").await.assert_forbidden();
    app.get("/setup/admin").await.assert_forbidden();
    app.put("/setup").form([("locale", "id")]).await.assert_forbidden();
    app.post("/setup/admin").form(ADMIN).await.assert_forbidden();
    app.get("/setup/open").await.assert_forbidden();

    let link = url::temporary_signed_route(access::show, 30.minutes(), ())?;
    app.get(format!("{link}0")).await.assert_forbidden();
    app.travel(31.minutes());
    app.get(&link).await.assert_forbidden();

    assert_eq!(User::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_administrator_is_validated(app: Application) -> laravel::Result<()> {
    app.post("/setup/admin")
        .with_session(allowed())
        .form([("email", "salah"), ("password", "pendek")])
        .await
        .assert_invalid(&["name", "email", "password"]);
    app.put("/setup")
        .with_session(allowed())
        .form([("locale", "fr")])
        .await
        .assert_invalid(&["locale"]);

    assert_eq!(User::query().count().await?, 0);
    assert!(SiteSetting::current().await?.setup_completed_at.is_none());

    Ok(())
}

#[laravel::test]
async fn the_launcher_gets_a_link_only_before_the_setup(app: Application) -> laravel::Result<()> {
    app.command("setup:link")
        .await
        .assert_successful()
        .assert_output_contains("/setup/open?");
    app.get("/")
        .await
        .assert_ok()
        .assert_see("JournalDock is not set up yet");

    let mut settings = SiteSetting::current().await?;
    laravel::model::update!(settings {
        setup_completed_at: laravel::now()
    })
    .await?;

    app.command("setup:link").await.assert_successful().assert_no_output();

    Ok(())
}
