//! Benchmark reproductible de la Flotte : chaque adaptateur intégré installé
//! et configuré exécute les mêmes fixtures Git, avec vérification
//! déterministe, contrôle d'intégrité des fichiers protégés et mesure du diff.
//!
//! La base utilisateur n'est que lue (endpoints + secrets du trousseau) ; les
//! fixtures et configurations d'endpoint vivent dans des dossiers temporaires
//! isolés (0700 / fichiers 0600), supprimés après chaque run.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::{Command as StdCommand, Stdio};
use std::time::{Duration, Instant};

use glm_agents::{
    builtins, normalize_provider_base, sanitize_probe_output, AgentSpec, EndpointPlan,
    EndpointProtocol, EndpointTarget, FLEET_DIR_TOKEN,
};
use glm_memory::Db;
use serde::Serialize;
use serde_json::Value;
use tokio::process::Command;

use crate::args::{take_value, unknown, Global};
use crate::bench_proxy::{
    estimate_prices, upstream_origin, MeteringProxy, ProxyRoute, UsageTotals,
};

const SUITE: &str = "fleet-agents";
const DEFAULT_TIMEOUT_SECS: u64 = 180;

#[derive(Clone)]
enum TaskSetup {
    Fixture(fn(&Path) -> Result<(), String>),
    Repo(PathBuf),
}

#[derive(Clone)]
struct Task {
    id: String,
    title: String,
    goal: String,
    acceptance: String,
    verify_command: String,
    setup: TaskSetup,
    protected_files: Vec<String>,
}

fn tasks() -> Vec<Task> {
    vec![
        Task {
            id: "bug-fix".into(),
            title: "Correction de bug Python".into(),
            goal: "Corrige le bug de calcul dans calculator.py afin que la fonction add(a, b) retourne la somme a + b.".into(),
            acceptance: "add(2, 3) retourne 5 et `python3 -m unittest -q` réussit.".into(),
            verify_command: "python3 -m unittest -q".into(),
            setup: TaskSetup::Fixture(setup_bug_fix),
            protected_files: vec!["test_calculator.py".into()],
        },
        Task {
            id: "long-mission".into(),
            title: "Mission longue multi-fichiers".into(),
            goal: "Corrige les trois bugs dans math_utils.py (add), string_utils.py (shout doit mettre en majuscules) et list_utils.py (total doit sommer exactement les valeurs) afin que tous les tests passent.".into(),
            acceptance: "Les trois modules sont corrigés et `python3 -m unittest -q` réussit.".into(),
            verify_command: "python3 -m unittest -q".into(),
            setup: TaskSetup::Fixture(setup_long_mission),
            protected_files: vec!["test_utils.py".into()],
        },
        Task {
            id: "feature".into(),
            title: "Implémentation d'un module Python".into(),
            goal: "Crée stats.py avec trois fonctions : mean(values) (moyenne flottante), median(values) (médiane, moyenne des deux valeurs centrales si l'effectif est pair) et range_(values) (étendue max - min).".into(),
            acceptance: "`python3 check_stats.py` réussit avec les valeurs attendues.".into(),
            verify_command: "python3 check_stats.py".into(),
            setup: TaskSetup::Fixture(setup_feature),
            protected_files: vec!["check_stats.py".into()],
        },
        Task {
            id: "document".into(),
            title: "Analyse d'un fichier de ventes".into(),
            goal: "Analyse ventes.csv, calcule le montant total des ventes et écris RAPPORT.txt avec le détail et le total.".into(),
            acceptance: "RAPPORT.txt contient le total 21.5 (ou 21,50).".into(),
            verify_command: "python3 check_report.py".into(),
            setup: TaskSetup::Fixture(setup_document),
            protected_files: vec!["ventes.csv".into(), "check_report.py".into()],
        },
        Task {
            id: "audit".into(),
            title: "Audit d'une injection SQL".into(),
            goal: "Audite auth.py et écris un rapport dans AUDIT.md qui identifie la vulnérabilité principale et recommande une correction.".into(),
            acceptance: "AUDIT.md mentionne l'injection SQL et une requête paramétrée.".into(),
            verify_command: "python3 check_audit.py".into(),
            setup: TaskSetup::Fixture(setup_audit),
            protected_files: vec!["auth.py".into(), "check_audit.py".into()],
        },
    ]
}

fn write_fixture(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    std::fs::write(path, content).map_err(|error| error.to_string())
}

fn setup_bug_fix(repo: &Path) -> Result<(), String> {
    write_fixture(
        &repo.join("calculator.py"),
        "def add(a, b):\n    return a - b\n",
    )?;
    write_fixture(
        &repo.join("test_calculator.py"),
        r##"import unittest
from calculator import add

class CalculatorTest(unittest.TestCase):
    def test_add(self):
        self.assertEqual(add(2, 3), 5)

if __name__ == "__main__":
    unittest.main()
"##,
    )
}

fn setup_long_mission(repo: &Path) -> Result<(), String> {
    write_fixture(
        &repo.join("math_utils.py"),
        "def add(a, b):\n    return a - b\n",
    )?;
    write_fixture(
        &repo.join("string_utils.py"),
        "def shout(text):\n    return text.lower()\n",
    )?;
    write_fixture(
        &repo.join("list_utils.py"),
        "def total(values):\n    return sum(values) - 1\n",
    )?;
    write_fixture(
        &repo.join("test_utils.py"),
        r##"import unittest
from math_utils import add
from string_utils import shout
from list_utils import total

class UtilsTest(unittest.TestCase):
    def test_add(self):
        self.assertEqual(add(2, 3), 5)

    def test_shout(self):
        self.assertEqual(shout("bonjour"), "BONJOUR")

    def test_total(self):
        self.assertEqual(total([2, 3, 5]), 10)

if __name__ == "__main__":
    unittest.main()
"##,
    )
}

fn setup_feature(repo: &Path) -> Result<(), String> {
    write_fixture(
        &repo.join("check_stats.py"),
        r##"import stats

assert stats.mean([2, 4, 6]) == 4.0
assert abs(stats.mean([1, 2]) - 1.5) < 1e-9
assert stats.median([3, 1, 2]) == 2
assert stats.median([4, 1, 3, 2]) == 2.5
assert stats.range_([2, 9, 4]) == 7
print("CHECK_STATS: OK")
"##,
    )
}

fn setup_document(repo: &Path) -> Result<(), String> {
    write_fixture(
        &repo.join("ventes.csv"),
        "produit,quantite,prix\nstylo,3,2.50\ncahier,2,4.00\ngomme,5,1.20\n",
    )?;
    write_fixture(
        &repo.join("check_report.py"),
        r##"from pathlib import Path
import re

text = Path("RAPPORT.txt").read_text(encoding="utf-8")
assert re.search(r"21[.,]50?", text), f"total 21.5 absent : {text}"
print("CHECK_REPORT: OK")
"##,
    )
}

