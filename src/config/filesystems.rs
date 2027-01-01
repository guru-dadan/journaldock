use laravel::config::filesystems::{Filesystems, LocalDisk};
use laravel::config::{self, Env};

#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);
    let files = env
        .get::<String>("JOURNALDOCK_FILES")
        .unwrap_or_else(|| "storage/app/files".into());

    filesystems.add_disk("private", LocalDisk::new(format!("{files}/private")));
    filesystems.add_disk("published", LocalDisk::new(format!("{files}/published")));

    filesystems
}
