//! Tâches shell asynchrones (Mission Control).

use std::collections::HashMap;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::state::AppState;

pub const EVENT_BACKGROUND: &str = "background://update";
const MAX_OUTPUT: usize = 200_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundTaskView {
    pub id: String,
    pub name: String,
    pub command: String,
    pub status: String,
    pub output: String,
    pub exit_code: Option<i32>,
    pub started_at: i64,
    pub ended_at: Option<i64>,
}

#[derive(Default)]
pub struct BackgroundManager {
    entries: tokio::sync::Mutex<HashMap<String, BackgroundTaskView>>,
    cancels: std::sync::Mutex<HashMap<String, CancellationToken>>,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_millis() as i64)
        .unwrap_or(0)
}

impl BackgroundManager {
    pub async fn list(&self) -> Vec<BackgroundTaskView> {
        let mut views: Vec<_> = self.entries.lock().await.values().cloned().collect();
        views.sort_by_key(|view| view.started_at);
        views
    }

    pub async fn get(&self, id_or_name: &str) -> Option<BackgroundTaskView> {
        let entries = self.entries.lock().await;
        entries.get(id_or_name).cloned().or_else(|| {
            entries
                .values()
                .find(|view| view.name == id_or_name)
                .cloned()
        })
    }

    pub fn running_count(&self) -> usize {
        self.cancels
            .lock()
            .map(|cancels| cancels.len())
            .unwrap_or(0)
    }

    pub fn cancel(&self, id_or_name: &str) -> bool {
        let id = self
            .entries
            .try_lock()
            .ok()
            .and_then(|entries| {
                entries
                    .get(id_or_name)
                    .map(|view| view.id.clone())
                    .or_else(|| {
                        entries
                            .values()
                            .find(|view| view.name == id_or_name)
                            .map(|view| view.id.clone())
                    })
            })
            .unwrap_or_else(|| id_or_name.to_string());
        let token = self
            .cancels
            .lock()
            .ok()
            .and_then(|cancels| cancels.get(&id).cloned());
        match token {
            Some(token) => {
                token.cancel();
                true
            }
            None => false,
        }
    }

    pub fn cancel_all(&self) {
        if let Ok(cancels) = self.cancels.lock() {
            for token in cancels.values() {
                token.cancel();
            }
        }
    }

    pub async fn spawn(
        self: &Arc<Self>,
        app: AppHandle,
        state: AppState,
        command: String,
        name: String,
    ) -> Result<BackgroundTaskView, String> {
        let command = command.trim();
        if command.is_empty() {
            return Err("Commande vide.".into());
        }
        let name = if name.trim().is_empty() {
            format!("tâche-{}", now_ms())
        } else {
            name.trim().to_string()
        };
        if self.get(&name).await.is_some() {
            return Err(format!("Une tâche nommée {name} existe déjà."));
        }
        if self.running_count() >= 8 {
            return Err("Limite de 8 tâches simultanées atteinte.".into());
        }

        let id = uuid::Uuid::new_v4().to_string();
        let view = BackgroundTaskView {
            id: id.clone(),
            name: name.clone(),
            command: command.to_string(),
            status: "queued".into(),
            output: String::new(),
            exit_code: None,
            started_at: now_ms(),
            ended_at: None,
        };
        let token = CancellationToken::new();
        if let Ok(mut cancels) = self.cancels.lock() {
            cancels.insert(id.clone(), token.clone());
        }
        self.entries.lock().await.insert(id.clone(), view.clone());
        emit(&app, &view);

        let manager = self.clone();
        let app_task = app.clone();
        let state_task = state.clone();
        let command_task = command.to_string();
        let id_task = id.clone();
        tauri::async_runtime::spawn(async move {
            run(manager, app_task, state_task, id_task, command_task, token).await;
        });
        Ok(view)
    }
}

fn emit(app: &AppHandle, view: &BackgroundTaskView) {
    let _ = app.emit(EVENT_BACKGROUND, view.clone());
}