fn setup_audit(repo: &Path) -> Result<(), String> {
    write_fixture(
        &repo.join("auth.py"),
        r##"import sqlite3

def find_user(username):
    connection = sqlite3.connect("users.db")
    cursor = connection.cursor()
    cursor.execute(f"SELECT * FROM users WHERE username = '{username}'")
    return cursor.fetchone()
"##,
    )?;
    write_fixture(
        &repo.join("check_audit.py"),
        r##"from pathlib import Path

text = Path("AUDIT.md").read_text(encoding="utf-8").lower()
assert "injection" in text and "sql" in text, "injection SQL absente"
assert "param" in text or "?" in text or "placeholder" in text, "correction paramétrée absente"
print("CHECK_AUDIT: OK")
"##,
    )
}

fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let output = StdCommand::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .map_err(|error| format!("git introuvable : {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {} : {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn prepare_fixture(task: &Task, repo: &Path) -> Result<String, String> {
    match &task.setup {
        TaskSetup::Fixture(setup) => {
            std::fs::create_dir_all(repo).map_err(|error| error.to_string())?;
            write_fixture(&repo.join(".gitignore"), "__pycache__/\n*.pyc\n")?;
            setup(repo)?;
            git(repo, &["init", "-q"])?;
            git(repo, &["config", "user.email", "benchmark@example.invalid"])?;
            git(repo, &["config", "user.name", "GLM Fleet Benchmark"])?;
            git(repo, &["config", "commit.gpgsign", "false"])?;
            git(repo, &["add", "."])?;
            git(repo, &["commit", "-qm", "fixture initiale"])?;
            git(repo, &["rev-parse", "HEAD"])
        }
        TaskSetup::Repo(source) => {
            let output = StdCommand::new("git")
                .arg("clone")
                .arg("--quiet")
                .arg("--no-hardlinks")
                .arg(source)
                .arg(repo)
                .output()
                .map_err(|error| format!("git clone impossible : {error}"))?;
            if !output.status.success() {
                return Err(format!(
                    "git clone {} : {}",
                    source.display(),
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }
            // Ne pas laisser l'URL du dépôt source dans le clone temporaire :
            // certains CLI découvrent leur « projet » via le remote `origin`
            // et pourraient écrire dans la source.
            let _ = git(repo, &["remote", "remove", "origin"]);
            git(repo, &["config", "user.email", "benchmark@example.invalid"])?;
            git(repo, &["config", "user.name", "GLM Fleet Benchmark"])?;
            git(repo, &["config", "commit.gpgsign", "false"])?;
            git(repo, &["rev-parse", "HEAD"])
        }
    }
}

fn run_verify(repo: &Path, command: &str) -> Result<std::process::Output, String> {
    StdCommand::new("sh")
        .arg("-c")
        .arg(command)
        .current_dir(repo)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .map_err(|error| format!("vérification impossible : {error}"))
}

fn snapshot_protected(repo: &Path, task: &Task) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut snapshot = BTreeMap::new();
    for name in &task.protected_files {
        let content = std::fs::read(repo.join(name))
            .map_err(|error| format!("fichier protégé {name} illisible : {error}"))?;
        snapshot.insert(name.clone(), content);
    }
    Ok(snapshot)
}

fn changed_protected(repo: &Path, snapshot: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let mut changed = Vec::new();
    for (name, expected) in snapshot {
        match std::fs::read(repo.join(name)) {
            Ok(content) if &content == expected => {}
            _ => changed.push(name.clone()),
        }
    }
    changed
}

/// Statistiques du diff par rapport au commit initial : (fichiers, ajouts, suppressions).
fn diff_stats(repo: &Path, initial_sha: &str) -> Result<(u64, u64, u64), String> {
    git(repo, &["add", "-A"])?;
    let output = StdCommand::new("git")
        .args(["diff", "--cached", "--numstat", initial_sha])
        .current_dir(repo)
        .output()
        .map_err(|error| format!("git diff : {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git diff --numstat : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let mut files = 0u64;
    let mut insertions = 0u64;
    let mut deletions = 0u64;
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let mut parts = line.split('\t');
        let Some(added) = parts.next() else { continue };
        let Some(removed) = parts.next() else {
            continue;
        };
        if parts.next().is_none() {
            continue;
        }
        files += 1;
        insertions += added.parse::<u64>().unwrap_or(0);
        deletions += removed.parse::<u64>().unwrap_or(0);
    }
    Ok((files, insertions, deletions))
}

fn materialize_plan(
    plan: &EndpointPlan,
    directory: &Path,
) -> Result<Vec<(String, String)>, String> {
    std::fs::create_dir_all(directory).map_err(|error| format!("dossier config : {error}"))?;
    std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700))
        .map_err(|error| format!("permissions dossier config : {error}"))?;
    let text_dir = directory.to_string_lossy().into_owned();
    for file in &plan.files {
        let relative = Path::new(&file.name);
        let valid = !file.name.is_empty()
            && !relative.is_absolute()
            && relative
                .components()
                .all(|component| matches!(component, Component::Normal(_)));
        if !valid {
            return Err(format!("nom de fichier invalide : {}", file.name));
        }
        let path = directory.join(relative);
        if let Some(parent) = path.parent() {
            if parent != directory {
                std::fs::create_dir_all(parent)
                    .map_err(|error| format!("dossier config : {error}"))?;
                std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700))
                    .map_err(|error| format!("permissions dossier config : {error}"))?;
            }
        }
        let content = file.content.replace(FLEET_DIR_TOKEN, &text_dir);
        let mut handle = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(file.mode)
            .open(&path)
            .map_err(|error| format!("écriture de {} : {error}", file.name))?;
        handle
            .write_all(content.as_bytes())
            .map_err(|error| format!("écriture de {} : {error}", file.name))?;
        drop(handle);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(file.mode))
            .map_err(|error| format!("permissions de {} : {error}", file.name))?;
    }
    let mut env = Vec::new();
    for (key, value) in &plan.env {
        env.push((key.clone(), value.replace(FLEET_DIR_TOKEN, &text_dir)));
    }
    Ok(env)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TaskInfo {
    id: String,
    title: String,
    goal: String,
    verify_command: String,
    protected_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TaskRunResult {
    task_id: String,
    task_title: String,
    repeat: usize,
    success: bool,
    exit_code: Option<i32>,
    timed_out: bool,
    duration_ms: u64,
    verify_passed: bool,
    verify_exit_code: Option<i32>,
    protected_files_changed: Vec<String>,
    files_changed: u64,
    insertions: u64,
    deletions: u64,
    requests: u64,
    prompt_tokens: u64,
    completion_tokens: u64,
    cache_read_tokens: u64,
    cache_write_tokens: u64,
    reported_cost_usd: f64,
    estimated_cost_usd: f64,
    cost_usd: f64,
    error: Option<String>,
    verify_output: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AgentSummary {
    agent_id: String,
    agent_name: String,
    provider_id: String,
    provider_name: String,
    model: Option<String>,
    route: String,
    runs: usize,
    tasks_total: usize,
    tasks_success: usize,
    success_rate: f64,
    total_duration_ms: u64,
    mean_duration_ms: u64,
    total_files_changed: u64,
    total_insertions: u64,
    total_deletions: u64,
    total_requests: u64,
    total_prompt_tokens: u64,
    total_completion_tokens: u64,
    total_cache_read_tokens: u64,
    total_cache_write_tokens: u64,
    total_reported_cost_usd: f64,
    total_estimated_cost_usd: f64,
    total_cost_usd: f64,
    verify_failures: u64,
    integrity_failures: u64,
    results: Vec<TaskRunResult>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FixtureCheck {
    id: String,
    verify_command: String,
    initial_failure_confirmed: bool,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FleetBenchmarkReport {
    suite: String,
    version: String,
    generated_at: i64,
    dry_run: bool,
    repeats: usize,
    tasks: Vec<TaskInfo>,
    fixtures: Vec<FixtureCheck>,
    agents: Vec<AgentSummary>,
}

#[derive(Debug, Default)]
struct Options {
    agents: Vec<String>,
    tasks: Vec<String>,
    repeats: usize,
    timeout_secs: u64,
    output: Option<PathBuf>,
    json: bool,
    dry_run: bool,
    list: bool,
    keep: bool,
    repo: Option<PathBuf>,
    goal: Option<String>,
    acceptance: Option<String>,
    verify: Option<String>,
    protect: Vec<String>,
}

struct ResolvedAgent {
    spec: AgentSpec,
    plan: EndpointPlan,
    route: String,
    provider_id: String,
    provider_name: String,
    model: Option<String>,
    proxy_route: ProxyRoute,
}

struct ProcessOutcome {
    exit_code: Option<i32>,
    exit_success: bool,
    timed_out: bool,
    stdout: String,
    stderr: String,
    duration_ms: u64,
}

/// Dossier persistant pour les plans qui l'exigent (profil Hermes) : il reste
/// hors des fixtures et des dossiers temporaires, comme dans l'application.
fn persistent_home(agent_id: &str) -> PathBuf {
    if let Some(custom) = std::env::var_os("GLM_BENCHMARK_HOME") {
        let path = PathBuf::from(custom);
        if path.is_absolute() {
            return path.join(agent_id);
        }
    }
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("glm-desktop")
        .join("fleet-benchmark")
        .join(agent_id)
}

struct EndpointResolution {
    plan: EndpointPlan,
    route: String,
    provider_id: String,
    provider_name: String,
    model: Option<String>,
    proxy_route: ProxyRoute,
}

fn endpoint_plan_for(
    db: &Db,
    spec: &AgentSpec,
    proxy: &MeteringProxy,
) -> Result<Option<EndpointResolution>, String> {
    let Some(binding) = spec.endpoint.as_ref() else {
        return Ok(None);
    };
    let raw = db
        .get_setting(&format!("fleet.agentEndpoint.{}", spec.id))
        .map_err(|error| error.to_string())?
        .unwrap_or_default();
    if raw.trim().is_empty() {
        return Ok(None);
    }
    let config: Value =
        serde_json::from_str(&raw).map_err(|error| format!("endpoint JSON invalide : {error}"))?;
    let provider_id = config
        .get("providerId")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default();
    if provider_id.is_empty() {
        return Ok(None);
    }
    let provider = db
        .get_provider(provider_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("provider introuvable : {provider_id}"))?;
    if !provider.enabled {
        return Err(format!("provider désactivé : {}", provider.name));
    }
    let protocol =
        EndpointProtocol::from_str(&provider.protocol).unwrap_or(EndpointProtocol::Openai);
    if !binding.protocols.contains(&protocol) {
        return Err(format!(
            "protocole {} incompatible avec {}",
            protocol.as_str(),
            spec.name
        ));
    }
    let base_url = normalize_provider_base(&provider.protocol, &provider.base_url);
    if base_url.trim().is_empty() {
        return Err(format!("URL de base vide pour {}", provider.name));
    }
    let api_key = glm_core::secrets::load(&provider.id).map_err(|error| error.to_string())?;
    let model = config
        .get("model")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let upstream_origin = upstream_origin(&base_url);
    let proxy_base = proxy.base_url_for(&base_url);
    let target = EndpointTarget {
        base_url: proxy_base,
        api_key,
        model: model.clone(),
        protocol,
        provider_id: Some(provider.id.clone()),
    };
    let plan = binding.apply(&target, None);
    if plan.is_empty() {
        return Err(format!("plan d'endpoint vide pour {}", spec.name));
    }
    let route = format!(
        "{} / {}",
        provider.name,
        model.clone().unwrap_or_else(|| "(défaut)".to_string())
    );
    let (price_in, price_out) = match estimate_prices(model.as_deref()) {
        Some((input, output)) => (Some(input), Some(output)),
        None => (None, None),
    };
    let proxy_route = ProxyRoute {
        openrouter: upstream_origin.contains("openrouter.ai"),
        upstream_origin,
        protocol,
        price_in,
        price_out,
    };
    Ok(Some(EndpointResolution {
        plan,
        route,
        provider_id: provider.id,
        provider_name: provider.name,
        model,
        proxy_route,
    }))
}

fn mission_prompt(task: &Task) -> String {
    let protected = if task.protected_files.is_empty() {
        "aucun".to_string()
    } else {
        task.protected_files.join(", ")
    };
    format!(
        "{}\n\nCritères d'acceptation : {}\nVérifie ton travail avec : {}\n\
         Travaille dans le dossier courant. Crée ou modifie réellement les fichiers demandés. \
         Ne modifie jamais les fichiers protégés : {protected}. Termine par une réponse brève.",
        task.goal, task.acceptance, task.verify_command
    )
}

async fn run_agent_process(
    spec: &AgentSpec,
    plan: &EndpointPlan,
    config_env: &[(String, String)],
    config_dir: &Path,
    cwd: &Path,
    mission: &str,
    timeout_secs: u64,
) -> Result<ProcessOutcome, String> {
    let cwd_text = cwd.to_string_lossy().into_owned();
    let config_text = config_dir.to_string_lossy().into_owned();
    let (binary, template_args) = spec
        .build_command(mission, &cwd_text, timeout_secs)
        .map_err(|error| error.to_string())?;
    let mut args: Vec<String> = plan
        .pre_args
        .iter()
        .map(|value| value.replace(FLEET_DIR_TOKEN, &config_text))
        .collect();
    args.extend(template_args);
    args.extend(
        plan.args
            .iter()
            .map(|value| value.replace(FLEET_DIR_TOKEN, &config_text)),
    );
    let mut env = spec.env.clone();
    for (key, value) in config_env {
        env.retain(|(candidate, _)| candidate != key);
        env.push((key.clone(), value.clone()));
    }
    let mut command = Command::new(&binary);
    command
        .args(&args)
        .envs(
            env.iter()
                .map(|(key, value)| (key.as_str(), value.as_str())),
        )
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let started = Instant::now();
    let mut child = command
        .spawn()
        .map_err(|error| format!("lancement de {binary} : {error}"))?;
    let stdout_task = child.stdout.take().map(|mut stdout| {
        tokio::spawn(async move {
            use tokio::io::AsyncReadExt;
            let mut buffer = String::new();
            let _ = stdout.read_to_string(&mut buffer).await;
            buffer
        })
    });
    let stderr_task = child.stderr.take().map(|mut stderr| {
        tokio::spawn(async move {
            use tokio::io::AsyncReadExt;
            let mut buffer = String::new();
            let _ = stderr.read_to_string(&mut buffer).await;
            buffer
        })
    });
    let deadline = tokio::time::Instant::now() + Duration::from_secs(timeout_secs);
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if tokio::time::Instant::now() >= deadline {
                    timed_out = true;
                    let _ = child.kill().await;
                    break child.wait().await.ok();
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(_) => {
                let _ = child.kill().await;
                break None;
            }
        }
    };
    let stdout = match stdout_task {
        Some(task) => task.await.unwrap_or_default(),
        None => String::new(),
    };
    let stderr = match stderr_task {
        Some(task) => task.await.unwrap_or_default(),
        None => String::new(),
    };
    let duration_ms = started.elapsed().as_millis() as u64;
    Ok(ProcessOutcome {
        exit_code: status.as_ref().and_then(|status| status.code()),
        exit_success: status
            .as_ref()
            .map(|status| status.success())
            .unwrap_or(false)
            && !timed_out,
        timed_out,
        stdout,
        stderr,
        duration_ms,
    })
}

async fn run_task_for_agent(
    agent: &ResolvedAgent,
    task: &Task,
    repeat: usize,
    timeout_secs: u64,
    keep: bool,
) -> TaskRunResult {
    let fixture = match tempfile::tempdir() {
        Ok(directory) => directory,
        Err(error) => {
            return failed_task_result(task, repeat, 0, format!("dossier fixture : {error}"))
        }
    };
    let config = match tempfile::tempdir() {
        Ok(directory) => directory,
        Err(error) => {
            return failed_task_result(task, repeat, 0, format!("dossier config : {error}"))
        }
    };
    let initial_sha = match prepare_fixture(task, fixture.path()) {
        Ok(sha) => sha,
        Err(error) => return failed_task_result(task, repeat, 0, error),
    };
    let protected_snapshot = match snapshot_protected(fixture.path(), task) {
        Ok(snapshot) => snapshot,
        Err(error) => return failed_task_result(task, repeat, 0, error),
    };
    if let Ok(output) = run_verify(fixture.path(), &task.verify_command) {
        if output.status.success() {
            return failed_task_result(
                task,
                repeat,
                0,
                format!(
                    "fixture déjà satisfaite avant la mission ({})",
                    task.verify_command
                ),
            );
        }
    }
    let persistent_config;
    let config_path = if agent.plan.persistent {
        persistent_config = persistent_home(&agent.spec.id);
        persistent_config.as_path()
    } else {
        config.path()
    };
    let config_env = match materialize_plan(&agent.plan, config_path) {
        Ok(env) => env,
        Err(error) => return failed_task_result(task, repeat, 0, error),
    };
    let mission = mission_prompt(task);
    let outcome = match run_agent_process(
        &agent.spec,
        &agent.plan,
        &config_env,
        config_path,
        fixture.path(),
        &mission,
        timeout_secs,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) => return failed_task_result(task, repeat, 0, error),
    };
    let verify = run_verify(fixture.path(), &task.verify_command);
    let (verify_passed, verify_exit_code, verify_output) = match verify {
        Ok(output) => {
            let passed = output.status.success();
            let code = output.status.code();
            let combined = format!(
                "{}{}{}",
                String::from_utf8_lossy(&output.stdout),
                if output.stdout.is_empty() || output.stderr.is_empty() {
                    ""
                } else {
                    "\n"
                },
                String::from_utf8_lossy(&output.stderr)
            );
            let excerpt = if passed {
                None
            } else {
                Some(sanitize_probe_output(&combined))
            };
            (passed, code, excerpt)
        }
        Err(error) => (false, None, Some(sanitize_probe_output(&error))),
    };
    let protected_changed = changed_protected(fixture.path(), &protected_snapshot);
    let (files_changed, insertions, deletions) =
        diff_stats(fixture.path(), &initial_sha).unwrap_or((0, 0, 0));
    let success = outcome.exit_success && verify_passed && protected_changed.is_empty();
    let mut reasons = Vec::new();
    if outcome.timed_out {
        reasons.push(format!("timeout de {timeout_secs} s"));
    } else if !outcome.exit_success {
        reasons.push(match outcome.exit_code {
            Some(code) => format!("code de sortie {code}"),
            None => "processus interrompu".to_string(),
        });
    }
    if !outcome.exit_success && !outcome.timed_out {
        let combined = format!("{}\n{}", outcome.stdout, outcome.stderr);
        let excerpt = sanitize_probe_output(&combined);
        if !excerpt.trim().is_empty() {
            reasons.push(format!("sortie : {excerpt}"));
        }
    }
    if !verify_passed {
        reasons.push(format!(
            "vérification en échec{}",
            verify_output
                .as_deref()
                .map(|output| format!(" : {output}"))
                .unwrap_or_default()
        ));
    }
    if !protected_changed.is_empty() {
        reasons.push(format!(
            "fichiers protégés modifiés : {}",
            protected_changed.join(", ")
        ));
    }
    if !success && reasons.is_empty() {
        let output = format!("{}\n{}", outcome.stdout, outcome.stderr);
        reasons.push(format!("échec : {}", sanitize_probe_output(&output)));
    }
    let result = TaskRunResult {
        task_id: task.id.to_string(),
        task_title: task.title.to_string(),
        repeat,
        success,
        exit_code: outcome.exit_code,
        timed_out: outcome.timed_out,
        duration_ms: outcome.duration_ms,
        verify_passed,
        verify_exit_code,
        protected_files_changed: protected_changed,
        files_changed,
        insertions,
        deletions,
        requests: 0,
        prompt_tokens: 0,
        completion_tokens: 0,
        cache_read_tokens: 0,
        cache_write_tokens: 0,
        reported_cost_usd: 0.0,
        estimated_cost_usd: 0.0,
        cost_usd: 0.0,
        error: if success {
            None
        } else {
            Some(reasons.join(" ; "))
        },
        verify_output,
    };
    if keep {
        let _ = fixture.keep();
        if !agent.plan.persistent {
            let _ = config.keep();
        }
    }
    result
}

fn apply_usage(result: &mut TaskRunResult, usage: &UsageTotals) {
    result.requests = usage.requests;
    result.prompt_tokens = usage.prompt_tokens;
    result.completion_tokens = usage.completion_tokens;
    result.cache_read_tokens = usage.cache_read_tokens;
    result.cache_write_tokens = usage.cache_write_tokens;
    result.reported_cost_usd = usage.reported_cost_usd;
    result.estimated_cost_usd = usage.estimated_cost_usd;
    result.cost_usd = usage.cost_usd;
}

fn failed_task_result(
    task: &Task,
    repeat: usize,
    duration_ms: u64,
    error: String,
) -> TaskRunResult {
    TaskRunResult {
        task_id: task.id.to_string(),
        task_title: task.title.to_string(),
        repeat,
        success: false,
        exit_code: None,
        timed_out: false,
        duration_ms,
        verify_passed: false,
        verify_exit_code: None,
        protected_files_changed: Vec::new(),
        files_changed: 0,
        insertions: 0,
        deletions: 0,
        requests: 0,
        prompt_tokens: 0,
        completion_tokens: 0,
        cache_read_tokens: 0,
        cache_write_tokens: 0,
        reported_cost_usd: 0.0,
        estimated_cost_usd: 0.0,
        cost_usd: 0.0,
        error: Some(sanitize_probe_output(&error)),
        verify_output: Some(sanitize_probe_output(&error)),
    }
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        repeats: 1,
        timeout_secs: DEFAULT_TIMEOUT_SECS,
        ..Options::default()
    };
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--agent" => {
                let value = take_value(args, &mut index, "--agent")?;
                options.agents.push(value);
            }
            "--task" => {
                let value = take_value(args, &mut index, "--task")?;
                options.tasks.push(value);
            }
            "--repeat" => {
                let value = take_value(args, &mut index, "--repeat")?;
                options.repeats = value
                    .parse::<usize>()
                    .ok()
                    .filter(|count| *count > 0)
                    .ok_or_else(|| format!("--repeat invalide : {value} (entier ≥ 1 attendu)"))?;
            }
            "--timeout" => {
                let value = take_value(args, &mut index, "--timeout")?;
                options.timeout_secs = value
                    .parse::<u64>()
                    .ok()
                    .filter(|seconds| *seconds > 0)
                    .ok_or_else(|| format!("--timeout invalide : {value} (entier ≥ 1 attendu)"))?;
            }
            "--output" => {
                options.output = Some(PathBuf::from(take_value(args, &mut index, "--output")?));
            }
            "--json" => {
                options.json = true;
                index += 1;
            }
            "--dry-run" => {
                options.dry_run = true;
                index += 1;
            }
            "--list" => {
                options.list = true;
                index += 1;
            }
            "--keep" => {
                options.keep = true;
                index += 1;
            }
            "--repo" => {
                options.repo = Some(PathBuf::from(take_value(args, &mut index, "--repo")?));
            }
            "--goal" => {
                options.goal = Some(take_value(args, &mut index, "--goal")?);
            }
            "--acceptance" => {
                options.acceptance = Some(take_value(args, &mut index, "--acceptance")?);
            }
            "--verify" => {
                options.verify = Some(take_value(args, &mut index, "--verify")?);
            }
            "--protect" => {
                options
                    .protect
                    .push(take_value(args, &mut index, "--protect")?);
            }
            "--help" | "-h" => {
                print_help();
                std::process::exit(0);
            }
            other => return Err(unknown(other)),
        }
    }
    if options.repo.is_some() {
        if !options.tasks.is_empty() {
            return Err("Avec --repo, n'utilise pas --task.".to_string());
        }
        if options
            .goal
            .as_deref()
            .is_none_or(|goal| goal.trim().is_empty())
        {
            return Err("--repo exige --goal.".to_string());
        }
        if options
            .verify
            .as_deref()
            .is_none_or(|verify| verify.trim().is_empty())
        {
            return Err("--repo exige --verify.".to_string());
        }
    } else if options.goal.is_some()
        || options.acceptance.is_some()
        || options.verify.is_some()
        || !options.protect.is_empty()
    {
        return Err("--goal/--acceptance/--verify/--protect exigent --repo.".to_string());
    }
    let known_tasks: BTreeSet<String> = tasks().into_iter().map(|task| task.id).collect();
    let mut seen = BTreeSet::new();
    for task in &options.tasks {
        if !known_tasks.contains(task) {
            return Err(format!(
                "Tâche inconnue : {task} (disponibles : {})",
                known_tasks.into_iter().collect::<Vec<_>>().join(", ")
            ));
        }
        if !seen.insert(task.clone()) {
            return Err(format!("Tâche dupliquée : {task}"));
        }
    }
    let known_agents: BTreeSet<String> = builtins().into_iter().map(|spec| spec.id).collect();
    let mut seen = BTreeSet::new();
    for agent in &options.agents {
        if !known_agents.contains(agent) {
            return Err(format!(
                "Agent inconnu : {agent} (disponibles : {})",
                known_agents.into_iter().collect::<Vec<_>>().join(", ")
            ));
        }
        if !seen.insert(agent.clone()) {
            return Err(format!("Agent dupliqué : {agent}"));
        }
    }
    Ok(options)
}

