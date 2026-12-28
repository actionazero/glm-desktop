//! Point d'entrée Tauri de GLM Desktop.
//!
//! M1 : chat local streamé (Ollama), sessions SQLite, export, arrêt et
//! régénération. Les bots et la flotte arrivent aux jalons suivants.

mod app_lock;
mod approvals;
mod attachments;
mod automations;
mod background;
mod backups;
#[cfg(feature = "benchmark")]
pub mod benchmark;
mod benchmark_support;
mod catalog;
mod chat;
mod checkpoints;
mod code_index;
mod commands;
mod commands_approvals;
mod commands_audit;
mod commands_automations;
mod commands_background;
mod commands_checkpoints;
mod commands_connections;
mod commands_costs;
mod commands_documents;
mod commands_export;
mod commands_files;
mod commands_fleet;
mod commands_images;
mod commands_import;
mod commands_links;
mod commands_mcp;
mod commands_memory;
mod commands_missions;
mod commands_palette;
mod commands_perf;
mod commands_plugins;
mod commands_profiles;
mod commands_project;
mod commands_prompts;
mod commands_providers;
mod commands_retention;
mod commands_scheduled;
mod commands_server;
mod commands_settings;
mod commands_skills;
mod commands_studio;
mod commands_subagents;
mod commands_terminal;
mod commands_voice;
mod commands_web;
mod compare;
mod computer;
mod connections;
mod conversation;
mod conversation_archive;
mod cron;
mod documents;
mod fleet;
mod fleet_planner;
mod images;
mod llm_meter;
mod mcp;
mod memory;
mod merge_review;
mod mission_runtime;
mod missions;
mod notifications;
mod ollama_manager;
mod output;
mod planner_capability;
mod profile;
mod project_instructions;
mod resilience;
mod rss;
mod secrets;
mod server;
mod skills;
mod speculative;
mod state;
mod storage;
mod studio;
mod subagents;
mod support_report;
mod task_engine;
mod terminal;
mod tool_router;
mod tools;
mod updater;
mod vault;
mod voice;
mod watched_folders;
mod web;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use glm_core::AppInfo;
use tauri::{Manager, State};

