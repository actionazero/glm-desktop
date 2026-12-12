//! Terminaux système persistants (PTY réel) pour le panneau intégré.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

pub const EVENT_OUTPUT: &str = "terminal://output";
pub const EVENT_EXIT: &str = "terminal://exit";

#[derive(Default)]
pub struct TerminalManager {
    sessions: Mutex<HashMap<String, TerminalSession>>,
}

struct TerminalSession {
    shell: String,
    cwd: String,
    pid: Option<u32>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    master: Arc<Mutex<Box<dyn MasterPty + Send>>>,
    child: Arc<Mutex<Box<dyn Child + Send + Sync>>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalView {
    pub id: String,
    pub shell: String,
    pub cwd: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct OutputPayload {
    id: String,
    data: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ExitPayload {
    id: String,
    exit_code: Option<i32>,
}

fn default_shell() -> String {
    std::env::var("SHELL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .filter(|value| Path::new(value).is_file())
        .unwrap_or_else(|| {
            for candidate in ["/bin/zsh", "/bin/bash", "/bin/sh"] {
                if Path::new(candidate).is_file() {
                    return candidate.to_string();
                }
            }
            "sh".into()
        })
}

fn shell_name(shell: &str) -> String {
    Path::new(shell)
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| shell.to_string())
}

impl TerminalManager {
    pub fn create(
        &self,
        app: AppHandle,
        cwd: Option<String>,
        cols: u16,
        rows: u16,
    ) -> Result<TerminalView, String> {
        let shell = default_shell();
        let cwd = cwd
            .filter(|value| !value.trim().is_empty() && Path::new(value).is_dir())
            .or_else(|| std::env::var("HOME").ok())
            .or_else(|| {
                std::env::current_dir()
                    .ok()
                    .map(|p| p.to_string_lossy().into_owned())
            })
            .ok_or_else(|| "Dossier de travail introuvable.".to_string())?;

        let pair = native_pty_system()
            .openpty(PtySize {
                rows: rows.max(4),
                cols: cols.max(20),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|error| format!("PTY : {error}"))?;

        let mut command = CommandBuilder::new(&shell);
        command.arg("-i");
        command.cwd(&cwd);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|error| format!("Lancement du shell impossible : {error}"))?;
        drop(pair.slave);

        let pid = child.process_id();
        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|error| format!("Lecture PTY : {error}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|error| format!("Écriture PTY : {error}"))?;
        let master = Arc::new(Mutex::new(pair.master));
        let writer = Arc::new(Mutex::new(writer));
        let child = Arc::new(Mutex::new(child));

        let id = uuid::Uuid::new_v4().to_string();
        let view = TerminalView {
            id: id.clone(),
            shell: shell_name(&shell),
            cwd: cwd.clone(),
        };

        let session = TerminalSession {
            shell: shell_name(&shell),
            cwd,
            pid,
            writer,
            master,
            child: child.clone(),
        };
        self.sessions
            .lock()
            .map_err(|error| error.to_string())?
            .insert(id.clone(), session);

        // Lecteur bloquant : diffuse chaque chunk brut en base64 vers l'UI.
        let app_output = app.clone();
        let id_output = id.clone();
        let child_exit = child.clone();
        std::thread::spawn(move || {
            let mut buffer = [0u8; 8192];
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(size) => {
                        let data =
                            base64::engine::general_purpose::STANDARD.encode(&buffer[..size]);
                        let _ = app_output.emit(
                            EVENT_OUTPUT,
                            OutputPayload {
                                id: id_output.clone(),
                                data,
                            },
                        );
                    }
                }
            }
            let exit_code = match child_exit.lock() {
                Ok(mut child) => child.wait().ok().map(|status| status.exit_code() as i32),
                Err(_) => None,
            };
            let _ = app.emit(
                EVENT_EXIT,
                ExitPayload {
                    id: id_output,
                    exit_code,
                },
            );
        });

        Ok(view)
    }

    pub fn write(&self, id: &str, data: &str) -> Result<(), String> {
        let writer = self
            .sessions
            .lock()
            .map_err(|error| error.to_string())?
            .get(id)
            .map(|session| session.writer.clone())
            .ok_or_else(|| "Terminal introuvable.".to_string())?;
        let mut writer = writer.lock().map_err(|error| error.to_string())?;
        writer
            .write_all(data.as_bytes())
            .and_then(|_| writer.flush())
            .map_err(|error| error.to_string())
    }

    pub fn cwd(&self, id: &str) -> Option<String> {
        let session = self.sessions.lock().ok()?.get(id).map(|session| {
            session
                .pid
                .and_then(|pid| std::fs::read_link(format!("/proc/{pid}/cwd")).ok())
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_else(|| session.cwd.clone())
        })?;
        Some(session)
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let master = self
            .sessions
            .lock()
            .map_err(|error| error.to_string())?
            .get(id)
            .map(|session| session.master.clone())
            .ok_or_else(|| "Terminal introuvable.".to_string())?;
        let guard = master.lock().map_err(|error| error.to_string())?;
        guard
            .resize(PtySize {
                rows: rows.max(4),
                cols: cols.max(20),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|error| error.to_string())
    }

    /// Ferme un onglet : SIGTERM au groupe, puis SIGKILL après un court délai.
    pub fn close(&self, id: &str) {
        let session = self
            .sessions
            .lock()
            .ok()
            .and_then(|mut sessions| sessions.remove(id));
        let Some(session) = session else {
            return;
        };
        if let Some(pid) = session.pid {
            unsafe {
                libc::kill(pid as i32, libc::SIGTERM);
                libc::kill(-(pid as i32), libc::SIGTERM);
            }
            std::thread::sleep(Duration::from_millis(250));
            unsafe {
                libc::kill(pid as i32, libc::SIGKILL);
                libc::kill(-(pid as i32), libc::SIGKILL);
            }
        }
        let child = session.child.clone();
        let mut child = match child.lock() {
            Ok(child) => child,
            Err(_) => return,
        };
        let _ = child.kill();
        let _ = child.wait();
    }

    pub fn close_all(&self) {
        let ids: Vec<String> = self
            .sessions
            .lock()
            .map(|sessions| sessions.keys().cloned().collect())
            .unwrap_or_default();
        for id in ids {
            self.close(&id);
        }
    }
}

impl TerminalSession {
    #[allow(dead_code)]
    fn label(&self) -> String {
        format!("{} — {}", self.shell, self.cwd)
    }
}