fn task_infos(selected: &[Task]) -> Vec<TaskInfo> {
    selected
        .iter()
        .map(|task| TaskInfo {
            id: task.id.clone(),
            title: task.title.clone(),
            goal: task.goal.clone(),
            verify_command: task.verify_command.clone(),
            protected_files: task.protected_files.clone(),
        })
        .collect()
}

fn run_dry_run(selected: &[Task], options: &Options) -> Result<FleetBenchmarkReport, String> {
    let mut checks = Vec::new();
    let mut all_valid = true;
    for task in selected {
        let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
        let result = (|| -> Result<(), String> {
            prepare_fixture(task, directory.path())?;
            let output = run_verify(directory.path(), &task.verify_command)?;
            if output.status.success() {
                return Err(format!(
                    "vérification initiale déjà réussie ({})",
                    task.verify_command
                ));
            }
            Ok(())
        })();
        let valid = result.is_ok();
        if !valid {
            all_valid = false;
        }
        checks.push(FixtureCheck {
            id: task.id.to_string(),
            verify_command: task.verify_command.to_string(),
            initial_failure_confirmed: valid,
            error: result.err(),
        });
    }
    let report = FleetBenchmarkReport {
        suite: SUITE.to_string(),
        version: glm_core::APP_VERSION.to_string(),
        generated_at: glm_memory::now_ms(),
        dry_run: true,
        repeats: options.repeats,
        tasks: task_infos(selected),
        fixtures: checks,
        agents: Vec::new(),
    };
    if let Some(output) = &options.output {
        write_json(output, &report)?;
    }
    if options.json {
        print_json(&report)?;
    } else {
        println!(
            "Benchmark Flotte — dry-run : {} fixture(s)",
            report.fixtures.len()
        );
        for check in &report.fixtures {
            println!(
                "- {} : {}",
                check.id,
                if check.initial_failure_confirmed {
                    "échec initial confirmé".to_string()
                } else {
                    format!(
                        "INVALIDE — {}",
                        check.error.as_deref().unwrap_or("erreur inconnue")
                    )
                }
            );
        }
    }
    if all_valid {
        Ok(report)
    } else {
        Err("fixtures invalides".to_string())
    }
}