use backups::{
    backup_age_identity_export, backup_age_identity_generate, backup_age_identity_get,
    backup_age_identity_import, backup_compact, backup_inspect, backup_reencrypt, backup_restore,
    backup_sync_apply, backup_sync_publish, backup_sync_status, data_doctor, export_backup,
    maintenance_snapshot_delete, maintenance_snapshot_export, maintenance_snapshot_inspect,
    maintenance_snapshot_restore, maintenance_snapshots_list,
};
use catalog::{catalog_install, catalog_list, catalog_uninstall};
use commands::{
    add_memory, bot_duplicate, bot_export, bot_import, bot_import_preview, bot_memories_list,
    bot_memory_clear, bot_memory_toggle_pin, bot_memory_update, bot_stats, bot_stats_list,
    branch_session, create_bot, create_session, delete_bot, delete_memory, delete_session,
    edit_message, export_session, get_session_summary, hardware_info, list_bots, list_memories,
    list_messages, list_sessions, list_tool_calls, message_rag_sources, ollama_models, regenerate,
    rename_session, resolve_tool_approval, restore_builtin_bots, resume_generation,
    search_memories, search_messages, search_messages_hybrid, send_message, session_set_archived,
    session_set_pinned, set_session_bot, stop_generation, update_bot,
};
use commands_approvals::{
    approvals_list, approvals_revoke, approvals_revoke_all, approvals_set_blacklist,
};
use commands_audit::{
    audit_events, audit_export, audit_tool_calls, audit_verify, observability_metrics,
};
use commands_automations::{
    automation_cancel_run, automation_delete, automation_get, automation_outgoing_test,
    automation_outgoing_token_clear, automation_outgoing_token_set,
    automation_outgoing_token_status, automation_preview_cron, automation_run_now,
    automation_runs_list, automation_save, automation_set_enabled, automation_webhook_deliveries,
    automation_webhook_deliveries_prune, automation_webhook_delivery_replay,
    automation_webhook_info, automation_webhook_replay_failures, automation_webhook_restart,
    automation_webhook_status, automation_webhook_test, automation_webhook_token_clear,
    automation_webhook_token_reset, automations_list,
};
use commands_background::{
    background_cancel, background_cancel_all, background_list, background_running,
    browser_current_url, open_browser_preview, quit_app,
};
use commands_checkpoints::{checkpoint_latest, checkpoint_rollback};
use commands_connections::{
    connection_disconnect, connection_events, connection_get, connection_oauth_start,
    connection_purge, connection_save_config, connection_set_enabled, connection_set_password,
    connection_set_send_allowed, connection_set_token, connection_test, connection_whatsapp_start,
    connection_whatsapp_stop, connections_list, connections_reevaluate,
};
use commands_costs::{agent_reliability, cost_report, daily_budget_status};
use commands_documents::{
    documents_bulk_tag, documents_chunk, documents_delete, documents_delete_many, documents_ingest,
    documents_ingest_url, documents_list, documents_open_path, documents_reindex, documents_search,
    documents_set_tags, documents_stats, documents_tags_list, documents_watch_add,
    documents_watch_list, documents_watch_remove, documents_watch_scan,
    documents_watch_set_enabled,
};
use commands_export::{export_artifact_png, export_conversation_pdf};
use commands_files::{
    attachment_text, delete_attachment, ingest_attachment, list_attachments, paste_clipboard_image,
    resolve_mention_path, save_text_file,
};
use commands_fleet::{
    apply_fleet_merge, cleanup_fleet_merge, custom_agent_delete, custom_agent_save,
    custom_agents_list, delete_agent_run, detect_agents, get_agent_run, is_git_repo,
    list_agent_runs, list_fleet_replans, list_fleet_tasks, propose_fleet_merge, retry_fleet_task,
    set_agent_enabled, set_agent_endpoint, start_fleet, stop_agent_run, test_custom_agent,
    validate_planner_capability,
};
use commands_images::{
    images_decline, images_delete, images_enhance_prompt, images_export, images_export_zip,
    images_favorite, images_generate, images_job_cancel, images_jobs_list, images_list,
    images_models, images_open, images_providers,
};
use commands_import::{conversations_import, conversations_preview};
use commands_links::open_external_url;
use commands_mcp::{
    call_mcp_tool, connect_mcp_server, delete_mcp_server, disconnect_mcp_server, list_mcp_servers,
    mcp_server_logs, save_mcp_server,
};
use commands_memory::{
    session_injected_memories, user_memory_clear, user_memory_delete, user_memory_list,
    user_memory_set_enabled, user_memory_toggle_pin, user_memory_upsert,
};
use commands_missions::{
    mission_cancel, mission_create_pr, mission_detail, mission_export_html, mission_impacted_tests,
    mission_lesson_delete, mission_lesson_update, mission_lessons_list, mission_plan_preview,
    mission_preview_critique, mission_request_cancel, mission_request_retry, mission_requests_list,
    mission_resume, mission_review_diff, mission_start, mission_start_with_plan,
    mission_template_delete, mission_template_duplicate, mission_template_list,
    mission_template_mark_used, mission_template_save, mission_template_update, missions_list,
};
use commands_palette::palette_search;
use commands_plugins::{
    plugin_install, plugin_remove, plugin_ui_bundle, plugin_ui_views, plugin_update, plugins_list,
};
use commands_profiles::{
    subagent_profile_delete, subagent_profile_save, subagent_profiles_list, tools_catalog,
};
use commands_prompts::{
    prompt_delete, prompt_duplicate, prompt_save, prompts_export, prompts_import, prompts_list,
};
use commands_providers::{
    create_provider, delete_provider, list_all_models, list_model_pins, list_provider_catalog,
    list_provider_models, list_providers, prewarm_provider, save_provider, test_provider,
    toggle_model_pin,
};
use commands_retention::{retention_preview, retention_purge};
use commands_server::{
    server_clear_token, server_generate_token, server_set_port, server_start, server_status,
    server_stop, server_tool_allowlist_get, server_tool_allowlist_set, server_tools_catalog,
};
use commands_settings::{
    cleanup_fleet_worktrees, clear_integration_key, clear_working_dir, db_stats, export_data,
    get_settings, get_working_dir, list_recent_dirs, purge_attachments, run_benchmark, run_doctor,
    set_integration_key, set_setting, set_working_dir,
};
use commands_skills::{
    create_skill, delete_skill, duplicate_skill, import_skill_draft, list_skills,
    preview_skill_url, restore_builtin_skill, restore_builtin_skills, update_skill,
};
use commands_studio::{
    studio_apply_hunk, studio_git_available, studio_git_blame, studio_git_branches,
    studio_git_commit, studio_git_diff, studio_git_log, studio_git_stage, studio_git_stash_list,
    studio_git_stash_pop, studio_git_stash_push, studio_git_status, studio_git_unstage,
    studio_list_dir, studio_read_file, studio_replace_content, studio_save_file,
    studio_search_content, studio_search_files,
};
use commands_subagents::{
    subagent_cancel, subagent_max_parallel_get, subagent_max_parallel_set, subagent_resume,
    subagent_start, subagent_template_delete, subagent_template_save, subagent_templates_list,
    subagent_templates_restore, subagents_list,
};
use commands_terminal::{
    terminal_close, terminal_create, terminal_cwd, terminal_resize, terminal_write,
};
use commands_voice::{
    dictate, list_piper_voices, speak, voice_conversation_start, voice_conversation_status,
    voice_conversation_stop, voice_interrupt, voice_push_transcript, voice_speak_flush,
    voice_speak_push, voice_speak_stop, voice_speak_text, voice_status,
};
use commands_web::{web_fetch, web_search};
use conversation_archive::{conversation_archive_import, conversation_archive_preview};
use profile::{profile_export, profile_import, profile_preview};
use state::AppState;
use updater::{check_update, download_update, install_update, polkit_agent_available, restart_app};
use vault::{
    vault_export, vault_import, vault_inspect, vault_local_import, vault_local_reencrypt,
    vault_local_save, vault_reencrypt, vault_status,
};

