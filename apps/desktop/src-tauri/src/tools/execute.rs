use super::*;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Durée de vie courte des caches grep/git : les mutations via nos outils
/// vident le cache immédiatement ; ce TTL couvre les modifications externes.
const VOLATILE_TOOL_CACHE_TTL: std::time::Duration = std::time::Duration::from_millis(1_500);

fn arguments_hash(arguments: &Value) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    arguments.to_string().hash(&mut hasher);
    hasher.finish()
}

fn path_mtime_ns(path: &Path) -> i128 {
    std::fs::metadata(path)
        .ok()
        .and_then(|metadata| metadata.modified().ok())
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos() as i128)
        .unwrap_or(0)
}

fn cached_tool_result(
    state: &AppState,
    key: &str,
    fingerprint: u64,
    max_age: Option<std::time::Duration>,
) -> Option<String> {
    let hit = (|| {
        let cache = state.tool_result_cache.lock().ok()?;
        let (cached_fingerprint, text, inserted) = cache.get(key)?;
        if *cached_fingerprint != fingerprint {
            return None;
        }
        if max_age.is_some_and(|limit| inserted.elapsed() > limit) {
            return None;
        }
        Some(text.clone())
    })();
    if hit.is_some() {
        crate::state::CacheCounters::inc(&state.cache_counters.tool_result_hits);
    } else {
        crate::state::CacheCounters::inc(&state.cache_counters.tool_result_misses);
    }
    hit
}

fn store_tool_result(state: &AppState, key: String, fingerprint: u64, text: &str) {
    if let Ok(mut cache) = state.tool_result_cache.lock() {
        if cache.len() >= 256 {
            cache.clear();
        }
        cache.insert(
            key,
            (fingerprint, text.to_string(), std::time::Instant::now()),
        );
    }
}

fn read_text_cached(
    state: &AppState,
    sandbox: &Sandbox,
    path: &str,
    sensitive_message: &str,
) -> Result<String, String> {
    ensure_not_sensitive(Some(sandbox), path, sensitive_message)?;
    let resolved = sandbox.resolve(path).map_err(|error| error.to_string())?;
    let signature = std::fs::metadata(&resolved).ok().map(|metadata| {
        let mtime = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_nanos() as i128)
            .unwrap_or(0);
        (mtime, metadata.len())
    });
    let cache_key = resolved.to_string_lossy().to_string();
    if let Some((mtime, size)) = signature {
        if let Ok(cache) = state.file_read_cache.lock() {
            if let Some((cached_mtime, cached_size, text)) = cache.get(&cache_key) {
                if *cached_mtime == mtime && *cached_size == size {
                    return Ok(text.clone());
                }
            }
        }
    }
    let text = sandbox.read_text(path).map_err(|error| error.to_string())?;
    if let Some((mtime, size)) = signature {
        if let Ok(mut cache) = state.file_read_cache.lock() {
            if cache.len() >= 256 {
                cache.clear();
            }
            cache.insert(cache_key, (mtime, size, text.clone()));
        }
    }
    Ok(text)
}

fn directory_cache_fingerprint(arguments: &Value, root: &Path) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    arguments_hash(arguments).hash(&mut hasher);
    path_mtime_ns(root).hash(&mut hasher);
    hasher.finish()
}

fn is_mutating_tool(name: &str) -> bool {
    matches!(
        name,
        "write_file"
            | "edit_file"
            | "append_file"
            | "apply_patch"
            | "run_command"
            | "run_shell"
            | "git_commit"
            | "git_branch"
            | "git_stash"
            | "delete_file"
            | "remove_file"
            | "move_file"
            | "copy_file"
            | "code_index"
    )
}

/// Refuse les fichiers sensibles, y compris lorsqu'ils sont atteints par un
/// lien symbolique ou un chemin relatif au sandbox.
fn ensure_not_sensitive(
    sandbox: Option<&Sandbox>,
    candidate: &str,
    message: &str,
) -> Result<(), String> {
    if glm_tools::security::is_sensitive_path(candidate) {
        return Err(message.to_string());
    }
    let base = match sandbox {
        Some(sandbox) => sandbox
            .resolve(candidate)
            .map_err(|error| error.to_string())?,
        None => PathBuf::from(candidate),
    };
    let mut probe = base.as_path();
    loop {
        match std::fs::symlink_metadata(probe) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    if let Ok(target) = std::fs::read_link(probe) {
                        let target = if target.is_absolute() {
                            target
                        } else {
                            probe
                                .parent()
                                .unwrap_or_else(|| std::path::Path::new("/"))
                                .join(target)
                        };
                        if glm_tools::security::is_sensitive_path(&target.to_string_lossy()) {
                            return Err(message.to_string());
                        }
                        if let Ok(canonical) = std::fs::canonicalize(&target) {
                            if glm_tools::security::is_sensitive_path(&canonical.to_string_lossy())
                            {
                                return Err(message.to_string());
                            }
                        }
                    }
                } else if let Ok(canonical) = std::fs::canonicalize(probe) {
                    if glm_tools::security::is_sensitive_path(&canonical.to_string_lossy()) {
                        return Err(message.to_string());
                    }
                }
                return Ok(());
            }
            Err(_) => match probe.parent() {
                Some(parent) if parent != probe => probe = parent,
                _ => return Ok(()),
            },
        }
    }
}

/// Politique d'outils par projet, lue dans `.glm/tool-policy.json` à la racine
/// du dossier de travail (ou du worktree de sous-agent courant).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectToolPolicy {
    #[serde(default)]
    pub deny_tools: Vec<String>,
    #[serde(default)]
    pub deny_shell_patterns: Vec<String>,
    #[serde(default)]
    pub allowed_paths: Vec<String>,
}

fn policy_root(state: &AppState) -> Option<PathBuf> {
    super::task_worktree()
        .or_else(|| super::working_directory(state))
        .map(PathBuf::from)
}

fn load_project_policy(root: &Path) -> Result<Option<ProjectToolPolicy>, String> {
    let path = root.join(".glm").join("tool-policy.json");
    let raw = match std::fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "Politique d'outils illisible ({}): {error}",
                path.display()
            ))
        }
    };
    serde_json::from_str::<ProjectToolPolicy>(&raw)
        .map(Some)
        .map_err(|error| format!("Politique d'outils invalide ({}): {error}", path.display()))
}

fn normalize_policy_path(path: &str) -> Result<PathBuf, String> {
    let mut normalized = PathBuf::new();
    for component in Path::new(path).components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                return Err("Chemin interdit par la politique du projet (..).".into())
            }
            std::path::Component::RootDir | std::path::Component::Prefix(_) => {}
            std::path::Component::Normal(part) => normalized.push(part),
        }
    }
    if normalized.as_os_str().is_empty() {
        return Err("Chemin vide interdit par la politique du projet.".into());
    }
    Ok(normalized)
}

pub(crate) fn validate_tool_policy(
    policy: &ProjectToolPolicy,
    tool: &str,
    arguments: &Value,
    root: &Path,
) -> Result<(), String> {
    if policy
        .deny_tools
        .iter()
        .any(|denied| denied.trim().eq_ignore_ascii_case(tool))
    {
        return Err(format!(
            "Outil interdit par la politique du projet (.glm/tool-policy.json) : {tool}."
        ));
    }
    if matches!(tool, "run_shell" | "run_command" | "run_tests") {
        if let Some(command) = arguments.get("command").and_then(Value::as_str) {
            let lowered = command.to_lowercase();
            for pattern in &policy.deny_shell_patterns {
                let pattern = pattern.trim();
                if !pattern.is_empty() && lowered.contains(&pattern.to_lowercase()) {
                    return Err(format!(
                        "Commande refusée par la politique du projet : motif interdit « {pattern} »."
                    ));
                }
            }
        }
    }
    if matches!(
        tool,
        "read_file" | "read_file_range" | "edit_file" | "write_file" | "append_file"
    ) {
        let Some(raw_path) = arguments.get("path").and_then(Value::as_str) else {
            return Ok(());
        };
        let normalized = normalize_policy_path(raw_path)?;
        if matches!(tool, "edit_file" | "write_file" | "append_file")
            && normalized
                .to_string_lossy()
                .replace('\\', "/")
                .ends_with(".glm/tool-policy.json")
        {
            return Err(
                "La politique d'outils du projet ne peut pas être modifiée par un outil.".into(),
            );
        }
        if !policy.allowed_paths.is_empty() {
            let allowed = policy.allowed_paths.iter().any(|entry| {
                normalize_policy_path(entry)
                    .map(|prefix| normalized.starts_with(prefix))
                    .unwrap_or(false)
            });
            if !allowed {
                let base = root
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("");
                let _ = base;
                return Err(format!(
                    "Chemin hors périmètre autorisé par la politique du projet : {raw_path}."
                ));
            }
        }
    }
    Ok(())
}