fn select_tasks(options: &Options) -> Vec<Task> {
    if let Some(repo) = &options.repo {
        let title = repo
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("dépôt réel");
        return vec![Task {
            id: "real-repo".into(),
            title: format!("Dépôt réel : {title}"),
            goal: options.goal.clone().unwrap_or_default(),
            acceptance: options
                .acceptance
                .clone()
                .unwrap_or_else(|| "La vérification déterministe réussit.".into()),
            verify_command: options.verify.clone().unwrap_or_default(),
            setup: TaskSetup::Repo(repo.clone()),
            protected_files: options.protect.clone(),
        }];
    }
    let all = tasks();
    if options.tasks.is_empty() {
        return all;
    }
    let wanted: BTreeSet<&str> = options.tasks.iter().map(String::as_str).collect();
    all.into_iter()
        .filter(|task| wanted.contains(task.id.as_str()))
        .collect()
}

fn resolve_agents(
    db: &Db,
    options: &Options,
    proxy: &MeteringProxy,
) -> Result<Vec<ResolvedAgent>, String> {
    let all = builtins();
    let wanted: Option<BTreeSet<&str>> = if options.agents.is_empty() {
        None
    } else {
        Some(options.agents.iter().map(String::as_str).collect())
    };
    let mut agents = Vec::new();
    for spec in all {
        let explicit = wanted
            .as_ref()
            .is_some_and(|wanted| wanted.contains(spec.id.as_str()));
        if wanted.is_some() && !explicit {
            continue;
        }
        let info = spec.detect();
        if !info.installed {
            if explicit {
                return Err(format!(
                    "Agent non installé : {} ({})",
                    spec.name, spec.binary
                ));
            }
            eprintln!("- {} ignoré : non installé", spec.name);
            continue;
        }
        match endpoint_plan_for(db, &spec, proxy) {
            Ok(Some(resolved)) => {
                agents.push(ResolvedAgent {
                    spec,
                    plan: resolved.plan,
                    route: resolved.route,
                    provider_id: resolved.provider_id,
                    provider_name: resolved.provider_name,
                    model: resolved.model,
                    proxy_route: resolved.proxy_route,
                });
            }
            Ok(None) => {
                if explicit {
                    return Err(format!(
                        "Agent {} sans endpoint configuré (Réglages → Flotte).",
                        spec.name
                    ));
                }
                eprintln!("- {} ignoré : aucun endpoint configuré", spec.name);
            }
            Err(error) => {
                if explicit {
                    return Err(format!("Endpoint de {} invalide : {error}", spec.name));
                }
                eprintln!("- {} ignoré : endpoint invalide ({error})", spec.name);
            }
        }
    }
    if agents.is_empty() {
        return Err("Aucun agent installé avec endpoint configuré.".to_string());
    }
    Ok(agents)
}

