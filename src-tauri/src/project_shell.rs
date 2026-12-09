//! PTY lifecycle adapted from Repo City at 097c5aa1adcf3660e493fd3f40b6203b9d44411b.
//! The WebView renders VT bytes with xterm.js. Rust owns the process and bounded I/O.

use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::{mpsc, Mutex};
use std::thread;

const CHUNK_SIZE: usize = 4096;

#[derive(Default)]
pub(crate) struct ProjectShell(Mutex<(u32, Option<Session>)>);

#[derive(serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ShellOutput {
    bytes: Vec<u8>,
    exit_code: Option<u32>,
}

impl ProjectShell {
    pub(crate) fn open(&self, cwd: &Path, cols: u16, rows: u16) -> Result<u32, String> {
        if !cwd.is_absolute() || !cwd.is_dir() {
            return Err(format!("Shell folder is unavailable: {}", cwd.display()));
        }
        let session = Session::spawn(shell_command(cwd), dimensions(cols, rows)?)
            .map_err(|error| format!("Could not start shell: {error}"))?;
        let mut current = self.0.lock().map_err(|error| error.to_string())?;
        current.0 = current.0.wrapping_add(1);
        current.1 = Some(session);
        Ok(current.0)
    }

    pub(crate) fn read(&self, id: u32) -> Result<ShellOutput, String> {
        self.with_session(id, Session::read)?
            .map_err(|error| format!("Could not read shell: {error}"))
    }

    pub(crate) fn write(&self, id: u32, bytes: Vec<u8>) -> Result<(), String> {
        if bytes.len() > CHUNK_SIZE {
            return Err("Shell input exceeded the maximum chunk size.".into());
        }
        self.with_session(id, |session| session.input.try_send(bytes))?
            .map_err(|err| match err {
                mpsc::TrySendError::Full(_) => "Shell input queue is full. Try again.".to_string(),
                mpsc::TrySendError::Disconnected(_) => "The shell has exited.".to_string(),
            })
    }

    pub(crate) fn resize(&self, id: u32, cols: u16, rows: u16) -> Result<(), String> {
        let size = dimensions(cols, rows)?;
        self.with_session(id, |session| session.master.resize(size))?
            .map_err(|error| format!("Could not resize shell: {error}"))
    }

    pub(crate) fn close(&self, id: u32) -> Result<(), String> {
        let mut current = self.0.lock().map_err(|error| error.to_string())?;
        if current.0 == id {
            current.1 = None;
        }
        Ok(())
    }

    fn with_session<T>(&self, id: u32, f: impl FnOnce(&mut Session) -> T) -> Result<T, String> {
        let mut current = self.0.lock().map_err(|error| error.to_string())?;
        match &mut *current {
            (active_id, Some(session)) if *active_id == id => Ok(f(session)),
            _ => Err("The shell session is closed.".into()),
        }
    }
}

fn dimensions(cols: u16, rows: u16) -> Result<PtySize, String> {
    if cols == 0 || rows == 0 {
        return Err("Shell dimensions must be positive.".into());
    }
    Ok(PtySize {
        cols,
        rows,
        pixel_width: 0,
        pixel_height: 0,
    })
}

#[cfg(target_os = "macos")]
fn mac_shell_path(path: &std::ffi::OsStr) -> Result<std::ffi::OsString, std::env::JoinPathsError> {
    let mut paths: Vec<_> = std::env::split_paths(path).collect();
    for extra in ["/opt/homebrew/bin", "/usr/local/bin"] {
        let extra = Path::new(extra);
        if !paths.iter().any(|entry| entry == extra) {
            paths.push(extra.to_owned());
        }
    }
    std::env::join_paths(paths)
}

fn shell_command(cwd: &Path) -> CommandBuilder {
    let defaults = CommandBuilder::new_default_prog();
    let mut command = if cfg!(windows) {
        let mut command = CommandBuilder::new("powershell.exe");
        command.arg("-NoLogo");
        command
    } else {
        // portable-pty supplies the account's login shell when Finder did not set SHELL.
        let shell = defaults
            .get_env("SHELL")
            .filter(|value| !value.is_empty())
            .unwrap_or(std::ffi::OsStr::new("/bin/sh"));
        let mut command = CommandBuilder::new(shell);
        if matches!(
            Path::new(shell).file_name().and_then(|name| name.to_str()),
            Some("zsh" | "bash" | "fish" | "sh" | "ksh")
        ) {
            command.arg("-l");
        }
        command.arg("-i");
        command
    };
    command.cwd(cwd);
    #[cfg(target_os = "macos")]
    if let Ok(path) = mac_shell_path(
        defaults
            .get_env("PATH")
            .unwrap_or(std::ffi::OsStr::new("/usr/bin:/bin:/usr/sbin:/sbin")),
    ) {
        command.env("PATH", path);
    }
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command
}

struct Session {
    master: Box<dyn MasterPty + Send>,
    child: Option<Box<dyn Child + Send + Sync>>,
    input: mpsc::SyncSender<Vec<u8>>,
    output: mpsc::Receiver<Vec<u8>>,
}

