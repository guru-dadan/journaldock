use std::path::PathBuf;
use std::slice;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{sleep, spawn};
use std::time::Duration;

use journaldock_launcher::config::{Config, Memory, Server};
use journaldock_launcher::language::{Language, fill};
use journaldock_launcher::paths::Paths;
use journaldock_launcher::supervisor::{self, Status};
use journaldock_launcher::update::{self, Direct, Site};
use journaldock_launcher::{
    Context, Error, Notice, Result, Step, backup, control, known, locked, moving, release, server,
};
use slint::{ComponentHandle, Weak};

slint::include_modules!();

/// What the panel is busy with, shared between the window and the threads that do the work.
#[derive(Default)]
struct Work {
    busy: AtomicBool,
    cancelled: AtomicBool,
    quitting: AtomicBool,
    /// Whether another version has taken the place of this one.
    replaced: AtomicBool,
}

#[derive(Clone)]
struct App {
    paths: Paths,
    language: Language,
    work: Arc<Work>,
    window: Weak<Panel>,
    tray: Weak<Tray>,
    last: Arc<Mutex<Option<Status>>>,
    /// The file to restore once the user confirms.
    backup: Arc<Mutex<Option<PathBuf>>>,
    /// The newest version, once that is known.
    offer: Arc<Mutex<Option<release::Offer>>>,
}

pub fn main() {
    let language = Language::from_locale(&sys_locale::get_locale().unwrap_or_default());

    if let Err(error) = open_panel(language) {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("JournalDock")
            .set_description(error.notice().translated(language))
            .show();
        std::process::exit(1);
    }
}

fn open_panel(language: Language) -> Result<()> {
    let paths = Paths::discover()?;
    supervisor::create_folders(&paths)?;
    let control = supervisor::panel_control_file(&paths);
    let lock = || supervisor::lock_file(&supervisor::panel_lock_file(&paths));
    let mut only = lock()?;
    // The panel from before an update needs a moment to close...
    let updated = std::env::args().any(|argument| argument == update::AFTER_ARGUMENT);
    let mut patience = if updated { 150 } else { 0 };
    while only.is_none() && patience > 0 {
        sleep(Duration::from_millis(100));
        only = lock()?;
        patience -= 1;
    }
    let Some(only) = only else {
        return control::ask(&control, "show");
    };

    let window = Panel::new().map_err(broken)?;
    let tray = Tray::new().map_err(broken)?;
    window
        .global::<Words>()
        .on_t(move |text| language.translate(&text).into());
    tray.global::<Words>()
        .on_t(move |text| language.translate(&text).into());
    window.set_version(env!("CARGO_PKG_VERSION").into());

    let app = App {
        paths,
        language,
        work: Arc::default(),
        window: window.as_weak(),
        tray: tray.as_weak(),
        last: Arc::default(),
        backup: Arc::default(),
        offer: Arc::default(),
    };
    connect(&app, &window, &tray);

    let weak = window.as_weak();
    let quitter = app.clone();
    control::listen(&control, move |request| match request {
        "show" => weak
            .upgrade_in_event_loop(|window| {
                let _ = window.show();
                window.window().set_minimized(false);
            })
            .is_ok(),
        "quit" => {
            quitter.quit();
            true
        }
        _ => false,
    })?;

    let watcher = app.clone();
    spawn(move || {
        loop {
            watcher.refresh();
            sleep(Duration::from_secs(1));
        }
    });

    if release::is_available() {
        let looker = app.clone();
        spawn(move || {
            loop {
                looker.look_for_update();
                sleep(Duration::from_secs(24 * 60 * 60));
            }
        });
    }
    if update::is_pending(&app.paths) {
        app.run("Putting everything back as it was...", |_| Ok(()));
    } else if updated {
        app.show_message(supervisor::last_failure(&app.paths));
    }

    window.show().map_err(broken)?;
    tray.show().map_err(broken)?;
    slint::run_event_loop_until_quit().map_err(broken)?;
    drop(only);

    // Another version is installed now...
    match app.work.replaced.load(Ordering::SeqCst) {
        true => update::open_panel(&app.paths),
        false => Ok(()),
    }
}

fn broken(error: slint::PlatformError) -> Error {
    Error::known(
        "The window cannot be shown. Update the driver of the graphics card, then try again. ({})",
        [error.to_string()],
    )
}

/// The address may hold a secret, so this error never reaches the log.
fn open_in_browser(address: &str) -> Result<()> {
    open::that_detached(address).or_else(|_| {
        known(
            "No browser can be opened. Copy this address into a browser: {}",
            [address.to_owned()],
        )
    })
}