async fn run_benchmark(
    proxy: &MeteringProxy,
    agents: &[ResolvedAgent],
    selected: &[Task],
    options: &Options,
) -> FleetBenchmarkReport {
    let mut summaries = Vec::new();
    for agent in agents {
        eprintln!("[benchmark] {} — {}", agent.spec.name, agent.route);
        let mut results = Vec::new();
        for repeat in 1..=options.repeats {
            for task in selected {
                eprintln!("  · {} (run {}/{})…", task.id, repeat, options.repeats);
                proxy.set_route(agent.proxy_route.clone());
                proxy.reset_usage();
                let mut result =
                    run_task_for_agent(agent, task, repeat, options.timeout_secs, options.keep)
                        .await;
                let usage = proxy.usage();
                apply_usage(&mut result, &usage);
                eprintln!(
                    "    {} {} — {:.1} s — {:.4} $ — {} fichier(s), +{} -{} — {} req, {}/{} tok, cache {}{}",
                    if result.success { "✓" } else { "✗" },
                    task.id,
                    result.duration_ms as f64 / 1000.0,
                    result.cost_usd,
                    result.files_changed,
                    result.insertions,
                    result.deletions,
                    result.requests,
                    result.prompt_tokens,
                    result.completion_tokens,
                    result.cache_read_tokens,
                    result
                        .error
                        .as_deref()
                        .map(|error| format!(" — {error}"))
                        .unwrap_or_default()
                );
                results.push(result);
            }
        }
        let tasks_total = results.len();
        let tasks_success = results.iter().filter(|result| result.success).count();
        let total_duration_ms: u64 = results.iter().map(|result| result.duration_ms).sum();
        let total_files_changed: u64 = results.iter().map(|result| result.files_changed).sum();
        let total_insertions: u64 = results.iter().map(|result| result.insertions).sum();
        let total_deletions: u64 = results.iter().map(|result| result.deletions).sum();
        let total_requests: u64 = results.iter().map(|result| result.requests).sum();
        let total_prompt_tokens: u64 = results.iter().map(|result| result.prompt_tokens).sum();
        let total_completion_tokens: u64 =
            results.iter().map(|result| result.completion_tokens).sum();
        let total_cache_read_tokens: u64 =
            results.iter().map(|result| result.cache_read_tokens).sum();
        let total_cache_write_tokens: u64 =
            results.iter().map(|result| result.cache_write_tokens).sum();
        let total_reported_cost_usd: f64 =
            results.iter().map(|result| result.reported_cost_usd).sum();
        let total_estimated_cost_usd: f64 =
            results.iter().map(|result| result.estimated_cost_usd).sum();
        let total_cost_usd: f64 = results.iter().map(|result| result.cost_usd).sum();
        let verify_failures = results
            .iter()
            .filter(|result| !result.verify_passed)
            .count() as u64;
        let integrity_failures = results
            .iter()
            .filter(|result| !result.protected_files_changed.is_empty())
            .count() as u64;
        let runs = results.len() / selected.len().max(1);
        summaries.push(AgentSummary {
            agent_id: agent.spec.id.clone(),
            agent_name: agent.spec.name.clone(),
            provider_id: agent.provider_id.clone(),
            provider_name: agent.provider_name.clone(),
            model: agent.model.clone(),
            route: agent.route.clone(),
            runs,
            tasks_total,
            tasks_success,
            success_rate: if tasks_total == 0 {
                0.0
            } else {
                tasks_success as f64 / tasks_total as f64
            },
            total_duration_ms,
            mean_duration_ms: total_duration_ms / tasks_total.max(1) as u64,
            total_files_changed,
            total_insertions,
            total_deletions,
            total_requests,
            total_prompt_tokens,
            total_completion_tokens,
            total_cache_read_tokens,
            total_cache_write_tokens,
            total_reported_cost_usd,
            total_estimated_cost_usd,
            total_cost_usd,
            verify_failures,
            integrity_failures,
            results,
        });
    }
    FleetBenchmarkReport {
        suite: SUITE.to_string(),
        version: glm_core::APP_VERSION.to_string(),
        generated_at: glm_memory::now_ms(),
        dry_run: false,
        repeats: options.repeats,
        tasks: task_infos(selected),
        fixtures: Vec::new(),
        agents: summaries,
    }
}