fn enforce_project_policy(state: &AppState, tool: &str, arguments: &Value) -> Result<(), String> {
    let Some(root) = policy_root(state) else {
        return Ok(());
    };
    let Some(policy) = load_project_policy(&root)? else {
        return Ok(());
    };
    validate_tool_policy(&policy, tool, arguments, &root)
}

/// Résultat d'un outil avec éventuel marquage anti-injection.
#[derive(Debug, Clone)]
pub struct ToolExecution {
    pub text: String,
    pub injection: Option<glm_tools::injection::InjectionVerdict>,
}

/// Exécute un outil et encapsule les contenus externes non fiables
/// (`web_fetch`, `rag_search`) dans un bloc étiqueté, avec détection
/// d'injection (le contenu original n'est jamais altéré).
pub async fn execute_detailed(
    state: &AppState,
    spec: &ToolSpec,
    arguments: &Value,
) -> Result<ToolExecution, String> {
    enforce_project_policy(state, spec.definition.name.as_str(), arguments)?;
    let raw = execute_raw(state, spec, arguments).await?;
    Ok(finalize_tool_execution(
        spec.definition.name.as_str(),
        arguments,
        raw,
    ))
}

/// Encapsule les résultats de sources externes et détecte les injections.
/// En mode log, le contenu original n'est jamais altéré : il est seulement
/// encadré par le préambule et les marqueurs non fiables.
pub(crate) fn finalize_tool_execution(name: &str, arguments: &Value, raw: String) -> ToolExecution {
    let capped: String = raw.chars().take(MAX_RESULT_CHARS).collect();
    let source = match name {
        "web_fetch" | "fetch_url" | "http_request" => Some(format!(
            "page web {}",
            arguments
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or("(URL inconnue)")
        )),
        "rag_search" => Some("bibliothèque de documents".to_string()),
        _ => None,
    };
    match source {
        Some(source) => {
            let verdict = glm_tools::injection::detect(&capped);
            let text = glm_tools::injection::wrap_untrusted(&source, &capped);
            ToolExecution {
                text,
                injection: verdict.detected.then_some(verdict),
            }
        }
        None => ToolExecution {
            text: capped,
            injection: None,
        },
    }
}

/// Exécute un outil et retourne son texte (les contenus externes restent
/// encapsulés dans le bloc non fiable).
pub async fn execute(
    state: &AppState,
    spec: &ToolSpec,
    arguments: &Value,
) -> Result<String, String> {
    execute_detailed(state, spec, arguments)
        .await
        .map(|execution| execution.text)
}

async fn execute_raw(
    state: &AppState,
    spec: &ToolSpec,
    arguments: &Value,
) -> Result<String, String> {
    let name = spec.definition.name.as_str();
    if is_mutating_tool(name) {
        state.invalidate_tool_result_cache();
    }
    if name == "code_search" {
        let cache_key = format!("code_search:{arguments}");
        let root = arguments
            .get("root")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(|| working_directory(state).map(PathBuf::from));
        let fingerprint = directory_cache_fingerprint(
            arguments,
            root.as_deref().unwrap_or_else(|| Path::new(".")),
        );
        if let Some(hit) = cached_tool_result(
            state,
            &cache_key,
            fingerprint,
            Some(VOLATILE_TOOL_CACHE_TTL),
        ) {
            return Ok(hit);
        }
        let result = execute_raw_inner(state, spec, arguments).await;
        if let Ok(text) = &result {
            store_tool_result(state, cache_key, fingerprint, text);
        }
        return result;
    }
    execute_raw_inner(state, spec, arguments).await
}