fn connect(app: &App, window: &Panel, tray: &Tray) {
    let on = |action: fn(&App)| {
        let app = app.clone();
        move || action(&app)
    };

    window.on_start(on(|app| app.start(None)));
    window.on_start_from_file(on(|app| {
        let file = rfd::FileDialog::new().add_filter("MySQL", &["zip", "gz"]).pick_file();
        if file.is_some() {
            app.start(file);
        }
    }));
    window.on_cancel(on(|app| {
        app.work.cancelled.store(true, Ordering::SeqCst);
        app.show_step("Cancelling...", -1.0, false);
    }));
    window.on_stop(on(App::stop));
    let saver = app.clone();
    window.on_back_up(move |protect, password, repeated| saver.back_up(protect, &password, &repeated));
    window.on_choose_backup(on(App::choose_backup));
    let restorer = app.clone();
    window.on_restore(move |password| restorer.restore(password.into()));
    window.on_open_site(on(App::open_site));
    window.on_open_logs(on(|app| {
        let logs = app.paths.logs();
        app.report(open::that_detached(&logs).at("{} cannot be opened.", &logs));
    }));
    window.on_edit_database(on(App::edit_database));
    window.on_use_bundled(on(App::use_bundled));
    window.on_edit_settings(on(|app| {
        let window = app.clean_window();
        if let Ok(config) = app.config() {
            window.set_app_port(config.app.port.to_string().into());
            window.set_database_port(config.database.port.to_string().into());
            let memory = Memory::ALL.iter().position(|memory| *memory == config.database.memory);
            window.set_memory(memory.unwrap_or(0) as i32);
        }
        let previous = update::previous(&app.paths);
        window.set_previous(previous.as_ref().map_or("", |previous| &previous.version).into());
        window.set_previous_time(previous.as_ref().map_or("", |previous| &previous.time).into());
        window.set_page(1);
    }));
    let saver = app.clone();
    window.on_save_settings(move |app_port, database_port, memory| {
        // An impossible number becomes 0, which the core refuses with an explanation...
        let [app_port, database_port] = [app_port, database_port].map(|port| port.trim().parse::<u16>().unwrap_or(0));
        saver.run("Saving...", move |app| {
            let memory = Memory::ALL.get(memory as usize).copied();
            supervisor::change_settings(&app.paths, Some(app_port), Some(database_port), memory)?;
            let _ = app.window.upgrade_in_event_loop(|window| window.set_page(0));
            Ok(())
        });
    });

    let tester = app.clone();
    window.on_test_server(move |form| {
        tester.run("Testing the server...", move |app| {
            let found = moving::test_server(&app.paths, &typed(&form)?, &form.password, &mut app.progress())?;
            let mut text = fill(
                &app.language
                    .translate("JournalDock can use this server, which has MySQL {}."),
                &[found.version],
            );
            if found.untested {
                text.push(' ');
                text.push_str(
                    &app.language
                        .translate("This version is newer than the ones JournalDock was tested with."),
                );
            }
            app.show_success(text);
            Ok(())
        });
    });
    let mover = app.clone();
    window.on_use_server(move |form| {
        mover.run("Testing the server...", move |app| {
            let saved = moving::use_server(&app.paths, &typed(&form)?, &form.password, &mut app.progress())?;
            app.moved(saved);
            Ok(())
        });
    });

    window.on_update_program(on(App::update));
    window.on_go_back(on(App::go_back));
    window.on_open_notes(on(|app| {
        if let Some(offer) = app.offer() {
            app.report(open_in_browser(&release::notes(&offer.version)));
        }
    }));

    let changer = app.clone();
    window.on_change_password(move |email| {
        changer.run("Making the link...", move |app| {
            let link = supervisor::password_link(&app.paths, &email)?;
            let _ = app.window.upgrade_in_event_loop(|window| window.set_page(0));
            open_in_browser(&link)
        });
    });

    tray.on_show_panel(on(|app| {
        let window = app.window.unwrap();
        let _ = window.show();
        window.window().set_minimized(false);
    }));
    tray.on_open_site(on(App::open_site));
    tray.on_start(on(|app| {
        let _ = app.window.unwrap().show();
        app.start(None);
    }));
    tray.on_stop(on(App::stop));
    tray.on_quit(on(App::quit));
}