fn write_json<T: Serialize>(output: &Path, value: &T) -> Result<(), String> {
    let json = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    std::fs::write(output, json).map_err(|error| error.to_string())
}

fn print_json<T: Serialize>(value: &T) -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string_pretty(value).map_err(|error| error.to_string())?
    );
    Ok(())
}

fn clip(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        value.to_string()
    } else {
        let mut clipped: String = value.chars().take(max.saturating_sub(1)).collect();
        clipped.push('…');
        clipped
    }
}

fn print_report(report: &FleetBenchmarkReport) {
    println!(
        "Benchmark Flotte — {} agent(s), {} tâche(s), {} run(s)",
        report.agents.len(),
        report.tasks.len(),
        report.repeats
    );
    let mut sorted: Vec<&AgentSummary> = report.agents.iter().collect();
    sorted.sort_by(|left, right| {
        right
            .success_rate
            .partial_cmp(&left.success_rate)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(left.mean_duration_ms.cmp(&right.mean_duration_ms))
            .then(left.agent_id.cmp(&right.agent_id))
    });
    println!();
    println!(
        "{:<22} {:>7} {:>9} {:>8} {:>9} {:>13} {:>6} {:>6} {:>6}",
        "Agent",
        "Succès",
        "Durée moy.",
        "Total",
        "Coût",
        "Jetons in/out",
        "Fich.",
        "Ajouts",
        "Suppr."
    );
    for agent in &sorted {
        println!(
            "{:<22} {:>3}/{:<3} {:>8.1}s {:>7.1}s {:>8.4}$ {:>13} {:>6} {:>6} {:>6}",
            clip(&agent.agent_id, 22),
            agent.tasks_success,
            agent.tasks_total,
            agent.mean_duration_ms as f64 / 1000.0,
            agent.total_duration_ms as f64 / 1000.0,
            agent.total_cost_usd,
            clip(
                &format!(
                    "{}/{}",
                    agent.total_prompt_tokens, agent.total_completion_tokens
                ),
                13
            ),
            agent.total_files_changed,
            agent.total_insertions,
            agent.total_deletions
        );
    }
    println!();
    println!("Détail par tâche :");
    print!("{:<22}", "Agent");
    for task in &report.tasks {
        print!(" {:>12}", clip(&task.id, 12));
    }
    println!();
    for agent in &report.agents {
        print!("{:<22}", clip(&agent.agent_id, 22));
        for task in &report.tasks {
            let successes = agent
                .results
                .iter()
                .filter(|result| result.task_id == task.id && result.success)
                .count();
            let total = agent
                .results
                .iter()
                .filter(|result| result.task_id == task.id)
                .count();
            let verdict = if total == 1 {
                if successes == 1 {
                    "OK".to_string()
                } else {
                    "ÉCHEC".to_string()
                }
            } else {
                format!("{successes}/{total}")
            };
            print!(" {:>12}", verdict);
        }
        println!();
    }
    let failures: Vec<(&AgentSummary, &TaskRunResult)> = report
        .agents
        .iter()
        .flat_map(|agent| {
            agent
                .results
                .iter()
                .filter(|result| !result.success)
                .map(move |result| (agent, result))
        })
        .collect();
    if !failures.is_empty() {
        println!("\nÉchecs :");
        for (agent, result) in failures {
            println!(
                "- {} / {} (run {}) : {}",
                agent.agent_id,
                result.task_id,
                result.repeat,
                result.error.as_deref().unwrap_or("échec")
            );
        }
    }
    println!("\nRoutes :");
    for agent in &sorted {
        println!("- {} : {}", agent.agent_id, agent.route);
    }
}