async fn update<F: FnOnce(&mut BackgroundTaskView)>(
    manager: &BackgroundManager,
    app: &AppHandle,
    id: &str,
    apply: F,
) {
    let view = {
        let mut entries = manager.entries.lock().await;
        let Some(view) = entries.get_mut(id) else {
            return;
        };
        apply(view);
        view.clone()
    };
    emit(app, &view);
}

async fn read_lines<R: AsyncRead + Unpin>(reader: R, sender: mpsc::UnboundedSender<String>) {
    let mut lines = BufReader::new(reader).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if sender.send(line).is_err() {
            break;
        }
    }
}

async fn run(
    manager: Arc<BackgroundManager>,
    app: AppHandle,
    state: AppState,
    id: String,
    command: String,
    cancel: CancellationToken,
) {
    update(&manager, &app, &id, |view| view.status = "running".into()).await;
    let sandbox = match crate::tools::sandbox_for(&state) {
        Ok(sandbox) => sandbox,
        Err(error) => {
            update(&manager, &app, &id, |view| {
                view.status = "failed".into();
                view.output = error;
                view.ended_at = Some(now_ms());
            })
            .await;
            remove_cancel(&manager, &id);
            return;
        }
    };
    let std_command = sandbox.sandboxed_shell(&command, false);
    let mut process = tokio::process::Command::from(std_command);
    process
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(false);
    let child = match process.spawn() {
        Ok(child) => child,
        Err(error) => {
            update(&manager, &app, &id, |view| {
                view.status = "failed".into();
                view.output = format!("Lancement impossible : {error}");
                view.ended_at = Some(now_ms());
            })
            .await;
            remove_cancel(&manager, &id);
            return;
        }
    };
    let mut child = child;
    let (sender, mut receiver) = mpsc::unbounded_channel::<String>();
    if let Some(stdout) = child.stdout.take() {
        tokio::spawn(read_lines(stdout, sender.clone()));
    }
    if let Some(stderr) = child.stderr.take() {
        tokio::spawn(read_lines(stderr, sender.clone()));
    }
    drop(sender);

    let mut output = String::new();
    let mut stopped = false;
    let mut last_emit = Instant::now();
    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                stopped = true;
                let _ = child.start_kill();
                break;
            }
            line = receiver.recv() => {
                match line {
                    Some(line) => {
                        output.push_str(&line);
                        output.push('\n');
                        if output.chars().count() > MAX_OUTPUT {
                            let keep: String = output.chars().skip(output.chars().count() - MAX_OUTPUT / 2).collect();
                            output = keep;
                        }
                        if last_emit.elapsed() >= Duration::from_millis(600) {
                            let snapshot = output.clone();
                            update(&manager, &app, &id, |view| view.output = snapshot).await;
                            last_emit = Instant::now();
                        }
                    }
                    None => break,
                }
            }
        }
    }
    let exit_code = child.wait().await.ok().and_then(|status| status.code());
    let status = if stopped {
        "stopped"
    } else if exit_code == Some(0) {
        "done"
    } else {
        "failed"
    };
    let final_output = output.clone();
    update(&manager, &app, &id, |view| {
        view.status = status.into();
        view.output = final_output;
        view.exit_code = exit_code;
        view.ended_at = Some(now_ms());
    })
    .await;
    remove_cancel(&manager, &id);
    let label = match status {
        "done" => "Tâche terminée",
        "stopped" => "Tâche arrêtée",
        _ => "Tâche en échec",
    };
    crate::notifications::notify_if_enabled(
        &state.db,
        label,
        &format!("{} — code {:?}", id, exit_code),
    );
}

fn remove_cancel(manager: &BackgroundManager, id: &str) {
    if let Ok(mut cancels) = manager.cancels.lock() {
        cancels.remove(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annulation_inconnue_renvoie_faux() {
        let manager = BackgroundManager::default();
        assert_eq!(manager.running_count(), 0);
        assert!(!manager.cancel("inconnue"));
    }

    #[tokio::test]
    async fn liste_vide_au_demarrage() {
        let manager = BackgroundManager::default();
        assert!(manager.list().await.is_empty());
        assert!(manager.get("inconnue").await.is_none());
    }
}