/// The server from the form. An impossible port becomes 0, which the core refuses with an explanation.
fn typed(form: &ServerForm) -> Result<Server> {
    Server {
        host: form.host.trim().into(),
        port: form.port.trim().parse().unwrap_or(0),
        name: form.name.trim().into(),
        user: form.user.trim().into(),
        tls: form.tls,
    }
    .checked()
}

impl App {
    /// The window, without what it said before.
    fn clean_window(&self) -> Panel {
        let window = self.window.unwrap();
        window.set_message("".into());
        window.set_success("".into());

        window
    }

    fn edit_database(&self) {
        let window = self.clean_window();
        let config = self.config().ok();
        let server = config.as_ref().and_then(|config| config.database.server.as_ref());
        window.set_server(ServerForm {
            host: server.map_or("", |server| &server.host).into(),
            port: server.map_or(3306, |server| server.port).to_string().into(),
            name: server.map_or("journaldock", |server| &server.name).into(),
            user: server.map_or("journaldock", |server| &server.user).into(),
            password: "".into(),
            tls: server.is_none_or(|server| server.tls),
        });
        self.describe_place(config.as_ref());
        window.set_page(5);
    }

    fn describe_place(&self, config: Option<&Config>) {
        let server = config.and_then(|config| config.external());
        let external = server.is_some();
        let text = match server {
            Some(server) => fill(
                &self
                    .language
                    .translate("The data is in the database {} on {}. Leave the password empty to keep the saved one."),
                &[server.name.clone(), server.host.clone()],
            ),
            None => self
                .language
                .translate("The data is in the database of JournalDock itself, on this computer."),
        };
        let _ = self.window.upgrade_in_event_loop(move |window| {
            window.set_external(external);
            window.set_place(text.into());
        });
    }

    fn use_bundled(&self) {
        self.run("Testing the server...", |app| {
            let saved = moving::use_bundled(&app.paths, &mut app.progress())?;
            app.moved(Some(saved));
            Ok(())
        });
    }

    fn moved(&self, saved: Option<PathBuf>) {
        self.show_success(match saved {
            Some(saved) => fill(
                &self
                    .language
                    .translate("The data has been moved. A backup from before is in {}."),
                &[saved.display().to_string()],
            ),
            None => self.language.translate("JournalDock uses this server now."),
        });
        self.describe_place(self.config().ok().as_ref());
        // The password has done its work...
        let _ = self.window.upgrade_in_event_loop(|window| {
            let mut form = window.get_server();
            form.password = "".into();
            window.set_server(form);
            window.set_page(0);
        });
    }

    fn start(&self, mysql_file: Option<PathBuf>) {
        self.run("Starting...", move |app| {
            if !supervisor::is_installed(&app.paths) {
                supervisor::install(&app.paths, mysql_file.as_deref(), &mut app.progress())?;
            }

            app.show_step("Starting...", -1.0, false);
            let config = supervisor::start_in_background(&app.paths)?;
            open_in_browser(&server::address_to_open(&app.paths, &config)?)
        });
    }

    fn back_up(&self, protect: bool, password: &str, repeated: &str) {
        if protect && let Err(error) = locked::check_new(password, repeated) {
            self.report(Err(error));
            return;
        }

        self.window.unwrap().set_page(0);
        let password = protect.then(|| password.to_owned());
        self.run("Saving...", move |app| {
            let file = supervisor::back_up(&app.paths, None, password.as_deref(), &mut app.progress())?;
            let text = app.language.translate(if password.is_some() {
                "The backup is {}. Nobody can open it without the password, so keep that somewhere safe."
            } else {
                "The backup is {}. It holds secret keys and the identities of reviewers, so keep it somewhere safe."
            });
            app.show_success(fill(&text, &[file.display().to_string()]));
            Ok(())
        });
    }

    fn choose_backup(&self) {
        let file = rfd::FileDialog::new()
            .add_filter("JournalDock", &["zip", "age"])
            .set_directory(self.paths.backups())
            .pick_file();
        if let Some(file) = file {
            let window = self.clean_window();
            window.set_backup(file.display().to_string().into());
            // A file that cannot be read is explained once the user continues...
            window.set_backup_locked(locked::is_locked(&file).unwrap_or(false));
            window.set_page(3);
            if let Ok(mut chosen) = self.backup.lock() {
                *chosen = Some(file);
            }
        }
    }