static STARTED: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
static STARTUP_LOGGED: AtomicBool = AtomicBool::new(false);

/// Informations de l'application, affichées par le panneau « Doctor ».
#[tauri::command]
fn app_info(_state: State<'_, AppState>) -> AppInfo {
    if !STARTUP_LOGGED.swap(true, Ordering::Relaxed) {
        let elapsed = STARTED.get_or_init(Instant::now).elapsed().as_millis();
        eprintln!("GLM_STARTUP_MS={elapsed}");
    }
    AppInfo::current(tauri::VERSION)
}

/// Démarre l'application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    STARTED.get_or_init(Instant::now);
    // Wayland natif par défaut (Hyprland/Omarchy et KDE Plasma/BigLinux), sans
    // écraser un choix explicite.
    if std::env::var_os("GDK_BACKEND").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_some() {
        std::env::set_var("GDK_BACKEND", "wayland");
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = window.app_handle().state::<AppState>();
                if state.background.running_count() > 0
                    && !commands_background::ALLOW_CLOSE.load(Ordering::Relaxed)
                {
                    api.prevent_close();
                    use tauri::Emitter;
                    let _ = window.emit("app://close-requested", state.background.running_count());
                }
            }
            if let tauri::WindowEvent::Destroyed = event {
                let state: AppState = window.app_handle().state::<AppState>().inner().clone();
                let mcp = state.mcp.clone();
                let connections = state.connections.clone();
                state.fleet.cancel_all();
                state.terminal.close_all();
                let server = state.server.clone();
                tauri::async_runtime::spawn(async move {
                    connections.stop_whatsapp().await;
                    mcp.close_all().await;
                    server.stop().await;
                });
            }
        })
        .setup(|app| {
            let data_dir = glm_core::data_dir();
            std::fs::create_dir_all(&data_dir)?;
            let db = glm_memory::Db::open(data_dir.join(glm_memory::DATABASE_FILE))?;
            let executable = std::env::current_exe()
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_else(|_| "glm-desktop".to_string());
            let home = std::env::var("HOME").unwrap_or_default();
            db.seed_mcp_defaults(&executable, &home)?;
            // Nettoyage des intégrations retirées (YouTube/Studio vidéo et
            // ArtCraft) : registre généré et jetons OAuth résiduels.
            let _ = std::fs::remove_dir_all(data_dir.join("artcraft"));
            for account in [
                "youtube/oauth-client",
                "youtube/refresh-token",
                "youtube/access-token",
            ] {
                let _ = glm_core::secrets::delete(account);
            }
            let _ = skills::seed_builtin_skills();
            let _ = skills::remove_obsolete_builtin_skills();
            if let Ok(plugins) =
                glm_plugins::load_plugins(&data_dir, glm_plugins::default_examples_dir().as_deref())
            {
                let _ = glm_plugins::register_plugins(&db, &data_dir, &plugins);
            }
            app.manage(AppState::new(db));
            let handle = app.handle().clone();
            let state = app.state::<AppState>().inner().clone();
            if let Ok(mut slot) = state.app_handle.lock() {
                *slot = Some(handle.clone());
            }
            let retention_purged = commands_retention::apply_startup_retention(&state.db);
            if retention_purged > 0 {
                eprintln!("RETENTION_PURGED={retention_purged}");
            }
            state.missions.resume_pending(handle.clone(), &state);
            commands_scheduled::spawn_scheduler(handle.clone(), state.clone());
            {
                // Préchauffage non bloquant : registre d'outils et prompt
                // statique de la session la plus récente sont prêts avant le
                // premier message.
                let preload_state = state.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = crate::tools::cached_definitions(&preload_state);
                    if let Ok(sessions) = preload_state.db.list_sessions() {
                        if let Some(session) = sessions.first() {
                            crate::commands::prewarm_static_prompt(&preload_state, &session.id);
                        }
                    }
                    let recent: Vec<String> = preload_state
                        .db
                        .get_setting("providers.recentPrewarm")
                        .ok()
                        .flatten()
                        .and_then(|raw| serde_json::from_str(&raw).ok())
                        .unwrap_or_default();
                    for provider_id in recent.into_iter().take(2) {
                        crate::commands_providers::prewarm_provider_with_state(
                            &preload_state,
                            &provider_id,
                        )
                        .await;
                    }
                });
            }
            {
                let mission_queue = state.missions.clone();
                let queue_state = state.clone();
                let queue_handle = handle.clone();
                tauri::async_runtime::spawn(async move {
                    mission_queue
                        .process_queued_requests(queue_handle, &queue_state)
                        .await;
                });
            }
            commands_images::resume_image_jobs(&handle, &state);
            state.automation.spawn_daemon(state.clone(), handle.clone());
            memory::spawn_backfill(state.db.clone());
            {
                let auto_db = state.db.clone();
                tauri::async_runtime::spawn(async move {
                    loop {
                        let db = auto_db.clone();
                        let _ = tokio::task::spawn_blocking(move || {
                            let data_dir = glm_core::data_dir();
                            match crate::backups::maybe_run_auto_backup(&db, &data_dir) {
                                Ok(Some(result)) => eprintln!(
                                    "AUTO_BACKUP créé {} ({} octets)",
                                    result.path, result.bytes
                                ),
                                Ok(None) => {}
                                Err(error) => eprintln!("AUTO_BACKUP ignoré : {error}"),
                            }
                        })
                        .await;
                        tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
                    }
                });
            }
            {
                let watch_state = state.clone();
                let watch_handle = handle.clone();
                tauri::async_runtime::spawn(async move {
                    // Premier scan différé après le démarrage, puis cadence
                    // configurable (documents.watchIntervalMin, 15 min par défaut).
                    tokio::time::sleep(std::time::Duration::from_secs(8)).await;
                    loop {
                        let _ = watched_folders::scan_enabled_folders(
                            &watch_state,
                            Some(&watch_handle),
                            None,
                        )
                        .await;
                        let interval = watched_folders::watch_interval_secs(&watch_state.db);
                        tokio::time::sleep(std::time::Duration::from_secs(interval)).await;
                    }
                });
            }
            {
                let speculative_db = state.db.clone();
                tauri::async_runtime::spawn(async move {
                    match speculative::prepare_aliases(speculative_db).await {
                        Ok(count) if count > 0 => {
                            eprintln!("SPECULATIVE_DECODING alias_préparés={count}");
                        }
                        Ok(_) => {}
                        Err(error) => {
                            eprintln!("SPECULATIVE_DECODING préparation ignorée : {error}");
                        }
                    }
                });
            }
            let mcp_state = state.clone();
            tauri::async_runtime::spawn(async move {
                if let Ok(servers) = mcp_state.db.list_mcp_servers() {
                    for server in servers.into_iter().filter(|server| server.enabled) {
                        let _ = commands_mcp::connect_server(&mcp_state, &server).await;
                    }
                }
            });
            tauri::async_runtime::spawn(async move {
                // Première passe rapide (santé + lecture) après le démarrage,
                // puis cadence configurée ; la boucle reste asynchrone et ne
                // bloque jamais l'interface.
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                loop {
                    state.connections.sync_all(&handle).await;
                    let interval = state
                        .db
                        .get_setting("connections.interval")
                        .ok()
                        .flatten()
                        .and_then(|value| value.parse::<u64>().ok())
                        .unwrap_or(120)
                        .clamp(30, 900);
                    tokio::time::sleep(std::time::Duration::from_secs(interval)).await;
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_sessions,
            get_session_summary,
            create_session,
            rename_session,
            session_set_pinned,
            session_set_archived,
            delete_session,
            list_messages,
            message_rag_sources,
            branch_session,
            send_message,
            stop_generation,
            regenerate,
            edit_message,
            ollama_models,
            export_session,
            conversation_archive_preview,
            conversation_archive_import,
            list_bots,
            create_bot,
            update_bot,
            delete_bot,
            restore_builtin_bots,
            bot_duplicate,
            bot_export,
            bot_import_preview,
            bot_import,
            bot_stats,
            bot_stats_list,
            set_session_bot,
            list_memories,
            add_memory,
            delete_memory,
            search_memories,
            bot_memories_list,
            bot_memory_update,
            bot_memory_toggle_pin,
            bot_memory_clear,
            search_messages,
            search_messages_hybrid,
            hardware_info,
            list_skills,
            create_skill,
            update_skill,
            duplicate_skill,
            delete_skill,
            restore_builtin_skills,
            restore_builtin_skill,
            preview_skill_url,
            import_skill_draft,
            web_search,
            web_fetch,
            list_mcp_servers,
            catalog_list,
            catalog_install,
            catalog_uninstall,
            connect_mcp_server,
            disconnect_mcp_server,
            call_mcp_tool,
            mcp_server_logs,
            save_mcp_server,
            delete_mcp_server,
            ingest_attachment,
            list_attachments,
            delete_attachment,
            attachment_text,
            paste_clipboard_image,
            save_text_file,
            resolve_mention_path,
            detect_agents,
            set_agent_enabled,
            set_agent_endpoint,
            custom_agents_list,
            custom_agent_save,
            custom_agent_delete,
            test_custom_agent,
            is_git_repo,
            start_fleet,
            missions_list,
            mission_detail,
            mission_cancel,
            mission_resume,
            mission_review_diff,
            mission_plan_preview,
            mission_preview_critique,
            mission_template_save,
            mission_template_update,
            mission_template_duplicate,
            mission_template_mark_used,
            mission_template_list,
            mission_template_delete,
            mission_requests_list,
            commands_scheduled::mission_schedule_list,
            commands_scheduled::mission_schedule_create,
            commands_scheduled::mission_schedule_cancel,
            commands_scheduled::mission_schedule_reschedule,
            mission_request_cancel,
            mission_request_retry,
            mission_start,
            mission_start_with_plan,
            mission_export_html,
            mission_create_pr,
            mission_impacted_tests,
            mission_lessons_list,
            mission_lesson_update,
            mission_lesson_delete,
            plugin_ui_views,
            plugin_ui_bundle,
            plugins_list,
            plugin_install,
            plugin_update,
            plugin_remove,
            profile_export,
            profile_preview,
            profile_import,
            list_agent_runs,
            list_fleet_tasks,
            list_fleet_replans,
            retry_fleet_task,
            get_agent_run,
            stop_agent_run,
            delete_agent_run,
            propose_fleet_merge,
            apply_fleet_merge,
            cleanup_fleet_merge,
            voice_status,
            list_piper_voices,
            dictate,
            speak,
            voice_conversation_start,
            voice_conversation_stop,
            voice_conversation_status,
            voice_interrupt,
            voice_push_transcript,
            voice_speak_text,
            voice_speak_stop,
            voice_speak_push,
            voice_speak_flush,
            list_provider_catalog,
            list_providers,
            create_provider,
            save_provider,
            delete_provider,
            prewarm_provider,
            test_provider,
            list_provider_models,
            list_all_models,
            toggle_model_pin,
            list_model_pins,
            compare::model_compare_start,
            compare::model_compare_cancel,
            compare::model_compare_save_session,
            ollama_manager::ollama_manager_status,
            ollama_manager::ollama_pull_start,
            ollama_manager::ollama_pull_cancel,
            ollama_manager::ollama_model_delete,
            ollama_manager::ollama_model_test,
            validate_planner_capability,
            get_settings,
            set_setting,
            get_working_dir,
            set_working_dir,
            commands_project::project_instructions_get,
            commands_project::project_instructions_save,
            list_recent_dirs,
            clear_working_dir,
            app_lock::app_lock_status,
            app_lock::app_lock_enable,
            app_lock::app_lock_disable,
            app_lock::app_lock_verify,
            db_stats,
            run_doctor,
            purge_attachments,
            cleanup_fleet_worktrees,
            set_integration_key,
            clear_integration_key,
            run_benchmark,
            export_data,
            connections_list,
            connection_get,
            connection_save_config,
            connection_set_enabled,
            connection_set_send_allowed,
            connection_set_token,
            connection_set_password,
            connection_test,
            connection_disconnect,
            connection_purge,
            connections_reevaluate,
            connection_oauth_start,
            connection_whatsapp_start,
            connection_whatsapp_stop,
            connection_events,
            checkpoint_latest,
            checkpoint_rollback,
            background_list,
            background_cancel,
            background_cancel_all,
            background_running,
            open_browser_preview,
            browser_current_url,
            quit_app,
            subagents_list,
            subagent_cancel,
            subagent_resume,
            subagent_start,
            subagent_templates_list,
            subagent_template_save,
            subagent_template_delete,
            subagent_templates_restore,
            subagent_max_parallel_get,
            subagent_max_parallel_set,
            subagent_profiles_list,
            subagent_profile_save,
            subagent_profile_delete,
            tools_catalog,
            prompts_list,
            prompt_save,
            prompt_delete,
            prompt_duplicate,
            prompts_export,
            prompts_import,
            automations_list,
            automation_get,
            automation_save,
            automation_webhook_info,
            automation_webhook_deliveries,
            automation_webhook_replay_failures,
            automation_webhook_deliveries_prune,
            automation_webhook_status,
            automation_webhook_restart,
            automation_webhook_test,
            automation_webhook_delivery_replay,
            automation_webhook_token_reset,
            automation_webhook_token_clear,
            automation_outgoing_token_status,
            automation_outgoing_token_set,
            automation_outgoing_token_clear,
            automation_outgoing_test,
            automation_delete,
            automation_set_enabled,
            automation_runs_list,
            automation_run_now,
            automation_cancel_run,
            automation_preview_cron,
            terminal_create,
            terminal_write,
            terminal_resize,
            terminal_close,
            terminal_cwd,
            resolve_tool_approval,
            resume_generation,
            list_tool_calls,
            commands_perf::perf_report,
            commands_perf::perf_export,
            approvals_list,
            approvals_revoke,
            approvals_revoke_all,
            approvals_set_blacklist,
            audit_events,
            audit_verify,
            audit_export,
            observability_metrics,
            audit_tool_calls,
            user_memory_list,
            user_memory_upsert,
            user_memory_delete,
            user_memory_toggle_pin,
            user_memory_clear,
            user_memory_set_enabled,
            session_injected_memories,
            cost_report,
            daily_budget_status,
            agent_reliability,
            check_update,
            download_update,
            install_update,
            polkit_agent_available,
            restart_app,
            export_artifact_png,
            export_conversation_pdf,
            documents_list,
            documents_ingest,
            documents_reindex,
            documents_delete,
            documents_search,
            documents_stats,
            documents_open_path,
            documents_chunk,
            documents_ingest_url,
            documents_watch_list,
            documents_watch_add,
            documents_watch_remove,
            documents_watch_set_enabled,
            documents_watch_scan,
            documents_tags_list,
            documents_set_tags,
            documents_bulk_tag,
            conversations_preview,
            conversations_import,
            open_external_url,
            export_backup,
            backup_inspect,
            backup_restore,
            backup_sync_status,
            backup_sync_publish,
            backup_sync_apply,
            backup_reencrypt,
            vault_status,
            vault_reencrypt,
            vault_local_reencrypt,
            vault_export,
            vault_inspect,
            vault_import,
            vault_local_save,
            vault_local_import,
            backup_age_identity_get,
            backup_age_identity_generate,
            backup_age_identity_export,
            backup_age_identity_import,
            data_doctor,
            support_report::support_report,
            storage::storage_report,
            storage::storage_purge,
            backup_compact,
            maintenance_snapshots_list,
            maintenance_snapshot_inspect,
            maintenance_snapshot_restore,
            maintenance_snapshot_export,
            maintenance_snapshot_delete,
            retention_preview,
            retention_purge,
            documents_delete_many,
            palette_search,
            server_status,
            server_start,
            server_stop,
            server_generate_token,
            server_clear_token,
            server_set_port,
            server_tools_catalog,
            server_tool_allowlist_get,
            server_tool_allowlist_set,
            images_generate,
            images_enhance_prompt,
            images_decline,
            images_jobs_list,
            images_job_cancel,
            images_list,
            images_models,
            images_providers,
            images_delete,
            images_favorite,
            images_export,
            images_export_zip,
            images_open,
            studio_list_dir,
            studio_search_files,
            studio_search_content,
            studio_replace_content,
            studio_read_file,
            studio_save_file,
            studio_apply_hunk,
            studio_git_available,
            studio_git_status,
            studio_git_log,
            studio_git_branches,
            studio_git_blame,
            studio_git_stash_list,
            studio_git_stash_push,
            studio_git_stash_pop,
            studio_git_diff,
            studio_git_stage,
            studio_git_unstage,
            studio_git_commit
        ])
        .run(tauri::generate_context!())
        .expect("impossible de démarrer GLM Desktop");
}