impl Session {
    fn spawn(
        command: CommandBuilder,
        size: PtySize,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let pair = native_pty_system().openpty(size)?;
        let mut reader = pair.master.try_clone_reader()?;
        let mut writer = pair.master.take_writer()?;
        let child = pair.slave.spawn_command(command)?;
        drop(pair.slave);
        let (input, requests) = mpsc::sync_channel::<Vec<u8>>(32);
        let (sender, output) = mpsc::sync_channel(64);
        let session = Self {
            master: pair.master,
            child: Some(child),
            input,
            output,
        };
        thread::Builder::new()
            .name("project-shell-read".into())
            .spawn(move || {
                let mut buffer = [0; CHUNK_SIZE];
                loop {
                    match reader.read(&mut buffer) {
                        Ok(0) => break,
                        Ok(count) => {
                            if sender.send(buffer[..count].to_vec()).is_err() {
                                break;
                            }
                        }
                        Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                        Err(_) => break,
                    }
                }
            })?;
        thread::Builder::new()
            .name("project-shell-write".into())
            .spawn(move || {
                for bytes in requests {
                    if writer
                        .write_all(&bytes)
                        .and_then(|_| writer.flush())
                        .is_err()
                    {
                        break;
                    }
                }
            })?;
        Ok(session)
    }

    fn read(&mut self) -> io::Result<ShellOutput> {
        let mut bytes = Vec::new();
        let mut exit_code = None;
        for _ in 0..16 {
            match self.output.try_recv() {
                Ok(chunk) => bytes.extend(chunk),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    if let Some(child) = self.child.as_mut() {
                        if let Some(status) = child.try_wait()? {
                            self.child = None;
                            exit_code = Some(status.exit_code());
                        }
                    }
                    break;
                }
            }
        }
        Ok(ShellOutput { bytes, exit_code })
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            #[cfg(unix)]
            if let Some(group) = self
                .master
                .process_group_leader()
                .filter(|group| *group > 1)
            {
                // The PTY reports its own foreground process group.
                unsafe { libc::kill(-group, libc::SIGHUP) };
            }
            let _ = thread::Builder::new()
                .name("project-shell-reap".into())
                .spawn(move || {
                    let _ = child.kill();
                    let _ = child.wait();
                });
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_gui_path_includes_homebrew_for_interactive_startup() {
        let path = mac_shell_path(std::ffi::OsStr::new("/usr/bin:/bin")).unwrap();
        let paths: Vec<_> = std::env::split_paths(&path).collect();
        assert_eq!(paths[0], Path::new("/usr/bin"));
        assert!(paths.contains(&"/opt/homebrew/bin".into()));
        assert!(paths.contains(&"/usr/local/bin".into()));
    }

    #[test]
    fn project_shell_gives_commands_the_right_cwd_term_and_size() {
        let workspace = std::env::temp_dir().canonicalize().unwrap();
        let mut command = shell_command(&workspace);
        // Keep the PTY proof independent of the test runner's interactive dotfiles.
        command.env("ZDOTDIR", &workspace);
        command.env("ENV", "/dev/null");
        let mut session = Session::spawn(command, dimensions(80, 24).unwrap()).unwrap();
        session.master.resize(dimensions(97, 37).unwrap()).unwrap();
        session
            .input
            .send(
                b"printf '\\n__cwd=%s term=%s__\\n' \"$(pwd -P)\" \"$TERM\"; stty size; exit 7\n"
                    .to_vec(),
            )
            .unwrap();

        let deadline = Instant::now() + Duration::from_secs(8);
        let mut output = Vec::new();
        loop {
            let chunk = session.read().unwrap();
            output.extend(chunk.bytes);
            if let Some(code) = chunk.exit_code {
                assert_eq!(code, 7);
                break;
            }
            assert!(
                Instant::now() < deadline,
                "{}",
                String::from_utf8_lossy(&output)
            );
            thread::sleep(Duration::from_millis(10));
        }
        let output = String::from_utf8_lossy(&output);
        assert!(
            output.contains(&format!(
                "__cwd={} term=xterm-256color__",
                workspace.display()
            )),
            "{output}"
        );
        assert!(output.contains("37 97"), "{output}");
    }
}

#[tauri::command]
#[specta::specta]
pub(crate) async fn project_shell_open(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::models::AppState>,
    shell: tauri::State<'_, ProjectShell>,
    thread_id: Option<String>,
    cols: u16,
    rows: u16,
) -> Result<u32, String> {
    use tauri::Manager as _;

    let cwd = if let Some(thread_id) = thread_id {
        let conn = state.db.lock().await;
        crate::thread_source_binding::get_binding(&conn, &thread_id)
            .map_err(|error| error.to_string())?
            .map(|binding| std::path::PathBuf::from(binding.folder_path))
            .ok_or("This project has no bound source folder.")?
    } else {
        app.path().home_dir().map_err(|error| error.to_string())?
    };
    shell.open(&cwd, cols, rows)
}

#[tauri::command]
#[specta::specta]
pub(crate) fn project_shell_read(
    shell: tauri::State<'_, ProjectShell>,
    id: u32,
) -> Result<ShellOutput, String> {
    shell.read(id)
}

#[tauri::command]
#[specta::specta]
pub(crate) fn project_shell_write(
    shell: tauri::State<'_, ProjectShell>,
    id: u32,
    bytes: Vec<u8>,
) -> Result<(), String> {
    shell.write(id, bytes)
}

#[tauri::command]
#[specta::specta]
pub(crate) fn project_shell_resize(
    shell: tauri::State<'_, ProjectShell>,
    id: u32,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    shell.resize(id, cols, rows)
}

#[tauri::command]
#[specta::specta]
pub(crate) fn project_shell_close(
    shell: tauri::State<'_, ProjectShell>,
    id: u32,
) -> Result<(), String> {
    shell.close(id)
}