    fn restore(&self, password: String) {
        let Some(file) = self.backup.lock().ok().and_then(|file| file.clone()) else {
            return;
        };
        self.run("Checking the backup...", move |app| {
            let password = locked::is_locked(&file)?.then_some(password);
            if let Some(password) = &password {
                // The page stays open after a mistake, for another try...
                backup::unlock(&file, password)?;
            }
            let _ = app.window.upgrade_in_event_loop(|window| window.set_page(0));

            let before = supervisor::restore(&app.paths, &file, password.as_deref(), &mut app.progress())?;
            app.show_success(match before {
                Some(before) => fill(
                    &app.language
                        .translate("The backup has been restored. The data from before is in {}."),
                    &[before.display().to_string()],
                ),
                None => app.language.translate("The backup has been restored."),
            });
            Ok(())
        });
    }

    fn offer(&self) -> Option<release::Offer> {
        self.offer.lock().ok()?.clone()
    }

    /// Without internet this stays silent, because nobody asked for it.
    fn look_for_update(&self) {
        let Some(offer) = update::look_quietly() else {
            return;
        };
        let version = offer.version.clone();
        if let Ok(mut known) = self.offer.lock() {
            *known = Some(offer);
        }
        let _ = self
            .window
            .upgrade_in_event_loop(move |window| window.set_update(version.into()));
    }

    fn update(&self) {
        let Some(offer) = self.offer() else {
            return;
        };
        self.window.unwrap().set_page(0);
        self.run("Downloading the new version...", move |app| {
            update::prepare(&app.paths, &offer, &mut app.progress())?;
            app.change(|site| update::install(&app.paths, site, &mut app.progress()))
        });
    }

    fn go_back(&self) {
        self.window.unwrap().set_page(0);
        self.run("Saving...", |app| {
            app.change(|site| update::go_back(&app.paths, site, &mut app.progress()))
        });
    }

    /// Change to another version, and make way for its panel.
    fn change(&self, work: impl FnOnce(&mut dyn Site) -> Result<String>) -> Result<()> {
        let mut site = Direct::from_panel();
        work(&mut site)?;

        self.work.replaced.store(true, Ordering::SeqCst);
        if !self.work.quitting.load(Ordering::SeqCst) {
            self.show_step("Starting...", -1.0, false);
            // The new panel shows why it did not start...
            if let Err(error) = site.start(&self.paths) {
                supervisor::log(&self.paths, &error.to_string());
            }
        }
        let _ = slint::quit_event_loop();

        Ok(())
    }

    /// Put back what an interrupted update left behind. Returns whether this panel has to make way.
    fn recover(&self) -> Result<bool> {
        let mut site = Direct::from_panel();
        let Some(notice) = update::recover(&self.paths, &mut site, &mut self.progress())? else {
            return Ok(false);
        };

        rfd::MessageDialog::new()
            .set_title("JournalDock")
            .set_description(notice.translated(self.language))
            .show();
        self.work.replaced.store(true, Ordering::SeqCst);
        let _ = slint::quit_event_loop();

        Ok(true)
    }

    /// Show each step in the window, and stop when the user cancels.
    fn progress(&self) -> impl FnMut(Step) -> bool {
        let app = self.clone();
        let mut shown = None;

        move |step| {
            let cancelled = app.work.cancelled.load(Ordering::SeqCst);
            // Steps come faster than the window needs to draw them...
            let now = (step.to_string(), step.percent());
            if !cancelled && shown.as_ref() != Some(&now) {
                let progress = now.1.map_or(-1.0, |percent| percent as f32 / 100.0);
                app.show_step(&now.0, progress, step.is_cancellable());
                shown = Some(now);
            }

            !cancelled
        }
    }

    fn stop(&self) {
        self.run("Stopping...", |app| supervisor::stop(&app.paths).map(drop));
    }

    fn open_site(&self) {
        // Making the setup link takes a moment, so the window must not wait for it...
        let app = self.clone();
        spawn(move || {
            app.report(app.config().and_then(|config| {
                let address = server::address_to_open(&app.paths, &config)?;
                open_in_browser(&address)
            }));
        });
    }

    /// Stop everything, then close the panel. Running work is cancelled first.
    fn quit(&self) {
        if self.work.quitting.swap(true, Ordering::SeqCst) {
            return;
        }
        self.work.cancelled.store(true, Ordering::SeqCst);

        let app = self.clone();
        spawn(move || {
            while app.work.busy.swap(true, Ordering::SeqCst) {
                sleep(Duration::from_millis(100));
            }
            app.show_step("Stopping...", -1.0, false);
            match supervisor::stop(&app.paths) {
                Ok(_) => {
                    let _ = slint::quit_event_loop();
                }
                Err(error) => {
                    app.work.quitting.store(false, Ordering::SeqCst);
                    app.work.busy.store(false, Ordering::SeqCst);
                    app.report(Err(error));
                }
            }
        });
    }