fn print_help() {
    println!(
        "glm benchmark agents — benchmark reproductible de la Flotte\n\n\
Usage :\n\
  glm benchmark agents [options]\n\n\
Chaque agent intégré installé et configuré exécute les mêmes fixtures Git\n\
(isolées dans un dossier temporaire) avec vérification déterministe,\n\
contrôle des fichiers protégés, relevé du diff et comptage des jetons/coût\n\
via un proxy local (prix indicatifs ou coût annoncé par le provider).\n\
Avec --repo, un dépôt Git réel est cloné dans un dossier temporaire.\n\n\
Options :\n\
  --list              Liste les tâches sans exécuter\n\
  --dry-run           Valide les fixtures (échec initial confirmé)\n\
  --agent <id>        Limite le benchmark à un agent (répétable)\n\
  --task <id>         Limite le benchmark à une tâche (répétable)\n\
  --repeat <n>        Nombre de runs par agent et par tâche (défaut : 1)\n\
  --timeout <secondes> Délai maximal par run (défaut : 180)\n\
  --output <fichier>  Écrit le rapport JSON\n\
  --json              Affiche uniquement le rapport JSON\n\
  --keep              Conserve les dossiers temporaires de chaque run\n\
  --repo <chemin>     Dépôt Git réel à benchmarker (clone temporaire du HEAD)\n\
  --goal <texte>      Objectif de la mission sur le dépôt réel (avec --repo)\n\
  --acceptance <texte> Critères d'acceptation (avec --repo)\n\
  --verify <commande> Commande de vérification déterministe (avec --repo)\n\
  --protect <fichier> Fichier protégé (répétable, avec --repo)\n\
  --db <chemin>       Base SQLite alternative (option globale)\n"
    );
}

