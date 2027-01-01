use std::ffi::OsStr;
use std::fs::OpenOptions;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::{Context, Result};

/// A program running in the background with its output in a log file.
pub struct Process {
    pub name: &'static str,
    child: Child,
    #[cfg(windows)]
    _job: Option<windows::Job>,
}

/// A command with no window that Ctrl+C in the launcher's own terminal doesn't reach.
pub fn background(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null());

    #[cfg(windows)]
    {
        windows::keep_output_to_ourselves();
        std::os::windows::process::CommandExt::creation_flags(
            &mut command,
            windows_sys::Win32::System::Threading::CREATE_NO_WINDOW,
        );
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);

    command
}

impl Process {
    pub fn start(name: &'static str, command: &mut Command, log: &Path) -> Result<Self> {
        let output = OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
            .context(format!("{} cannot be opened", log.display()))?;
        let errors = output.try_clone().context("The log file cannot be opened")?;
        let child = command
            .stdout(output)
            .stderr(errors)
            .spawn()
            .context(format!("{name} cannot be started"))?;

        Ok(Self {
            name,
            #[cfg(windows)]
            _job: windows::Job::holding(&child),
            child,
        })
    }

    pub fn exited(&mut self) -> Option<ExitStatus> {
        self.child.try_wait().ok().flatten()
    }

    pub fn wait(&mut self, limit: Duration) -> bool {
        let end = Instant::now() + limit;
        while self.exited().is_none() {
            if Instant::now() > end {
                return false;
            }
            sleep(Duration::from_millis(50));
        }

        true
    }

    /// Ask the program to finish its work and exit.
    pub fn interrupt(&self) {
        #[cfg(windows)]
        windows::interrupt(self.child.id());
        #[cfg(unix)]
        // SAFETY: the child hasn't been waited for, so its process ID can't have been reused.
        unsafe {
            libc::kill(self.child.id() as i32, libc::SIGTERM);
        }
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Hidden CLI argument under which the launcher sends Ctrl+C to another process.
pub const INTERRUPT_ARGUMENT: &str = "--internal-interrupt";

#[cfg(windows)]
pub use windows::{accept_ctrl_c, send_ctrl_c};

#[cfg(windows)]
mod windows {
    use std::mem::{size_of, zeroed};
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use std::ptr::null;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation};
    use windows_sys::Win32::System::Console::{
        AttachConsole, CTRL_C_EVENT, FreeConsole, GenerateConsoleCtrlEvent, GetStdHandle, STD_ERROR_HANDLE,
        STD_OUTPUT_HANDLE, SetConsoleCtrlHandler,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
    };

    /// Stop children from holding on to our own output. Otherwise a program that reads the output
    /// of `--start` waits until JournalDock stops.
    pub fn keep_output_to_ourselves() {
        for handle in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            // SAFETY: this only changes a flag, and fails harmlessly when there is no such handle.
            unsafe { SetHandleInformation(GetStdHandle(handle), HANDLE_FLAG_INHERIT, 0) };
        }
    }

    /// Ends the child when the launcher itself is killed, so no orphan keeps the ports.
    pub struct Job(HANDLE);

    // SAFETY: a job handle may be used and closed from any thread.
    unsafe impl Send for Job {}

    impl Job {
        pub fn holding(child: &Child) -> Option<Self> {
            // SAFETY: every pointer refers to a live local, and the handles are valid for the calls.
            unsafe {
                let job = CreateJobObjectW(null(), null());
                if job.is_null() {
                    return None;
                }

                let job = Self(job);
                let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
                limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    (&raw const limits).cast(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );

                (AssignProcessToJobObject(job.0, child.as_raw_handle()) != 0).then_some(job)
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: the handle is owned by this value and closed once.
            unsafe { CloseHandle(self.0) };
        }
    }

    // Ctrl+C only reaches programs on the sender's console, so a helper joins the child's console first...
    pub fn interrupt(process: u32) {
        if let Ok(program) = std::env::current_exe() {
            let _ = super::background(program)
                .args([super::INTERRUPT_ARGUMENT, &process.to_string()])
                .status();
        }
    }

    /// Programs inherit whether Ctrl+C is ignored, and some terminals start programs that way. Undo it, or
    /// the programs started from here would never notice being asked to stop.
    pub fn accept_ctrl_c() {
        // SAFETY: this only changes an attribute of the current process.
        unsafe { SetConsoleCtrlHandler(None, 0) };
    }

    pub fn send_ctrl_c(process: u32) -> bool {
        // SAFETY: these calls only change this helper process's own console.
        unsafe {
            FreeConsole();
            AttachConsole(process) != 0
                && SetConsoleCtrlHandler(None, 1) != 0
                && GenerateConsoleCtrlEvent(CTRL_C_EVENT, 0) != 0
        }
    }
}
