use app::models::{Locale, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

async fn user() -> laravel::Result<User> {
    create!(User::factory() { password: "rahasia-lama" }).await
}

#[laravel::test]
async fn users_sign_in_and_out(app: Application) -> laravel::Result<()> {
    let user = user().await?;
    app.get("/dashboard").await.assert_redirect_to("/login");

    let signed_in = app
        .post("/login")
        .form([
            ("email", user.email.to_uppercase().as_str()),
            ("password", "rahasia-lama"),
        ])
        .await;
    signed_in
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);
    app.get("/login")
        .with_cookies_from(&signed_in)
        .await
        .assert_redirect_to("/dashboard");

    app.post("/logout").with_cookies_from(&signed_in).await.assert_guest();

    Ok(())
}

#[laravel::test]
async fn wrong_passwords_are_refused_and_limited(app: Application) -> laravel::Result<()> {
    let user = user().await?;
    let form = [("email", user.email.as_str()), ("password", "salah-sekali")];

    for _ in 0..5 {
        app.post("/login")
            .header("accept-language", "id-ID,id;q=0.9")
            .form(form)
            .await
            .assert_guest()
            .assert_invalid_messages(&[("email", "Email atau kata sandi salah.")]);
    }
    app.post("/login")
        .header("accept-language", "id")
        .form(form)
        .await
        .assert_invalid_messages(&[("email", "Terlalu banyak percobaan.")]);

    // Even the right password has to wait now...
    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "rahasia-lama")])
        .await
        .assert_guest();

    Ok(())
}

/// The link that the command prints.
async fn link(app: &Application, email: &str) -> String {
    let output = app.command_args(["password:link", email]).await;
    output.assert_successful();

    output.output().trim().to_owned()
}

#[laravel::test]
async fn a_link_changes_a_password_once(app: Application) -> laravel::Result<()> {
    let user = user().await?;
    let link = link(&app, &user.email).await;

    let opened = app.get(&link).await;
    opened.assert_redirect_to("/password");
    app.get("/password")
        .with_cookies_from(&opened)
        .await
        .assert_inertia()
        .component("Auth/ResetPassword")
        .equals("email", &user.email);

    let form = [("password", "rahasia-baru"), ("password_confirmation", "rahasia-baru")];
    app.put("/password")
        .with_cookies_from(&opened)
        .form([("password", "pendek"), ("password_confirmation", "pendek")])
        .await
        .assert_invalid(&["password"]);
    app.put("/password")
        .with_cookies_from(&opened)
        .form(form)
        .await
        .assert_redirect_to("/login");

    app.put("/password")
        .with_cookies_from(&opened)
        .form(form)
        .await
        .assert_forbidden();
    app.get(&link).await.assert_forbidden();
    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "rahasia-lama")])
        .await
        .assert_guest();
    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "rahasia-baru")])
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_new_password_ends_the_sessions_of_that_user(app: Application) -> laravel::Result<()> {
    let user = user().await?;
    let sign_in = [
        ("email", user.email.as_str()),
        ("password", "rahasia-lama"),
        ("remember", "true"),
    ];
    let elsewhere = app.post("/login").form(sign_in).await;
    let here = app.post("/login").form(sign_in).await;

    let link = link(&app, &user.email).await;
    let opened = app.get(&link).with_cookies_from(&here).await;
    let changed = app
        .put("/password")
        .with_cookies_from(&opened)
        .form([("password", "rahasia-baru"), ("password_confirmation", "rahasia-baru")])
        .await;
    changed.assert_redirect_to("/login").assert_guest();
    app.get("/login")
        .with_cookies_from(&changed)
        .await
        .assert_inertia()
        .component("Auth/Login")
        .equals("status", "The password has been changed. Sign in with it.");

    app.get("/dashboard")
        .with_cookies_from(&elsewhere)
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn password_links_expire_and_cannot_be_guessed(app: Application) -> laravel::Result<()> {
    let user = user().await?;
    let link = link(&app, &user.email).await;

    app.get("/password").await.assert_forbidden();
    app.get("/password/link/tebakan").await.assert_forbidden();
    app.get(link.replace("/password/link/", "/password/link/x"))
        .await
        .assert_forbidden();
    app.travel(31.minutes());
    app.get(&link).await.assert_forbidden();

    app.command("password:link nobody@example.com")
        .await
        .assert_exit_code(3)
        .assert_output_missing("http");

    Ok(())
}

#[laravel::test]
async fn pages_use_the_language_of_the_visitor(app: Application) -> laravel::Result<()> {
    for (header, locale) in [
        ("id-ID,en;q=0.5", "id"),
        ("en-US,id;q=0.5", "en"),
        ("fr,id;q=0.5", "id"),
        ("fr", "en"),
    ] {
        app.get("/login")
            .header("accept-language", header)
            .await
            .assert_inertia()
            .equals("locale", locale);
    }

    let user = create!(User::factory() { locale: Locale::Id }).await?;
    app.get("/dashboard")
        .header("accept-language", "en")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("locale", "id")
        .equals("userName", &user.name)
        .missing("user")
        .missing("email");

    Ok(())
}