    /// Do something slow away from the window, one thing at a time.
    fn run(&self, text: &'static str, work: impl FnOnce(&App) -> Result<()> + Send + 'static) {
        if self.work.quitting.load(Ordering::SeqCst) || self.work.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        self.work.cancelled.store(false, Ordering::SeqCst);
        self.show_message(None);
        self.show_success(String::new());
        self.show_step(text, -1.0, false);

        let app = self.clone();
        spawn(move || {
            let result = match update::is_pending(&app.paths) {
                true => app
                    .recover()
                    .and_then(|replaced| if replaced { Ok(()) } else { work(&app) }),
                false => work(&app),
            };
            app.work.busy.store(false, Ordering::SeqCst);
            app.refresh();
            app.report(result);
        });
    }

    fn config(&self) -> Result<Config> {
        Config::create(&self.paths)?;
        Config::load(&self.paths)
    }

    fn report(&self, result: Result<()>) {
        if let Err(error) = result
            && !matches!(error, Error::Cancelled)
        {
            if matches!(error, Error::Io { .. }) {
                supervisor::log(&self.paths, &error.to_string());
            }
            self.show_message(Some(error.notice()));
        }
    }

    fn show_message(&self, notice: Option<Notice>) {
        let explained = notice.as_ref().is_some_and(|notice| notice.log);
        let text = notice
            .map(|notice| notice.translated(self.language))
            .unwrap_or_default();
        let _ = self.window.upgrade_in_event_loop(move |window| {
            window.set_message_in_log(explained);
            window.set_message(text.into());
        });
    }

    fn show_success(&self, text: String) {
        let _ = self
            .window
            .upgrade_in_event_loop(move |window| window.set_success(text.into()));
    }

    fn show_step(&self, text: &str, progress: f32, cancellable: bool) {
        let text = self.language.translate(text);
        let _ = self.window.upgrade_in_event_loop(move |window| {
            window.set_doing(text.into());
            window.set_progress(progress);
            window.set_cancellable(cancellable);
            window.set_stage(Stage::Working);
        });
        let _ = self.tray.upgrade_in_event_loop(|tray| tray.set_stage(Stage::Working));
    }

    /// Show what really runs, whoever started it.
    fn refresh(&self) {
        let Ok(status) = supervisor::status(&self.paths) else {
            return;
        };
        let config = Config::load(&self.paths).ok();
        let busy = self.work.busy.load(Ordering::SeqCst);

        // Explain why it stopped when nobody asked for that...
        let before = self.last.lock().ok().and_then(|mut last| last.replace(status.clone()));
        if !busy
            && !status.supervisor
            && before.is_some_and(|before| before.supervisor)
            && let Some(notice) = supervisor::last_failure(&self.paths)
        {
            self.show_message(Some(notice));
        }

        let describe = |running: bool, port: Option<u16>| match port {
            Some(port) if running => fill(&self.language.translate("Running on port {}"), &[port.to_string()]),
            _ => self.language.translate("Stopped"),
        };
        let server = config.as_ref().and_then(|config| config.external());
        let database = if let Some(server) = server {
            match (status.database, status.supervisor) {
                (true, _) => fill(
                    &self.language.translate("Connected to {}"),
                    slice::from_ref(&server.host),
                ),
                (false, true) => fill(
                    &self.language.translate("No answer from {}"),
                    slice::from_ref(&server.host),
                ),
                (false, false) => fill(&self.language.translate("On {}"), slice::from_ref(&server.host)),
            }
        } else if status.database_installed {
            describe(status.database, config.as_ref().map(|config| config.database.port))
        } else {
            self.language.translate("Not downloaded yet")
        };
        let application = describe(status.application, config.as_ref().map(|config| config.app.port));
        let workers = if status.workers {
            self.language.translate("Running")
        } else {
            self.language.translate("Stopped")
        };
        let stage = match (busy, status.supervisor) {
            (true, _) => Stage::Working,
            (false, true) => Stage::Running,
            (false, false) => Stage::Stopped,
        };

        let _ = self.window.upgrade_in_event_loop(move |window| {
            window.set_installed(status.database_installed);
            window.set_database(database.into());
            window.set_database_good(status.database);
            window.set_application(application.into());
            window.set_application_good(status.application);
            window.set_workers(workers.into());
            window.set_workers_good(status.workers);
            window.set_stage(stage);
        });
        let _ = self.tray.upgrade_in_event_loop(move |tray| tray.set_stage(stage));
    }
}