async fn execute_raw_inner(
    state: &AppState,
    spec: &ToolSpec,
    arguments: &Value,
) -> Result<String, String> {
    let name = spec.definition.name.as_str();
    let text = match name {
        "run_command" => return run_command(state, arguments).await,
        "search_tools" => {
            let registry = crate::tools::cached_definitions(state);
            crate::tool_router::search_result_semantic(&state.db, &registry, arguments).await
        }
        "read_file" => {
            let path = arguments
                .get("path")
                .and_then(Value::as_str)
                .ok_or("path manquant")?;
            let sandbox = sandbox_for(state)?;
            read_text_cached(
                state,
                &sandbox,
                path,
                "Fichier sensible protégé : accès interdit.",
            )?
        }
        "read_file_range" => {
            let path = arguments
                .get("path")
                .and_then(Value::as_str)
                .ok_or("path manquant")?;
            let sandbox = sandbox_for(state)?;
            let start = arguments
                .get("start_line")
                .and_then(Value::as_u64)
                .unwrap_or(1)
                .max(1) as usize;
            let end = arguments
                .get("end_line")
                .and_then(Value::as_u64)
                .unwrap_or(start as u64 + 199) as usize;
            let text = read_text_cached(
                state,
                &sandbox,
                path,
                "Fichier sensible protégé : accès interdit.",
            )?;
            let lines: Vec<&str> = text.lines().collect();
            let end = end.min(lines.len());
            if start > lines.len() {
                return Ok(format!("Fichier de {} lignes ; plage vide.", lines.len()));
            }
            (start..=end)
                .map(|number| format!("{number}: {}", lines[number - 1]))
                .collect::<Vec<_>>()
                .join("\n")
        }
        "list_files" => {
            let path = arguments.get("path").and_then(Value::as_str).unwrap_or(".");
            let root = sandbox_for(state)?
                .resolve(path)
                .map_err(|error| error.to_string())?;
            let cache_key = format!("list_files:{}:{arguments}", root.display());
            let fingerprint = directory_cache_fingerprint(arguments, &root);
            if let Some(hit) = cached_tool_result(
                state,
                &cache_key,
                fingerprint,
                Some(VOLATILE_TOOL_CACHE_TTL),
            ) {
                return Ok(hit);
            }
            let mut files = Vec::new();
            collect_files(&root, &root, &mut files, 0);
            let text = if files.is_empty() {
                "Aucun fichier.".to_string()
            } else {
                files.join("\n")
            };
            store_tool_result(state, cache_key, fingerprint, &text);
            text
        }
        "git_status" => {
            let cwd = working_directory(state).ok_or("Dossier de travail indisponible.")?;
            let cache_key = format!("git_status:{cwd}");
            let fingerprint = crate::tools::git::git_fingerprint(Path::new(&cwd));
            if let Some(hit) = cached_tool_result(
                state,
                &cache_key,
                fingerprint,
                Some(VOLATILE_TOOL_CACHE_TTL),
            ) {
                return Ok(hit);
            }
            let text = crate::tools::git::git_status(Path::new(&cwd))?;
            store_tool_result(state, cache_key, fingerprint, &text);
            text
        }
        "git_diff" => {
            let cwd = working_directory(state).ok_or("Dossier de travail indisponible.")?;
            let staged = arguments
                .get("staged")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let stat = arguments
                .get("stat")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let reference = arguments.get("ref").and_then(Value::as_str);
            let path = arguments.get("path").and_then(Value::as_str);
            let max_lines = arguments
                .get("max_lines")
                .and_then(Value::as_u64)
                .unwrap_or(300) as usize;
            let cache_key = format!("git_diff:{cwd}:{arguments}");
            let fingerprint = crate::tools::git::git_fingerprint(Path::new(&cwd));
            if let Some(hit) = cached_tool_result(
                state,
                &cache_key,
                fingerprint,
                Some(VOLATILE_TOOL_CACHE_TTL),
            ) {
                return Ok(hit);
            }
            let text = crate::tools::git::git_diff(
                Path::new(&cwd),
                staged,
                stat,
                reference,
                path,
                max_lines,
            )?;
            store_tool_result(state, cache_key, fingerprint, &text);
            text
        }
        "git_log" => {
            let cwd = working_directory(state).ok_or("Dossier de travail indisponible.")?;
            let limit = arguments.get("limit").and_then(Value::as_u64).unwrap_or(10) as usize;
            let reference = arguments.get("ref").and_then(Value::as_str);
            let path = arguments.get("path").and_then(Value::as_str);
            let cache_key = format!("git_log:{cwd}:{arguments}");
            let fingerprint = crate::tools::git::git_fingerprint(Path::new(&cwd));
            if let Some(hit) = cached_tool_result(
                state,
                &cache_key,
                fingerprint,
                Some(VOLATILE_TOOL_CACHE_TTL),
            ) {
                return Ok(hit);
            }
            let text = crate::tools::git::git_log(Path::new(&cwd), limit, reference, path)?;
            store_tool_result(state, cache_key, fingerprint, &text);
            text
        }
        "git_commit" => {
            let cwd = working_directory(state).ok_or("Dossier de travail indisponible.")?;
            let message = arguments
                .get("message")
                .and_then(Value::as_str)
                .ok_or("message manquant")?;
            let add_all = arguments
                .get("add_all")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            crate::tools::git::git_commit(Path::new(&cwd), message, add_all)?
        }
        "git_branch" => {
            let cwd = working_directory(state).ok_or("Dossier de travail indisponible.")?;
            let action = arguments
                .get("action")
                .and_then(Value::as_str)
                .unwrap_or("list");
            let name = arguments.get("name").and_then(Value::as_str);
            crate::tools::git::git_branch(Path::new(&cwd), action, name)?
        }
        "git_stash" => {
            let cwd = working_directory(state).ok_or("Dossier de travail indisponible.")?;
            let action = arguments
                .get("action")
                .and_then(Value::as_str)
                .unwrap_or("list");
            let message = arguments.get("message").and_then(Value::as_str);
            let include_untracked = arguments
                .get("include_untracked")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            crate::tools::git::git_stash(Path::new(&cwd), action, message, include_untracked)?
        }
        "apply_patch" => {
            let patch_text = arguments
                .get("patch")
                .and_then(Value::as_str)
                .ok_or("patch manquant")?;
            let dry_run = arguments
                .get("dry_run")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let patch_files = super::patch::parse_unified_patch(patch_text)?;
            let cwd = working_directory(state).ok_or("Dossier de travail indisponible.")?;
            let root = Path::new(&cwd);
            let policy = load_project_policy(root).ok().flatten();
            let sandbox = sandbox_for(state)?;
            let mut planned: Vec<(PathBuf, Option<String>, Option<String>, String)> = Vec::new();
            for file in &patch_files {
                let target = file
                    .target_path()
                    .ok_or_else(|| "Fichier de patch sans chemin.".to_string())?;
                super::patch::safe_patch_path(target)?;
                let normalized = target.trim_start_matches("./").replace('\\', "/");
                if normalized == ".glm/tool-policy.json"
                    || normalized.ends_with("/.glm/tool-policy.json")
                {
                    return Err(
                        "La politique d'outils du projet ne peut pas être modifiée par apply_patch."
                            .into(),
                    );
                }
                if let Some(policy) = &policy {
                    if policy
                        .deny_tools
                        .iter()
                        .any(|denied| denied.trim().eq_ignore_ascii_case("apply_patch"))
                    {
                        return Err(
                            "Outil interdit par la politique du projet : apply_patch.".into()
                        );
                    }
                    if !policy.allowed_paths.is_empty()
                        && !policy.allowed_paths.iter().any(|prefix| {
                            normalize_policy_path(target)
                                .map(|path| path.starts_with(prefix))
                                .unwrap_or(false)
                        })
                    {
                        return Err(format!(
                            "Chemin hors périmètre autorisé par la politique du projet : {target}."
                        ));
                    }
                }
                ensure_not_sensitive(
                    Some(&sandbox),
                    target,
                    "Fichier sensible protégé : accès interdit.",
                )?;
                let resolved = sandbox.resolve(target).map_err(|error| error.to_string())?;
                let original = if file.is_add() {
                    if resolved.exists() {
                        return Err(format!("Ajout de {target} : le fichier existe déjà."));
                    }
                    None
                } else {
                    Some(
                        std::fs::read_to_string(&resolved)
                            .map_err(|error| format!("Lecture de {target} impossible : {error}"))?,
                    )
                };
                let new_content = super::patch::apply_file_patch(original.as_deref(), file)?;
                let label = if file.is_add() {
                    "ajout".to_string()
                } else if file.is_delete() {
                    "suppression".to_string()
                } else {
                    format!("{} hunk(s)", file.hunks.len())
                };
                planned.push((
                    resolved,
                    original,
                    new_content,
                    format!("{target} ({label})"),
                ));
            }
            if dry_run {
                let labels = planned
                    .iter()
                    .map(|(_, _, _, label)| format!("- {label}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                format!(
                    "Patch valide (dry-run, aucun fichier modifié) : {}\n{labels}",
                    planned.len()
                )
            } else {
                let mut written: Vec<(PathBuf, Option<String>)> = Vec::new();
                let result = (|| -> Result<(), String> {
                    for (resolved, original, new_content, label) in &planned {
                        match new_content {
                            Some(content) => {
                                if let Some(parent) = resolved.parent() {
                                    std::fs::create_dir_all(parent)
                                        .map_err(|error| format!("{label} : {error}"))?;
                                }
                                std::fs::write(resolved, content)
                                    .map_err(|error| format!("Écriture {label} : {error}"))?;
                                written.push((resolved.clone(), original.clone()));
                            }
                            None => {
                                std::fs::remove_file(resolved)
                                    .map_err(|error| format!("Suppression {label} : {error}"))?;
                                written.push((resolved.clone(), original.clone()));
                            }
                        }
                    }
                    Ok(())
                })();
                if let Err(error) = result {
                    for (resolved, original) in written.iter().rev() {
                        match original {
                            Some(content) => {
                                let _ = std::fs::write(resolved, content);
                            }
                            None => {
                                let _ = std::fs::remove_file(resolved);
                            }
                        }
                    }
                    return Err(format!(
                        "Échec d'application du patch, rollback effectué : {error}"
                    ));
                }
                let labels = planned
                    .iter()
                    .map(|(_, _, _, label)| format!("- {label}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                format!(
                    "Patch appliqué atomiquement : {} fichier(s)\n{labels}",
                    planned.len()
                )
            }
        }
        "run_tests" => {
            let cwd = working_directory(state).ok_or("Dossier de travail indisponible.")?;
            let cwd_path = PathBuf::from(&cwd);
            let explicit = arguments
                .get("command")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string);
            let command = match explicit {
                Some(command) => command,
                None => super::test_runner::detect_test_command(&cwd_path).ok_or_else(|| {
                    "Aucune commande de test détectée (Cargo.toml, package.json, pytest, go.mod) : fournissez command.".to_string()
                })?,
            };
            let timeout_secs = arguments
                .get("timeout")
                .and_then(Value::as_u64)
                .unwrap_or(120)
                .clamp(5, 600);
            let sandbox = shell_sandbox_for(state)?;
            let mut process =
                tokio::process::Command::from(sandbox.sandboxed_shell(&command, false));
            process
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .kill_on_drop(true);
            let output = tokio::time::timeout(
                std::time::Duration::from_secs(timeout_secs),
                process.output(),
            )
            .await
            .map_err(|_| format!("Tests interrompus après {timeout_secs} s (timeout)."))?
            .map_err(|error| format!("Exécution des tests impossible : {error}"))?;
            let stdout = String::from_utf8_lossy(&output.stdout).to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            let exit_code = output.status.code().unwrap_or(-1);
            let summary = super::test_runner::parse_test_output(
                &command,
                output.status.success(),
                exit_code,
                &stdout,
                &stderr,
            );
            let excerpt = if stderr.trim().is_empty() {
                stdout
            } else if stdout.trim().is_empty() {
                stderr
            } else {
                format!("{stdout}\n{stderr}")
            };
            super::test_runner::format_summary(&summary, &excerpt)
        }
        "grep_search" => {
            let pattern = arguments
                .get("pattern")
                .and_then(Value::as_str)
                .ok_or("pattern manquant")?;
            let base = arguments.get("path").and_then(Value::as_str).unwrap_or(".");
            let regex =
                regex::Regex::new(pattern).map_err(|error| format!("Regex invalide : {error}"))?;
            let root = sandbox_for(state)?
                .resolve(base)
                .map_err(|error| error.to_string())?;
            // Cache par arguments + mtime/naissance du dossier racine ; les
            // outils mutants vident le cache et un TTL court couvre le reste.
            let cache_key = format!("grep_search:{}:{arguments}", root.display());
            let fingerprint = {
                use std::collections::hash_map::DefaultHasher;
                use std::hash::{Hash, Hasher};
                let mut hasher = DefaultHasher::new();
                arguments_hash(arguments).hash(&mut hasher);
                path_mtime_ns(&root).hash(&mut hasher);
                hasher.finish()
            };
            if let Some(hit) = cached_tool_result(
                state,
                &cache_key,
                fingerprint,
                Some(VOLATILE_TOOL_CACHE_TTL),
            ) {
                return Ok(hit);
            }
            let mut results = Vec::new();
            grep_files(&root, &root, &regex, &mut results, 0);
            let text = if results.is_empty() {
                "Aucun résultat.".to_string()
            } else {
                results.join("\n")
            };
            store_tool_result(state, cache_key, fingerprint, &text);
            text
        }
        "code_index" => {
            let root_arg = arguments
                .get("path")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty());
            let root = match root_arg {
                Some(raw) => {
                    let candidate = PathBuf::from(raw);
                    if candidate.is_absolute() {
                        candidate
                    } else if let Some(base) = working_directory(state) {
                        PathBuf::from(base).join(candidate)
                    } else {
                        candidate
                    }
                }
                None => PathBuf::from(
                    working_directory(state).ok_or("Dossier de travail introuvable.")?,
                ),
            };
            let force = arguments
                .get("force")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let db = state.db.clone();
            let outcome = tokio::task::spawn_blocking(move || {
                crate::code_index::index_repository(&db, &root, force)
            })
            .await
            .map_err(|error| format!("Indexation du code interrompue : {error}"))??;
            format!(
                "Index syntaxique à jour pour {} : {} fichier(s) indexé(s), {} inchangé(s), {} supprimé(s), {} symbole(s), {} import(s), {} appel(s).",
                outcome.root,
                outcome.files_indexed,
                outcome.files_unchanged,
                outcome.files_removed,
                outcome.symbols,
                outcome.imports,
                outcome.calls
            )
        }
        "code_search" => {
            let query = arguments
                .get("query")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            let relation = arguments
                .get("relation")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .unwrap_or("symbols");
            let kind = arguments
                .get("kind")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty());
            let limit = arguments
                .get("limit")
                .and_then(Value::as_u64)
                .map(|value| value.clamp(1, 100) as u32)
                .unwrap_or(25);
            let root = match arguments
                .get("root")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                Some(raw) => std::fs::canonicalize(raw)
                    .ok()
                    .map(|path| path.to_string_lossy().into_owned()),
                None => working_directory(state)
                    .and_then(|raw| std::fs::canonicalize(raw).ok())
                    .map(|path| path.to_string_lossy().into_owned()),
            };
            if let Some(root_key) = root.as_deref() {
                let already_indexed = state
                    .db
                    .code_files_for_root(root_key)
                    .map(|files| !files.is_empty())
                    .unwrap_or(false);
                let root_path = PathBuf::from(root_key);
                let is_git = Command::new("git")
                    .arg("-C")
                    .arg(&root_path)
                    .args(["rev-parse", "--is-inside-work-tree"])
                    .output()
                    .map(|output| output.status.success())
                    .unwrap_or(false);
                if !already_indexed && is_git {
                    let db = state.db.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        crate::code_index::index_repository(&db, &root_path, false)
                    })
                    .await;
                }
            }
            if relation == "semantic" {
                if query.is_empty() {
                    return Err("query requise pour semantic.".into());
                }
                crate::code_index::format_semantic_symbols(
                    &state.db,
                    root.as_deref(),
                    query,
                    limit,
                )?
            } else if relation == "ask" {
                if query.is_empty() {
                    return Err("query (question) requise pour ask.".into());
                }
                crate::code_index::format_repo_ask(&state.db, root.as_deref(), query, limit)?
            } else if relation == "snippet" {
                if query.is_empty() {
                    return Err("query (nom du symbole) requise pour snippet.".into());
                }
                let max_lines = arguments
                    .get("max_lines")
                    .and_then(Value::as_u64)
                    .map(|value| value.clamp(5, 120) as u32)
                    .unwrap_or(40);
                crate::code_index::format_symbol_snippet(
                    &state.db,
                    root.as_deref(),
                    query,
                    limit,
                    max_lines,
                )?
            } else if relation == "file" {
                if query.is_empty() {
                    return Err("query (chemin ou nom de fichier) requise pour file.".into());
                }
                crate::code_index::format_file_outline(&state.db, root.as_deref(), query, limit)?
            } else if relation == "references" {
                if query.is_empty() {
                    return Err("query (nom du symbole) requise pour references.".into());
                }
                crate::code_index::format_symbol_references(
                    &state.db,
                    root.as_deref(),
                    query,
                    limit,
                )?
            } else if relation == "context" {
                if query.is_empty() {
                    return Err("query (nom du symbole) est requis pour context.".into());
                }
                crate::code_index::format_symbol_context(&state.db, root.as_deref(), query, limit)?
            } else if relation == "impact" {
                if query.is_empty() {
                    return Err("query (nom du symbole) est requis pour impact.".into());
                }
                let depth = arguments
                    .get("depth")
                    .and_then(Value::as_u64)
                    .map(|value| value.clamp(1, 5) as u32)
                    .unwrap_or(3);
                crate::code_index::format_impact(&state.db, root.as_deref(), query, depth)?
            } else if matches!(relation, "callers" | "callees") {
                if query.is_empty() {
                    return Err("query (nom du symbole) est requis pour callers/callees.".into());
                }
                let calls = state
                    .db
                    .code_search_calls(root.as_deref(), query, relation, limit)
                    .map_err(|error| error.to_string())?;
                crate::code_index::format_calls_resolved(
                    &state.db,
                    root.as_deref(),
                    &calls,
                    relation,
                )
            } else if relation == "imports" {
                let imports = state
                    .db
                    .code_search_imports(root.as_deref(), query, limit)
                    .map_err(|error| error.to_string())?;
                crate::code_index::format_imports(&imports)
            } else {
                let symbols = state
                    .db
                    .code_search_symbols(root.as_deref(), query, kind, limit)
                    .map_err(|error| error.to_string())?;
                crate::code_index::format_symbols(&symbols)
            }
        }
        "edit_file" => {
            let path = arguments
                .get("path")
                .and_then(Value::as_str)
                .ok_or("path manquant")?;
            let old = arguments
                .get("old_string")
                .and_then(Value::as_str)
                .ok_or("old_string manquant")?;
            let new = arguments
                .get("new_string")
                .and_then(Value::as_str)
                .ok_or("new_string manquant")?;
            if old.is_empty() {
                return Err("old_string vide : remplacement refusé.".into());
            }
            let sandbox = sandbox_for(state)?;
            ensure_not_sensitive(
                Some(&sandbox),
                path,
                "Fichier sensible protégé : accès interdit.",
            )?;
            let text = sandbox.read_text(path).map_err(|error| error.to_string())?;
            let occurrences = text.matches(old).count();
            if occurrences == 0 {
                return Err("Chaîne introuvable dans le fichier.".into());
            }
            if occurrences > 1 {
                return Err(format!(
                    "Chaîne ambiguë : {occurrences} occurrences. Ajoutez du contexte pour la rendre unique."
                ));
            }
            let updated = text.replacen(old, new, 1);
            sandbox
                .write_text(path, &updated)
                .map_err(|error| error.to_string())?;
            format!("Fichier modifié : {path}")
        }
        "list_directory" => {
            let path = arguments.get("path").and_then(Value::as_str).unwrap_or(".");
            let sandbox = sandbox_for(state)?;
            let resolved = sandbox.resolve(path).map_err(|error| error.to_string())?;
            let cache_key = format!("list_directory:{}:{arguments}", resolved.display());
            let fingerprint = {
                use std::collections::hash_map::DefaultHasher;
                use std::hash::{Hash, Hasher};
                let mut hasher = DefaultHasher::new();
                resolved.to_string_lossy().hash(&mut hasher);
                path_mtime_ns(&resolved).hash(&mut hasher);
                hasher.finish()
            };
            if let Some(hit) = cached_tool_result(state, &cache_key, fingerprint, None) {
                return Ok(hit);
            }
            let entries = sandbox.list_dir(path).map_err(|error| error.to_string())?;
            let text = entries
                .into_iter()
                .map(|entry| {
                    format!(
                        "{} {}{}",
                        if entry.is_dir { "[DIR]" } else { "[FILE]" },
                        entry.name,
                        if entry.is_dir {
                            String::new()
                        } else {
                            format!(" ({} o)", entry.size)
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            store_tool_result(state, cache_key, fingerprint, &text);
            text
        }
        "write_file" => {
            let path = arguments
                .get("path")
                .and_then(Value::as_str)
                .ok_or("path manquant")?;
            let content = arguments
                .get("content")
                .and_then(Value::as_str)
                .ok_or("content manquant")?;
            let sandbox = sandbox_for(state)?;
            ensure_not_sensitive(
                Some(&sandbox),
                path,
                "Fichier sensible protégé : écriture interdite.",
            )?;
            let written = sandbox
                .write_text(path, content)
                .map_err(|error| error.to_string())?;
            format!("Fichier écrit : {}", written.to_string_lossy())
        }
        "append_file" => {
            let path = arguments
                .get("path")
                .and_then(Value::as_str)
                .ok_or("path manquant")?;
            let content = arguments
                .get("content")
                .and_then(Value::as_str)
                .ok_or("content manquant")?;
            let sandbox = sandbox_for(state)?;
            ensure_not_sensitive(
                Some(&sandbox),
                path,
                "Fichier sensible protégé : accès interdit.",
            )?;
            let existing = match sandbox.read_text(path) {
                Ok(text) => text,
                Err(glm_tools::ToolError::Io(error))
                    if error.kind() == std::io::ErrorKind::NotFound =>
                {
                    String::new()
                }
                Err(error) => return Err(error.to_string()),
            };
            let mut updated = existing;
            if !updated.is_empty() && !updated.ends_with('\n') {
                updated.push('\n');
            }
            updated.push_str(content);
            if !updated.ends_with('\n') {
                updated.push('\n');
            }
            sandbox
                .write_text(path, &updated)
                .map_err(|error| error.to_string())?;
            let total_lines = updated.lines().count();
            format!("Ajouté à {path} ({total_lines} lignes au total).")
        }
        "directory_tree" => {
            let path = arguments.get("path").and_then(Value::as_str).unwrap_or(".");
            let max_depth = arguments
                .get("max_depth")
                .and_then(Value::as_u64)
                .unwrap_or(3)
                .clamp(1, 8) as usize;
            let root = sandbox_for(state)?
                .resolve(path)
                .map_err(|error| error.to_string())?;
            let cache_key = format!("directory_tree:{}:{arguments}", root.display());
            let fingerprint = directory_cache_fingerprint(arguments, &root);
            if let Some(hit) = cached_tool_result(
                state,
                &cache_key,
                fingerprint,
                Some(VOLATILE_TOOL_CACHE_TTL),
            ) {
                return Ok(hit);
            }
            let mut lines = Vec::new();
            tree_lines(&root, "", &mut lines, 0, max_depth);
            let text = if lines.is_empty() {
                "Dossier vide ou introuvable.".to_string()
            } else {
                lines.join("\n")
            };
            store_tool_result(state, cache_key, fingerprint, &text);
            text
        }
        "find_file" => {
            let target = arguments
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("name manquant")?;
            let base = arguments.get("path").and_then(Value::as_str).unwrap_or(".");
            let limit = arguments
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(30)
                .clamp(1, 200) as usize;
            let root = sandbox_for(state)?
                .resolve(base)
                .map_err(|error| error.to_string())?;
            let cache_key = format!("find_file:{}:{arguments}", root.display());
            let fingerprint = directory_cache_fingerprint(arguments, &root);
            if let Some(hit) = cached_tool_result(
                state,
                &cache_key,
                fingerprint,
                Some(VOLATILE_TOOL_CACHE_TTL),
            ) {
                return Ok(hit);
            }
            let mut found = Vec::new();
            find_files_by_name(
                &root,
                &root,
                &target.to_lowercase(),
                &mut found,
                limit.min(MAX_LISTED_FILES),
                0,
            );
            let text = if found.is_empty() {
                format!("Aucun fichier nommé « {target} » trouvé.")
            } else {
                found.join("\n")
            };
            store_tool_result(state, cache_key, fingerprint, &text);
            text
        }
        "count_lines" => {
            let path = arguments
                .get("path")
                .and_then(Value::as_str)
                .ok_or("path manquant")?;
            let sandbox = sandbox_for(state)?;
            let text = read_text_cached(
                state,
                &sandbox,
                path,
                "Fichier sensible protégé : accès interdit.",
            )?;
            let lines = text.lines().count();
            let empty = text.lines().filter(|line| line.trim().is_empty()).count();
            let chars = text.chars().count();
            format!("{path} : {lines} ligne(s), {empty} vide(s), {chars} caractère(s).")
        }
        "list_processes" => {
            let limit = arguments
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(20)
                .clamp(1, 100) as usize;
            let output = std::process::Command::new("ps")
                .args(["-eo", "pid,pcpu,pmem,comm", "--sort=-pcpu"])
                .output()
                .map_err(|error| format!("ps : {error}"))?;
            if !output.status.success() {
                return Err(format!(
                    "ps a échoué : {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }
            let stdout = String::from_utf8_lossy(&output.stdout);
            let mut rows = stdout
                .lines()
                .skip(1)
                .filter(|line| !line.trim().is_empty());
            let mut text = String::from("PID  CPU%  MEM%  COMMANDE");
            for row in rows.by_ref().take(limit) {
                let fields: Vec<&str> = row.split_whitespace().collect();
                if fields.len() >= 4 {
                    text.push_str(&format!(
                        "\n{}  {}  {}  {}",
                        fields[0],
                        fields[1],
                        fields[2],
                        fields[3..].join(" ")
                    ));
                } else {
                    text.push('\n');
                    text.push_str(row.trim());
                }
            }
            text
        }
        "http_request" => {
            let url = arguments
                .get("url")
                .and_then(Value::as_str)
                .ok_or("url manquante")?;
            let max_chars = arguments
                .get("max_chars")
                .and_then(Value::as_u64)
                .unwrap_or(4000)
                .clamp(200, 40_000) as usize;
            let page = web::fetch_page_with_limit(state, url, Some(max_chars)).await?;
            let title = if page.title.trim().is_empty() {
                "(sans titre)"
            } else {
                page.title.trim()
            };
            let mut report = format!(
                "URL : {}\nTitre : {title}\nSource : {}{}\n\n",
                page.url,
                page.source,
                if page.truncated { " (tronqué)" } else { "" }
            );
            report.extend(page.text.chars().take(max_chars));
            report
        }
        "run_shell" => {
            let command = arguments
                .get("command")
                .and_then(Value::as_str)
                .ok_or("command manquante")?;
            let output = shell_sandbox_for(state)?
                .run_shell(command, false, true)
                .map_err(|error| error.to_string())?;
            format!(
                "code {}\n{}{}",
                output.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            )
        }
        "save_memory" => {
            let kind = arguments
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("user");
            let content = arguments
                .get("content")
                .and_then(Value::as_str)
                .ok_or("content manquant")?
                .trim();
            if content.is_empty() {
                return Err("Mémoire vide.".into());
            }
            let category = match kind {
                "project" => "project",
                "lesson" | "error" | "correction" => "correction",
                _ => "preference",
            };
            let item = state
                .db
                .user_memory_upsert(content, category, 4, "agent")
                .map_err(|error| error.to_string())?;
            crate::memory::spawn_embedding(state.db.clone(), item.id, item.content);
            format!("Mémoire {kind} enregistrée.")
        }
        "spawn_subagent" => {
            let task = arguments
                .get("task_description")
                .and_then(Value::as_str)
                .ok_or("task_description manquant")?;
            let worktree = arguments
                .get("worktree_path")
                .and_then(Value::as_str)
                .ok_or("worktree_path manquant")?;
            let app = state
                .app_handle
                .lock()
                .ok()
                .and_then(|value| value.clone())
                .ok_or("Application indisponible.")?;
            let parent = state
                .active_session
                .lock()
                .ok()
                .and_then(|value| value.clone())
                .unwrap_or_default();
            let view = state.subagents.spawn(
                app,
                state.clone(),
                parent,
                task.to_string(),
                worktree.to_string(),
                arguments
                    .get("template")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                arguments
                    .get("profile")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            )?;
            format!(
                "Sous-agent {} lancé (statut {}, branche {}). Utilise wait_subagent avec cet id pour récupérer son rapport.",
                view.id, view.status, view.branch
            )
        }
        "plan_mission" => {
            let mission = arguments
                .get("mission")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("mission manquante")?;
            if mission.chars().count() > 8_000 {
                return Err("Mission trop longue (8000 caractères maximum).".into());
            }
            let constraints = arguments
                .get("constraints")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty());
            let mut objective = mission.to_string();
            if let Some(constraints) = constraints {
                if constraints.chars().count() > 4_000 {
                    return Err("Contraintes trop longues (4000 caractères maximum).".into());
                }
                objective.push_str("\n\nContraintes :\n");
                objective.push_str(constraints);
            }
            let repo = working_directory(state).ok_or("Dossier de travail introuvable.")?;
            let plan = crate::missions::plan(state, &objective, &repo).await?;
            crate::missions::format_plan(state, &plan)
        }
        "verify_mission" => {
            let mission = arguments
                .get("mission")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("mission manquante")?;
            if mission.chars().count() > 8_000 {
                return Err("Mission trop longue (8000 caractères maximum).".into());
            }
            let acceptance = arguments
                .get("acceptance")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("acceptance manquante")?;
            if acceptance.chars().count() > 4_000 {
                return Err("Critères d'acceptation trop longs (4000 caractères maximum).".into());
            }
            let subagent_ids: Vec<String> = arguments
                .get("subagent_ids")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let worktree_path = arguments
                .get("worktree_path")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty());
            let notes = arguments.get("notes").and_then(Value::as_str);
            let evidence =
                crate::missions::collect_evidence(state, &subagent_ids, worktree_path, notes)
                    .await?;
            let verification =
                crate::missions::verify(state, mission, acceptance, &evidence).await?;
            crate::missions::format_verification(&verification)
        }
        "run_mission" => {
            let mission = arguments
                .get("mission")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("mission manquante")?;
            if mission.chars().count() > 8_000 {
                return Err("Mission trop longue (8000 caractères maximum).".into());
            }
            let acceptance = arguments
                .get("acceptance")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("acceptance manquante")?;
            if acceptance.chars().count() > 4_000 {
                return Err("Critères d'acceptation trop longs (4000 caractères maximum).".into());
            }
            let constraints = arguments
                .get("constraints")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty());
            let mut objective = mission.to_string();
            if let Some(constraints) = constraints {
                if constraints.chars().count() > 4_000 {
                    return Err("Contraintes trop longues (4000 caractères maximum).".into());
                }
                objective.push_str("\n\nContraintes :\n");
                objective.push_str(constraints);
            }
            let verify_command = arguments
                .get("verify_command")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty());
            if let Some(command) = verify_command {
                if command.chars().count() > 2_000 {
                    return Err("Commande de vérification trop longue (2000 caractères).".into());
                }
            }
            let budget_usd = arguments
                .get("budget_usd")
                .and_then(Value::as_f64)
                .filter(|value| value.is_finite() && *value > 0.0);
            if let Some(budget) = budget_usd {
                if budget > 10_000.0 {
                    return Err("budget_usd trop élevé (10 000 $ maximum).".into());
                }
            }
            let app = state
                .app_handle
                .lock()
                .ok()
                .and_then(|value| value.clone())
                .ok_or("Application indisponible.")?;
            let repo = working_directory(state).ok_or("Dossier de travail introuvable.")?;
            let manager = state.missions.clone();
            let started = manager
                .start(
                    app,
                    state.clone(),
                    objective,
                    acceptance.to_string(),
                    verify_command.map(str::to_string),
                    repo,
                    budget_usd,
                )
                .await?;
            let mut roles: Vec<String> = started
                .tasks
                .iter()
                .map(|task| task.agent_id.clone())
                .collect();
            roles.sort();
            roles.dedup();
            format!(
                "Mission {} lancée en arrière-plan.\nTâches : {} | rôles : {}\nWorktree d'intégration : {} (branche {})\nVérification déterministe : {}\nSuis la mission avec mission_status ou wait_mission (mission_id = {}).",
                started.id,
                started.tasks.len(),
                roles.join(", "),
                started.integration_worktree,
                started.integration_branch,
                started
                    .verify_command
                    .as_deref()
                    .unwrap_or("aucune commande configurée"),
                started.id
            )
        }
        "mission_status" => {
            let mission_id = arguments
                .get("mission_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("mission_id manquant")?;
            let mission = state
                .missions
                .get(mission_id)
                .ok_or("Mission introuvable.")?;
            crate::mission_runtime::format_mission_with_cost(&state.db, &mission)
        }
        "wait_mission" => {
            let mission_id = arguments
                .get("mission_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("mission_id manquant")?;
            let timeout = arguments
                .get("timeout")
                .and_then(Value::as_u64)
                .unwrap_or(300)
                .clamp(1, 600);
            let mission = state
                .missions
                .wait(mission_id, timeout)
                .await
                .ok_or("Mission introuvable.")?;
            crate::mission_runtime::format_mission_with_cost(&state.db, &mission)
        }
        "list_missions" => {
            let missions = state.missions.list();
            crate::mission_runtime::format_mission_list(&missions)
        }
        "consult_bot" => {
            let bot_ref = arguments
                .get("bot")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("bot manquant")?;
            let task = arguments
                .get("task")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("task manquante")?;
            if task.chars().count() > 8_000 {
                return Err("Question de consultation limitée à 8000 caractères.".into());
            }
            let bot = crate::subagents::resolve_bot(&state.db, bot_ref)?;
            let parent = state
                .active_session
                .lock()
                .ok()
                .and_then(|value| value.clone())
                .unwrap_or_default();
            if !parent.trim().is_empty() {
                if let Ok(session) = state.db.require_session(&parent) {
                    if session.bot_id == bot.id {
                        return Err(format!(
                            "Le bot compagnon « {} » ne peut pas se consulter lui-même.",
                            bot.name
                        ));
                    }
                }
            }
            let (provider_id, model) = state
                .active_model
                .lock()
                .ok()
                .and_then(|value| value.clone())
                .ok_or("Modèle actif introuvable pour la consultation.")?;
            let provider = crate::commands_providers::resolve_provider_cached(state, &provider_id)?;
            let memories = if bot.memory_enabled {
                state
                    .db
                    .search_memories(task, Some(&bot.id), 5)
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let context = crate::task_engine::shared_session_context(&state.db, &parent, 4_000);
            let sampling = glm_llm::SamplingOptions {
                temperature: bot.temperature,
                top_p: bot.top_p,
                max_tokens: bot.max_tokens.or(Some(1_200)),
                ..glm_llm::SamplingOptions::default()
            };
            let result = crate::task_engine::consult_role(
                provider,
                &model,
                crate::task_engine::ConsultRequest {
                    bot: &bot,
                    memories: &memories,
                    task,
                    context: context.as_deref(),
                    sampling,
                },
            )
            .await?;
            format!(
                "Consultation rapide de « {} » ({model}) :\n{}",
                bot.name, result.text
            )
        }
        "wait_subagent" => {
            let id = arguments
                .get("subagent_id")
                .and_then(Value::as_str)
                .ok_or("subagent_id manquant")?;
            let timeout = arguments
                .get("timeout")
                .and_then(Value::as_u64)
                .unwrap_or(300);
            let view = state
                .subagents
                .wait(id, timeout)
                .await
                .ok_or("Sous-agent introuvable.")?;
            let label = match view.template_name.as_deref() {
                Some(name) if !name.trim().is_empty() => format!("Tâche {name} ({id})"),
                _ => format!("Tâche {id}"),
            };
            format!(
                "{label} — {}\nBranche : {}\nFichiers : {} (+{} −{})\nRapport :\n{}\nDiff :\n{}",
                view.status,
                view.branch,
                view.files_changed,
                view.insertions,
                view.deletions,
                view.report.chars().take(8000).collect::<String>(),
                view.diff.chars().take(8000).collect::<String>()
            )
        }
        "subagent_status" => {
            let id = arguments
                .get("subagent_id")
                .and_then(Value::as_str)
                .ok_or("subagent_id manquant")?;
            let view = state
                .subagents
                .get(id)
                .await
                .ok_or("Sous-agent introuvable.")?;
            format!(
                "Sous-agent {} — {}\nWorktree : {}\nSortie récente :\n{}",
                id,
                view.status,
                view.worktree,
                view.output
                    .chars()
                    .rev()
                    .take(4000)
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect::<String>()
            )
        }
        "cancel_subagent" => {
            let id = arguments
                .get("subagent_id")
                .and_then(Value::as_str)
                .ok_or("subagent_id manquant")?;
            if state.subagents.cancel(id) {
                format!("Sous-agent {id} arrêté.")
            } else {
                "Sous-agent déjà terminé ou introuvable.".to_string()
            }
        }
        "rollback_to_checkpoint" => {
            let session = state
                .active_session
                .lock()
                .ok()
                .and_then(|value| value.clone())
                .ok_or("Session active introuvable.")?;
            let checkpoint = crate::checkpoints::latest(&session, state)
                .ok_or("Aucun checkpoint pour cette session.")?;
            if checkpoint.rolled_back {
                return Err("Ce checkpoint a déjà été restauré.".into());
            }
            crate::checkpoints::rollback(state, &checkpoint)?
        }
        "create_worktree" => {
            let repo = arguments
                .get("repo")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| working_directory(state))
                .ok_or("Dépôt introuvable.")?;
            let name = arguments
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("experiment");
            let run_id = format!(
                "{}-{}",
                name.replace(
                    |character: char| !character.is_alphanumeric() && character != '-',
                    "-"
                ),
                uuid::Uuid::new_v4()
            );
            let worktree = glm_agents::prepare_worktree(std::path::Path::new(&repo), &run_id)
                .map_err(|error| error.to_string())?;
            format!(
                "Worktree créé : {} (branche {})",
                worktree.path.to_string_lossy(),
                worktree.branch
            )
        }
        "merge_worktree" => {
            let repo = arguments
                .get("repo")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| working_directory(state))
                .ok_or("Dépôt introuvable.")?;
            let branch = arguments
                .get("branch")
                .and_then(Value::as_str)
                .ok_or("branch manquante")?;
            let message = arguments
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Fusion expérience agent");
            let output = std::process::Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(["merge", "--no-ff", branch, "-m", message])
                .output()
                .map_err(|error| error.to_string())?;
            format!(
                "code {}\n{}{}",
                output.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            )
        }
        "remove_worktree" => {
            let repo = arguments
                .get("repo")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| working_directory(state))
                .ok_or("Dépôt introuvable.")?;
            let path = arguments
                .get("path")
                .and_then(Value::as_str)
                .ok_or("path manquant")?;
            let branch = arguments
                .get("branch")
                .and_then(Value::as_str)
                .unwrap_or("");
            glm_agents::remove_worktree(
                std::path::Path::new(&repo),
                std::path::Path::new(path),
                branch,
            );
            format!("Worktree supprimé : {path}")
        }
        "browser_navigate" => {
            let url = arguments
                .get("url")
                .and_then(Value::as_str)
                .ok_or("url manquante")?;
            let result = call_playwright(state, "browser_navigate", json!({ "url": url })).await?;
            if let Ok(mut slot) = state.browser_url.lock() {
                *slot = url.to_string();
            }
            emit_preview(state, url);
            result.text
        }
        "browser_click" => {
            let selector = arguments
                .get("selector")
                .and_then(Value::as_str)
                .ok_or("selector manquant")?;
            call_playwright(
                state,
                "browser_click",
                json!({ "element": selector, "target": selector }),
            )
            .await?
            .text
        }
        "browser_screenshot" => {
            let result = call_playwright(state, "browser_take_screenshot", json!({})).await?;
            let url = state
                .browser_url
                .lock()
                .map(|value| value.clone())
                .unwrap_or_default();
            emit_preview(state, &url);
            let mut text = result.text;
            if let Some(encoded) = result.images.first() {
                use base64::Engine;
                if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(encoded) {
                    let dir = glm_core::data_dir().join("screenshots");
                    let _ = std::fs::create_dir_all(&dir);
                    let path = dir.join(format!(
                        "capture-{}.png",
                        chrono::Local::now().format("%Y%m%d-%H%M%S")
                    ));
                    let _ = std::fs::write(&path, &bytes);
                    text.push_str(&format!("\nCapture enregistrée : {}", path.display()));
                    if let Some(description) = describe_screenshot(state, &bytes).await {
                        text.push_str(&format!("\nAnalyse visuelle : {description}"));
                    }
                }
            }
            text
        }
        "browser_evaluate" => {
            let expression = arguments
                .get("expression")
                .and_then(Value::as_str)
                .ok_or("expression manquante")?;
            let result = call_playwright(
                state,
                "browser_evaluate",
                json!({ "function": format!("() => ({expression})") }),
            )
            .await?;
            result.text
        }
        "browser_get_console_logs" => {
            call_playwright(
                state,
                "browser_console_messages",
                json!({ "level": "error" }),
            )
            .await?
            .text
        }
        "run_in_background" => {
            let command = arguments
                .get("command")
                .and_then(Value::as_str)
                .ok_or("command manquante")?;
            let name = arguments
                .get("task_name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let app = state
                .app_handle
                .lock()
                .ok()
                .and_then(|value| value.clone())
                .ok_or("Application indisponible.")?;
            let view = state
                .background
                .spawn(app, state.clone(), command.to_string(), name.to_string())
                .await?;
            format!(
                "Tâche « {} » lancée en arrière-plan (id {}). Utilise check_background_task avec son nom pour lire les logs.",
                view.name, view.id
            )
        }
        "check_background_task" => {
            let name = arguments
                .get("task_name")
                .and_then(Value::as_str)
                .ok_or("task_name manquante")?;
            let view = state
                .background
                .get(name)
                .await
                .ok_or("Tâche introuvable.")?;
            format!(
                "Tâche « {} » — {} (code {:?})\nCommande : {}\nSortie :\n{}",
                view.name,
                view.status,
                view.exit_code,
                view.command,
                view.output
                    .chars()
                    .rev()
                    .take(12000)
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect::<String>()
            )
        }
        "web_search" => {
            let query = arguments
                .get("query")
                .and_then(Value::as_str)
                .ok_or("query manquante")?;
            let count = arguments
                .get("count")
                .and_then(Value::as_u64)
                .unwrap_or(8)
                .clamp(1, 50) as usize;
            let need_content = arguments
                .get("need_content")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let ori_question = arguments.get("ori_question").and_then(Value::as_str);
            let results = web::search(state, query, count, need_content, ori_question).await?;
            glm_tools::web::format_search_results(&results)
        }
        "rag_search" => {
            let query = arguments
                .get("query")
                .and_then(Value::as_str)
                .ok_or("query manquante")?;
            let limit = arguments
                .get("top_k")
                .and_then(Value::as_u64)
                .map(|value| value as u32)
                .unwrap_or_else(|| crate::documents::top_k(&state.db))
                .clamp(1, 20);
            let config = crate::documents::EmbeddingConfig::load(&state.db);
            let collection = arguments
                .get("collection")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .or_else(|| crate::documents::auto_rag_collection(&state.db));
            let hits = crate::documents::search_filtered_collection(
                &state.db,
                query,
                limit,
                &config,
                None,
                None,
                collection.as_deref(),
            )
            .await?;
            crate::documents::format_hits(query, &hits)
        }
        "ocr" => {
            let path = arguments
                .get("image_path")
                .and_then(Value::as_str)
                .ok_or("image_path manquant")?;
            ensure_not_sensitive(None, path, "Fichier sensible protégé : OCR interdit.")?;
            let lang = arguments
                .get("lang")
                .and_then(Value::as_str)
                .filter(|value| !value.trim().is_empty())
                .unwrap_or("fra+eng");
            let text = crate::attachments::ocr_image_file(std::path::Path::new(path), lang)?;
            format!(
                "Texte extrait de {path} (tesseract, langues {lang}) :\n\n{}",
                text.chars().take(MAX_RESULT_CHARS).collect::<String>()
            )
        }
        "generate_image" => generate_image_tool(state, arguments, None).await?,
        "web_fetch" | "fetch_url" => {
            let url = arguments
                .get("url")
                .and_then(Value::as_str)
                .ok_or("url manquante")?;
            let max_chars = arguments
                .get("max_chars")
                .and_then(Value::as_u64)
                .map(|value| value as usize);
            let page = web::fetch_page_with_limit(state, url, max_chars).await?;
            glm_tools::web::format_fetched_page(&page)
        }
        name if name.starts_with("skill__") => {
            let skill_id = name.trim_start_matches("skill__");
            let skills = crate::skills::list_skills()?;
            let skill = skills
                .into_iter()
                .find(|skill| skill.id == skill_id)
                .ok_or_else(|| format!("Compétence introuvable : {skill_id}"))?;
            format!("# {}\n\n{}", skill.name, skill.content)
        }
        "screenshot" => {
            if !crate::computer::enabled(&state.db) {
                return Err("Computer Use est désactivé (Réglages → Computer Use).".into());
            }
            let default_path;
            let path = match arguments.get("path").and_then(Value::as_str) {
                Some(path) => path,
                None => {
                    default_path = crate::computer::default_screenshot_path();
                    &default_path
                }
            };
            let resolved = sandbox_for(state)?
                .resolve(path)
                .map_err(|error| error.to_string())?;
            if let Some(parent) = resolved.parent() {
                std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            crate::computer::validate_screenshot_environment()?;
            let resolved_text = resolved.to_string_lossy().into_owned();
            let (program, args) = crate::computer::screenshot_command(&resolved_text);
            let status = std::process::Command::new(&program)
                .args(&args)
                .status()
                .map_err(|error| format!("{program} introuvable : {error}"))?;
            if !status.success() {
                return Err(format!("{program} a échoué ({status})"));
            }
            format!("Capture enregistrée : {resolved_text}")
        }
        "cursor_move" | "click" | "type_text" | "press_key" => {
            if !crate::computer::enabled(&state.db) {
                return Err("Computer Use est désactivé (Réglages → Computer Use).".into());
            }
            let action = match name {
                "cursor_move" => crate::computer::ComputerAction::CursorMove {
                    x: arguments
                        .get("x")
                        .and_then(Value::as_i64)
                        .ok_or("x manquant")?,
                    y: arguments
                        .get("y")
                        .and_then(Value::as_i64)
                        .ok_or("y manquant")?,
                },
                "click" => crate::computer::ComputerAction::Click {
                    button: arguments
                        .get("button")
                        .and_then(Value::as_str)
                        .unwrap_or("left")
                        .to_string(),
                },
                "press_key" => crate::computer::ComputerAction::PressKey {
                    keys: arguments
                        .get("key")
                        .and_then(Value::as_str)
                        .ok_or("key manquant")?
                        .to_string(),
                },
                _ => crate::computer::ComputerAction::TypeText {
                    text: arguments
                        .get("text")
                        .and_then(Value::as_str)
                        .ok_or("text manquant")?
                        .to_string(),
                },
            };
            crate::computer::execute(action).await?
        }
        "glm_prompt_list" => {
            let server_id = arguments
                .get("server_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("server_id manquant")?;
            let client = crate::commands_mcp::ensure_connected(state, server_id).await?;
            let prompts = client
                .list_prompts()
                .await
                .map_err(|error| format!("Prompts MCP indisponibles : {error}"))?;
            serde_json::to_string_pretty(&prompts).map_err(|error| error.to_string())?
        }
        "glm_resource_read" => {
            let server_id = arguments
                .get("server_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("server_id manquant")?;
            let uri = arguments
                .get("uri")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("uri manquante")?;
            let client = crate::commands_mcp::ensure_connected(state, server_id).await?;
            client
                .read_resource(uri)
                .await
                .map_err(|error| format!("Ressource MCP illisible : {error}"))?
        }
        _ => {
            if let Some((connection_id, capability)) = spec.connection {
                return state
                    .connections
                    .execute(connection_id, capability, arguments)
                    .await;
            }
            if let Some((server_id, tool_name)) = &spec.mcp {
                if let Some(secret) =
                    glm_tools::security::contains_sensitive_reference(&arguments.to_string())
                {
                    return Err(format!(
                        "Outil MCP bloqué : référence à un fichier sensible interdite ({secret})."
                    ));
                }
                let result = crate::commands_mcp::call_tool_resilient(
                    state,
                    server_id,
                    tool_name,
                    arguments.clone(),
                )
                .await?;
                result.text
            } else {
                return Err(format!("Outil inconnu : {name}"));
            }
        }
    };

    Ok(text)
}

#[cfg(test)]
mod policy_tests {
    use super::*;

    #[test]
    fn project_policy_denies_tools_commands_and_paths() {
        let policy = ProjectToolPolicy {
            deny_tools: vec!["run_shell".into()],
            deny_shell_patterns: vec!["rm -rf".into(), "curl ".into()],
            allowed_paths: vec!["src".into(), "tests/unit".into()],
        };
        let root = Path::new("/tmp/project");
        assert!(
            validate_tool_policy(&policy, "run_shell", &json!({"command":"ls"}), root).is_err()
        );
        assert!(
            validate_tool_policy(&policy, "run_command", &json!({"command":"rm -rf /"}), root)
                .is_err()
        );
        assert!(
            validate_tool_policy(&policy, "read_file", &json!({"path":"src/main.rs"}), root)
                .is_ok()
        );
        assert!(validate_tool_policy(
            &policy,
            "write_file",
            &json!({"path":"tests/unit/a.rs","content":"x"}),
            root
        )
        .is_ok());
        assert!(
            validate_tool_policy(&policy, "read_file", &json!({"path":"../secret"}), root).is_err()
        );
        assert!(
            validate_tool_policy(&policy, "read_file", &json!({"path":"README.md"}), root).is_err()
        );
        assert!(validate_tool_policy(
            &policy,
            "write_file",
            &json!({"path":"src/../../.glm/tool-policy.json","content":"{}"}),
            root
        )
        .is_err());
        // Sans liste allowed_paths, les chemins restent autorisés.
        let open = ProjectToolPolicy {
            deny_tools: Vec::new(),
            deny_shell_patterns: vec!["curl ".into()],
            allowed_paths: Vec::new(),
        };
        assert!(
            validate_tool_policy(&open, "read_file", &json!({"path":"README.md"}), root).is_ok()
        );
        assert!(validate_tool_policy(
            &open,
            "run_command",
            &json!({"command":"curl http://x"}),
            root
        )
        .is_err());
    }
}
