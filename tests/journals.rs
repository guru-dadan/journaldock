use app::models::{Journal, JournalRole, Locale, Role, SiteSetting, User};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

const JOURNAL: [(&str, &str); 5] = [
    ("name", "Jurnal Pendidikan"),
    ("slug", "jurnal-pendidikan"),
    ("primary_locale", "id"),
    ("issn_print", "2434-561x"),
    ("issn_online", ""),
];

async fn admin() -> laravel::Result<User> {
    User::factory().admin().create().await
}

async fn member(journal: &Journal, role: Role) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    create!(JournalRole {
        journal: journal,
        user: &user,
        role: role
    })
    .await?;

    Ok(user)
}

#[laravel::test]
async fn an_administrator_creates_a_journal(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    app.get("/dashboard/journals/create")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Journals/Create")
        .equals("first", true)
        .equals("address", "http://localhost/j/");

    app.post("/dashboard/journals")
        .acting_as(&admin)
        .form(JOURNAL)
        .await
        .assert_redirect_to("/dashboard/journals/jurnal-pendidikan");

    let journal = Journal::query().first().await?.expect("a journal");
    assert_eq!(journal.name, "Jurnal Pendidikan");
    assert_eq!(journal.primary_locale, Locale::Id);
    assert_eq!(journal.issn_print.as_deref(), Some("2434-561X"));
    assert_eq!(journal.issn_online, None);
    app.assert_database_has(
        "journal_roles",
        json!({ "journal_id": journal.id, "user_id": admin.id, "role": "manager" }),
    )
    .await;

    app.get("/dashboard/journals/jurnal-pendidikan")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Journals/Show")
        .equals("name", "Jurnal Pendidikan");

    Ok(())
}

#[laravel::test]
async fn journals_are_validated(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    create!(Journal::factory() { slug: "dipakai" }).await?;

    app.post("/dashboard/journals")
        .acting_as(&admin)
        .form([
            ("slug", "salah alamat"),
            ("issn_print", "2049-3631"),
            ("issn_online", "abc"),
        ])
        .await
        .assert_invalid(&["name", "slug", "primary_locale", "issn_print", "issn_online"]);
    app.post("/dashboard/journals")
        .acting_as(&admin)
        .form([("name", "Dua"), ("slug", "DIPAKAI"), ("primary_locale", "en")])
        .await
        .assert_invalid(&["slug"])
        .assert_valid(&["name", "primary_locale"]);

    assert_eq!(Journal::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn only_administrators_create_journals(app: Application) -> laravel::Result<()> {
    app.get("/dashboard/journals/create").await.assert_redirect_to("/login");
    app.post("/dashboard/journals")
        .form(JOURNAL)
        .await
        .assert_redirect_to("/login");

    let journal = Journal::factory().create().await?;
    let manager = member(&journal, Role::Manager).await?;
    app.get("/dashboard/journals/create")
        .acting_as(&manager)
        .await
        .assert_forbidden();
    app.post("/dashboard/journals")
        .acting_as(&manager)
        .form(JOURNAL)
        .await
        .assert_forbidden();

    assert_eq!(Journal::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn members_only_see_their_own_journals(app: Application) -> laravel::Result<()> {
    let mine = create!(Journal::factory() { name: "Milik Saya", slug: "milik-saya" }).await?;
    let other = create!(Journal::factory() { name: "Milik Lain", slug: "milik-lain" }).await?;
    let user = member(&mine, Role::Author).await?;
    member(&other, Role::Manager).await?;

    app.get("/dashboard/journals/milik-saya")
        .await
        .assert_redirect_to("/login");
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_dont_see("Milik Lain")
        .assert_inertia()
        .component("Dashboard")
        .has_count("journals", 1)
        .equals("journals.0.slug", "milik-saya")
        .equals("canCreate", false);
    app.get("/dashboard/journals/milik-saya")
        .acting_as(&user)
        .await
        .assert_ok();

    // Another journal looks the same as one that does not exist...
    for slug in ["milik-lain", "tidak-ada"] {
        app.get(format!("/dashboard/journals/{slug}"))
            .acting_as(&user)
            .await
            .assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn public_pages_are_complete_without_javascript(app: Application) -> laravel::Result<()> {
    let mut settings = SiteSetting::current().await?;
    update!(settings {
        setup_completed_at: laravel::now()
    })
    .await?;
    create!(Journal::factory() {
        name: "Ilmu <script>alert(1)</script> & Seni",
        slug: "ilmu",
        issn_online: "2049-3630",
    })
    .await?;

    for path in ["/", "/j/ilmu"] {
        let page = app.get(path).header("accept-language", "id").await;
        page.assert_ok()
            .assert_see("Ilmu <script>alert(1)</script> & Seni")
            .assert_dont_see_html("<script>alert(1)")
            .assert_see_html("<html lang=\"id\">");

        // Everything has to load from this installation, because it may have no internet...
        let html = page.text();
        for address in html.split("://").skip(1) {
            assert!(address.starts_with("localhost"), "{path}: {address:.60}");
        }
    }
    app.get("/j/ilmu").await.assert_see("2049-3630");
    app.get("/j/tidak-ada").await.assert_not_found();

    Ok(())
}