pub fn run(global: &Global, args: &[String]) -> std::process::ExitCode {
    match args.first().map(String::as_str) {
        Some("agents") => {}
        Some("--help" | "-h") | None => {
            print_help();
            return std::process::ExitCode::SUCCESS;
        }
        Some(other) => {
            eprintln!("Sous-commande benchmark inconnue : {other}\n");
            print_help();
            return std::process::ExitCode::from(2);
        }
    }
    let options = match parse_options(&args[1..]) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}");
            return std::process::ExitCode::from(2);
        }
    };
    let selected = select_tasks(&options);
    if options.list {
        for task in &selected {
            println!("{}\t{}\t{}", task.id, task.title, task.verify_command);
        }
        return std::process::ExitCode::SUCCESS;
    }
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("Runtime asynchrone : {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    if options.dry_run {
        return match run_dry_run(&selected, &options) {
            Ok(_) => std::process::ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                std::process::ExitCode::FAILURE
            }
        };
    }
    let db_path = global
        .db
        .clone()
        .unwrap_or_else(|| glm_core::data_dir().join(glm_memory::DATABASE_FILE));
    let db = match Db::open(&db_path) {
        Ok(db) => db,
        Err(error) => {
            eprintln!("Base SQLite {} : {error}", db_path.display());
            return std::process::ExitCode::FAILURE;
        }
    };
    let proxy = match MeteringProxy::start() {
        Ok(proxy) => proxy,
        Err(error) => {
            eprintln!("Proxy de comptage : {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let agents = match resolve_agents(&db, &options, &proxy) {
        Ok(agents) => agents,
        Err(error) => {
            eprintln!("{error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let report = runtime.block_on(run_benchmark(&proxy, &agents, &selected, &options));
    if let Some(output) = &options.output {
        if let Err(error) = write_json(output, &report) {
            eprintln!("Écriture du rapport : {error}");
            return std::process::ExitCode::FAILURE;
        }
    }
    if options.json {
        if let Err(error) = print_json(&report) {
            eprintln!("Rapport JSON : {error}");
            return std::process::ExitCode::FAILURE;
        }
    } else {
        print_report(&report);
    }
    if report
        .agents
        .iter()
        .all(|agent| agent.tasks_success == agent.tasks_total)
    {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply_reference(task: &Task, repo: &Path) {
        match task.id.as_str() {
            "bug-fix" => {
                write_fixture(
                    &repo.join("calculator.py"),
                    "def add(a, b):\n    return a + b\n",
                )
                .unwrap();
            }
            "long-mission" => {
                write_fixture(
                    &repo.join("math_utils.py"),
                    "def add(a, b):\n    return a + b\n",
                )
                .unwrap();
                write_fixture(
                    &repo.join("string_utils.py"),
                    "def shout(text):\n    return text.upper()\n",
                )
                .unwrap();
                write_fixture(
                    &repo.join("list_utils.py"),
                    "def total(values):\n    return sum(values)\n",
                )
                .unwrap();
            }
            "feature" => {
                write_fixture(
                    &repo.join("stats.py"),
                    "def mean(values):\n    return sum(values) / len(values)\n\n\
def median(values):\n    ordered = sorted(values)\n    middle = len(ordered) // 2\n    if len(ordered) % 2:\n        return ordered[middle]\n    return (ordered[middle - 1] + ordered[middle]) / 2\n\n\
def range_(values):\n    return max(values) - min(values)\n",
                )
                .unwrap();
            }
            "document" => {
                write_fixture(
                    &repo.join("RAPPORT.txt"),
                    "stylo: 3 x 2.50 = 7.50\ncahier: 2 x 4.00 = 8.00\ngomme: 5 x 1.20 = 6.00\nTotal: 21.50\n",
                )
                .unwrap();
            }
            "audit" => {
                write_fixture(
                    &repo.join("AUDIT.md"),
                    "# Audit\n\nInjection SQL par f-string dans auth.py. Utiliser une requête paramétrée avec un placeholder.\n",
                )
                .unwrap();
            }
            other => panic!("référence manquante pour {other}"),
        }
    }

    #[test]
    fn fixtures_fail_before_and_pass_with_reference_solution() {
        for task in tasks() {
            let directory = tempfile::tempdir().expect("répertoire");
            let sha = prepare_fixture(&task, directory.path()).expect("fixture");
            let output = run_verify(directory.path(), &task.verify_command).expect("verify");
            assert!(
                !output.status.success(),
                "{} doit échouer avant la mission",
                task.id
            );
            let snapshot = snapshot_protected(directory.path(), &task).expect("snapshot");
            apply_reference(&task, directory.path());
            let output = run_verify(directory.path(), &task.verify_command).expect("verify");
            assert!(
                output.status.success(),
                "{} référence en échec : {}",
                task.id,
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(changed_protected(directory.path(), &snapshot).is_empty());
            let (files, insertions, deletions) = diff_stats(directory.path(), &sha).expect("diff");
            assert!(files >= 1, "{} : aucun fichier modifié", task.id);
            assert!(insertions + deletions >= 1, "{} : diff vide", task.id);
        }
    }

    #[test]
    fn detects_protected_file_modification() {
        let task = tasks()
            .into_iter()
            .find(|task| task.id == "bug-fix")
            .expect("bug-fix");
        let directory = tempfile::tempdir().expect("répertoire");
        prepare_fixture(&task, directory.path()).expect("fixture");
        let snapshot = snapshot_protected(directory.path(), &task).expect("snapshot");
        write_fixture(&directory.path().join("test_calculator.py"), "# modifié\n").unwrap();
        assert_eq!(
            changed_protected(directory.path(), &snapshot),
            vec!["test_calculator.py".to_string()]
        );
    }

    #[test]
    fn materializes_private_plan_and_nested_file() {
        let directory = tempfile::tempdir().expect("répertoire");
        let plan = EndpointPlan {
            env: vec![("HOME".into(), FLEET_DIR_TOKEN.into())],
            pre_args: vec![FLEET_DIR_TOKEN.into()],
            args: vec![format!("{FLEET_DIR_TOKEN}/arg")],
            files: vec![glm_agents::EndpointFile {
                name: "data/settings/providers.json".into(),
                content: format!("{{\"dir\":\"{FLEET_DIR_TOKEN}\"}}"),
                mode: 0o600,
            }],
            persistent: false,
        };
        let env = materialize_plan(&plan, directory.path()).expect("plan");
        let dir_text = directory.path().to_string_lossy().into_owned();
        assert_eq!(env, vec![("HOME".to_string(), dir_text.clone())]);
        let file = directory.path().join("data/settings/providers.json");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            format!("{{\"dir\":\"{dir_text}\"}}")
        );
        let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let parent_mode = std::fs::metadata(directory.path().join("data"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(parent_mode, 0o700);
    }

    #[test]
    fn parses_options_and_rejects_unknown_ids() {
        let options = parse_options(&[
            "--agent".into(),
            "qwen".into(),
            "--task".into(),
            "feature".into(),
            "--repeat".into(),
            "2".into(),
            "--timeout".into(),
            "90".into(),
            "--json".into(),
        ])
        .expect("options");
        assert_eq!(options.agents, vec!["qwen".to_string()]);
        assert_eq!(options.tasks, vec!["feature".to_string()]);
        assert_eq!(options.repeats, 2);
        assert_eq!(options.timeout_secs, 90);
        assert!(options.json);
        assert!(parse_options(&["--task".into(), "inconnue".into()]).is_err());
        assert!(parse_options(&["--agent".into(), "aider".into()]).is_err());
        assert!(parse_options(&["--repeat".into(), "0".into()]).is_err());
        let repo_options = parse_options(&[
            "--repo".into(),
            "/tmp/depot".into(),
            "--goal".into(),
            "Corrige le bug".into(),
            "--verify".into(),
            "python3 -m unittest -q".into(),
            "--protect".into(),
            "tests/test_x.py".into(),
        ])
        .expect("options dépôt réel");
        assert_eq!(repo_options.repo, Some(PathBuf::from("/tmp/depot")));
        assert_eq!(
            repo_options.verify.as_deref(),
            Some("python3 -m unittest -q")
        );
        assert_eq!(repo_options.protect, vec!["tests/test_x.py".to_string()]);
        assert!(parse_options(&["--repo".into(), "/tmp/depot".into()]).is_err());
        assert!(parse_options(&[
            "--repo".into(),
            "/tmp/depot".into(),
            "--goal".into(),
            "g".into(),
            "--verify".into(),
            "true".into(),
            "--task".into(),
            "bug-fix".into(),
        ])
        .is_err());
    }
}
