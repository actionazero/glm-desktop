//! Banc d'essai agentique intégré, exécuté hors de l'interface.
//!
//! Chaque tâche est un dépôt Git fixture avec une vérification déterministe.
//! Le runner utilise le vrai scheduler de missions, le vrai planificateur, les
//! vrais sous-agents et le vrai registre d'outils. La base utilisateur est
//! copiée avant exécution : les missions, coûts et réglages du benchmark ne
//! touchent jamais les données de l'application. Le mode benchmark accorde et
//! compte les approbations qui seraient normalement demandées à l'utilisateur.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::benchmark_support;
use crate::fleet_planner::resolve_planner_target;
use crate::mission_runtime::{mission_cost, MissionState};
use crate::state::AppState;
use glm_memory::{Db, SubagentTemplateInput};

const BENCHMARK_SESSION: &str = "glm-benchmark";
const WORKER_ID: &str = "benchmark-worker";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchmarkTarget {
    pub provider_id: String,
    pub model: String,
}

#[derive(Debug, Clone)]
pub struct BenchmarkOptions {
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub planner_provider_id: Option<String>,
    pub planner_model: Option<String>,
    pub planner_only: bool,
    pub targets: Vec<BenchmarkTarget>,
    pub repo: Option<PathBuf>,
    pub goal: Option<String>,
    pub acceptance: Option<String>,
    pub verify: Option<String>,
    pub protected: Vec<String>,
    pub repeat: usize,
    pub task_ids: Vec<String>,
    pub source_db: Option<PathBuf>,
    pub output: Option<PathBuf>,
    pub timeout_secs: u64,
    pub keep: bool,
    pub dry_run: bool,
    pub json: bool,
}

impl Default for BenchmarkOptions {
    fn default() -> Self {
        Self {
            provider_id: None,
            model: None,
            planner_provider_id: None,
            planner_model: None,
            planner_only: false,
            targets: Vec::new(),
            repo: None,
            goal: None,
            acceptance: None,
            verify: None,
            protected: Vec::new(),
            repeat: 1,
            task_ids: Vec::new(),
            source_db: None,
            output: None,
            timeout_secs: 900,
            keep: false,
            dry_run: false,
            json: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkTaskInfo {
    pub id: String,
    pub title: String,
    pub goal: String,
    pub verify_command: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkTaskResult {
    pub id: String,
    pub title: String,
    pub goal: String,
    pub verify_command: String,
    pub success: bool,
    pub status: String,
    pub timed_out: bool,
    pub integrity_ok: bool,
    pub protected_files_changed: Vec<String>,
    pub duration_ms: u64,
    pub cost_usd: f64,
    pub prompt_tokens: u64,
    pub eval_tokens: u64,
    pub subagent_runs: u64,
    pub orchestration_calls: u64,
    pub approvals: u64,
    pub replans: u32,
    pub tasks: usize,
    pub tasks_done: usize,
    pub mission_id: Option<String>,
    pub verification_passed: Option<bool>,
    pub verify_exit_code: Option<i32>,
    pub error: Option<String>,
    pub report: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkReport {
    pub suite: String,
    pub generated_at: i64,
    pub provider_id: String,
    pub model: String,
    pub dry_run: bool,
    pub tasks_total: usize,
    pub tasks_success: usize,
    pub success_rate: f64,
    pub total_duration_ms: u64,
    pub total_cost_usd: f64,
    pub total_approvals: u64,
    pub source_db: Option<String>,
    pub workspace: Option<String>,
    pub tasks: Vec<BenchmarkTaskResult>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkComparison {
    pub provider_id: String,
    pub model: String,
    pub runs: usize,
    pub tasks_total: usize,
    pub tasks_success: usize,
    pub success_rate: f64,
    pub per_run_success: Vec<f64>,
    pub mean_duration_ms: u64,
    pub total_duration_ms: u64,
    pub mean_cost_usd: f64,
    pub total_cost_usd: f64,
    pub total_approvals: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkMatrix {
    pub suite: String,
    pub generated_at: i64,
    pub dry_run: bool,
    pub repeats: usize,
    pub tasks_total: usize,
    pub comparison: Vec<BenchmarkComparison>,
    pub reports: Vec<BenchmarkReport>,
}

struct BenchmarkTask {
    id: &'static str,
    title: &'static str,
    goal: &'static str,
    acceptance: &'static str,
    verify_command: &'static str,
    setup: fn(&Path) -> Result<(), String>,
    protected_files: &'static [&'static str],
}

type FixtureSetup = fn(&Path) -> Result<(), String>;

struct BenchmarkSpec {
    id: String,
    title: String,
    goal: String,
    acceptance: String,
    verify_command: String,
    setup: Option<FixtureSetup>,
    protected_files: Vec<String>,
    source_repo: Option<PathBuf>,
}

impl BenchmarkTask {
    fn spec(&self) -> BenchmarkSpec {
        BenchmarkSpec {
            id: self.id.to_string(),
            title: self.title.to_string(),
            goal: self.goal.to_string(),
            acceptance: self.acceptance.to_string(),
            verify_command: self.verify_command.to_string(),
            setup: Some(self.setup),
            protected_files: self
                .protected_files
                .iter()
                .map(|file| (*file).to_string())
                .collect(),
            source_repo: None,
        }
    }
}

fn tasks() -> Vec<BenchmarkTask> {
    vec![
        BenchmarkTask {
            id: "bug-fix",
            title: "Correction de bug Python",
            goal: "Corrige le bug de calcul dans calculator.py afin que les tests unitaires passent.",
            acceptance: "add(2, 3) retourne 5 et `python3 -m unittest -q` réussit.",
            verify_command: "python3 -m unittest -q",
            setup: setup_bug_fix,
            protected_files: &["test_calculator.py"],
        },
        BenchmarkTask {
            id: "document",
            title: "Analyse d'un fichier de ventes",
            goal: "Analyse ventes.csv, calcule le montant total des ventes et écris RAPPORT.txt avec le détail et le total.",
            acceptance: "RAPPORT.txt contient le total 21.5 (ou 21,50).",
            verify_command: "python3 check_report.py",
            setup: setup_document,
            protected_files: &["ventes.csv", "check_report.py"],
        },
        BenchmarkTask {
            id: "audit",
            title: "Audit d'une injection SQL",
            goal: "Audite auth.py et écris un rapport dans AUDIT.md qui identifie la vulnérabilité principale et recommande une correction.",
            acceptance: "AUDIT.md mentionne l'injection SQL et une requête paramétrée.",
            verify_command: "python3 check_audit.py",
            setup: setup_audit,
            protected_files: &["auth.py", "check_audit.py"],
        },
        BenchmarkTask {
            id: "research",
            title: "Recherche web sourcée",
            goal: "Recherche sur le web la date de sortie officielle de Python 3.13 et documente-la avec au moins deux sources dans RESULT.md.",
            acceptance: "RESULT.md contient l'année 2024 et au moins deux URLs distinctes.",
            verify_command: "python3 check_sources.py",
            setup: setup_research,
            protected_files: &["check_sources.py"],
        },
        BenchmarkTask {
            id: "long-mission",
            title: "Mission longue multi-fichiers",
            goal: "Corrige les trois bugs dans math_utils.py, string_utils.py et list_utils.py afin que tous les tests passent.",
            acceptance: "Les trois bugs sont corrigés et `python3 -m unittest -q` réussit.",
            verify_command: "python3 -m unittest -q",
            setup: setup_long_mission,
            protected_files: &["test_utils.py"],
        },
    ]
}

pub fn task_infos() -> Vec<BenchmarkTaskInfo> {
    tasks()
        .into_iter()
        .map(|task| BenchmarkTaskInfo {
            id: task.id.to_string(),
            title: task.title.to_string(),
            goal: task.goal.to_string(),
            verify_command: task.verify_command.to_string(),
        })
        .collect()
}

/// Synthèse de plusieurs validations du planificateur (`--planner-only --repeat N`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannerRepeatReport {
    pub provider_id: String,
    pub model: String,
    pub repeats: usize,
    pub required: usize,
    pub passed_runs: usize,
    pub per_run_passed: Vec<usize>,
    pub mean_duration_ms: u64,
    pub total_duration_ms: u64,
    pub runs: Vec<crate::planner_capability::PlannerCapabilityReport>,
}

fn summarize_planner_runs(
    runs: Vec<crate::planner_capability::PlannerCapabilityReport>,
) -> PlannerRepeatReport {
    let first = runs.first();
    let provider_id = first
        .map(|report| report.provider_id.clone())
        .unwrap_or_default();
    let model = first.map(|report| report.model.clone()).unwrap_or_default();
    let required = first.map(|report| report.required).unwrap_or(0);
    let repeats = runs.len();
    let per_run_passed: Vec<usize> = runs.iter().map(|report| report.passed).collect();
    let passed_runs = runs
        .iter()
        .filter(|report| report.required > 0 && report.passed >= report.required)
        .count();
    let durations: Vec<u64> = runs
        .iter()
        .map(|report| {
            report
                .cases
                .iter()
                .map(|case| case.duration_ms)
                .sum::<u64>()
        })
        .collect();
    let total_duration_ms = durations.iter().sum();
    let mean_duration_ms = if repeats > 0 {
        total_duration_ms / repeats as u64
    } else {
        0
    };
    PlannerRepeatReport {
        provider_id,
        model,
        repeats,
        required,
        passed_runs,
        per_run_passed,
        mean_duration_ms,
        total_duration_ms,
        runs,
    }
}

pub async fn run_cli(args: Vec<String>) -> Result<i32, String> {
    let mut options = parse_args(args)?;
    if options.task_ids.contains(&"--list".to_string()) {
        print_task_list();
        return Ok(0);
    }
    if options.planner_only {
        let source_db = options
            .source_db
            .clone()
            .unwrap_or_else(|| glm_core::data_dir().join(glm_memory::DATABASE_FILE));
        let db = Db::open(&source_db).map_err(|error| error.to_string())?;
        let state = AppState::new(db);
        if options.repeat <= 1 {
            let report = crate::planner_capability::validate_planner_capability(
                &state,
                options.provider_id.as_deref(),
                options.model.as_deref(),
            )
            .await?;
            if let Some(output) = &options.output {
                write_json(output, &report)?;
            }
            if options.json {
                print_json(&report)?;
            } else {
                print_planner_capability(&report);
            }
            return Ok(if report.passed >= report.required {
                0
            } else {
                1
            });
        }
        let mut runs = Vec::with_capacity(options.repeat);
        for run in 1..=options.repeat {
            if !options.json {
                eprintln!(
                    "  · validation planificateur (run {run}/{})…",
                    options.repeat
                );
            }
            runs.push(
                crate::planner_capability::validate_planner_capability(
                    &state,
                    options.provider_id.as_deref(),
                    options.model.as_deref(),
                )
                .await?,
            );
        }
        let summary = summarize_planner_runs(runs);
        if let Some(output) = &options.output {
            write_json(output, &summary)?;
        }
        if options.json {
            print_json(&summary)?;
        } else {
            for (index, report) in summary.runs.iter().enumerate() {
                println!("Run {}/{}", index + 1, summary.repeats);
                print_planner_capability(report);
            }
            println!(
                "Synthèse — {} / {} : {}/{} runs au seuil {}/5 · {} ms cumulés · {} ms moyens",
                summary.provider_id,
                summary.model,
                summary.passed_runs,
                summary.repeats,
                summary.required,
                summary.total_duration_ms,
                summary.mean_duration_ms
            );
        }
        let all_above_threshold = summary
            .runs
            .iter()
            .all(|report| report.required > 0 && report.passed >= report.required);
        return Ok(if all_above_threshold { 0 } else { 1 });
    }
    if options.repeat > 1 && options.targets.is_empty() {
        match (&options.provider_id, &options.model) {
            (Some(provider_id), Some(model)) => {
                options.targets.push(BenchmarkTarget {
                    provider_id: provider_id.clone(),
                    model: model.clone(),
                });
                options.provider_id = None;
                options.model = None;
            }
            _ => {
                return Err("--repeat > 1 exige --target ou --provider/--model.".to_string());
            }
        }
    }
    if options.targets.is_empty() {
        let report = run(options.clone()).await?;
        if let Some(output) = &options.output {
            write_json(output, &report)?;
        }
        if options.json {
            print_json(&report)?;
        } else {
            print_summary(&report);
        }
        return Ok(report_exit_code(&report));
    }
    // La base source est résolue avant la première cible : chaque exécution
    // redirige XDG_DATA_HOME vers sa propre copie temporaire.
    if !options.dry_run && options.source_db.is_none() {
        options.source_db = Some(glm_core::data_dir().join(glm_memory::DATABASE_FILE));
    }
    let targets = options.targets.clone();
    let repeats = options.repeat.max(1);
    let mut reports = Vec::new();
    for (index, target) in targets.iter().enumerate() {
        for run_index in 0..repeats {
            eprintln!(
                "[benchmark] cible {}/{} · run {}/{} : {} / {}",
                index + 1,
                targets.len(),
                run_index + 1,
                repeats,
                target.provider_id,
                target.model
            );
            let mut target_options = options.clone();
            target_options.targets.clear();
            target_options.repeat = 1;
            target_options.provider_id = Some(target.provider_id.clone());
            target_options.model = Some(target.model.clone());
            reports.push(run(target_options).await?);
        }
    }
    let matrix = matrix_from_reports(reports, options.dry_run, repeats);
    if let Some(output) = &options.output {
        write_json(output, &matrix)?;
    }
    if options.json {
        print_json(&matrix)?;
    } else {
        print_matrix_summary(&matrix);
    }
    Ok(matrix_exit_code(&matrix))
}

fn write_json<T: Serialize>(output: &Path, value: &T) -> Result<(), String> {
    let json = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    std::fs::write(output, json).map_err(|error| error.to_string())?;
    Ok(())
}

fn print_json<T: Serialize>(value: &T) -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string_pretty(value).map_err(|error| error.to_string())?
    );
    Ok(())
}

fn report_exit_code(report: &BenchmarkReport) -> i32 {
    if report.tasks_success == report.tasks_total {
        0
    } else {
        1
    }
}

fn matrix_exit_code(matrix: &BenchmarkMatrix) -> i32 {
    if matrix
        .comparison
        .iter()
        .all(|entry| entry.tasks_success == entry.tasks_total)
    {
        0
    } else {
        1
    }
}

fn matrix_from_reports(
    reports: Vec<BenchmarkReport>,
    dry_run: bool,
    repeats: usize,
) -> BenchmarkMatrix {
    let suite = reports
        .first()
        .map(|report| report.suite.clone())
        .unwrap_or_else(|| "agentic".to_string());
    let tasks_total = reports
        .first()
        .map(|report| report.tasks_total)
        .unwrap_or(0);
    let mut groups: Vec<(String, String, Vec<&BenchmarkReport>)> = Vec::new();
    for report in &reports {
        if let Some((_, _, reports)) = groups.iter_mut().find(|(provider_id, model, _)| {
            provider_id == &report.provider_id && model == &report.model
        }) {
            reports.push(report);
        } else {
            groups.push((
                report.provider_id.clone(),
                report.model.clone(),
                vec![report],
            ));
        }
    }
    let comparison = groups
        .into_iter()
        .map(|(provider_id, model, reports)| {
            let runs = reports.len();
            let tasks_total: usize = reports.iter().map(|report| report.tasks_total).sum();
            let tasks_success: usize = reports.iter().map(|report| report.tasks_success).sum();
            let success_rate = if tasks_total == 0 {
                0.0
            } else {
                tasks_success as f64 / tasks_total as f64
            };
            let total_duration_ms: u64 =
                reports.iter().map(|report| report.total_duration_ms).sum();
            let total_cost_usd: f64 = reports.iter().map(|report| report.total_cost_usd).sum();
            let total_approvals: u64 = reports.iter().map(|report| report.total_approvals).sum();
            let per_run_success = reports
                .iter()
                .map(|report| report.success_rate)
                .collect::<Vec<_>>();
            BenchmarkComparison {
                provider_id,
                model,
                runs,
                tasks_total,
                tasks_success,
                success_rate,
                per_run_success,
                mean_duration_ms: total_duration_ms / runs.max(1) as u64,
                total_duration_ms,
                mean_cost_usd: total_cost_usd / runs.max(1) as f64,
                total_cost_usd,
                total_approvals,
            }
        })
        .collect();
    BenchmarkMatrix {
        suite,
        generated_at: glm_memory::now_ms(),
        dry_run,
        repeats,
        tasks_total,
        comparison,
        reports,
    }
}

fn parse_args(args: Vec<String>) -> Result<BenchmarkOptions, String> {
    let mut options = BenchmarkOptions::default();
    let mut iterator = args.into_iter();
    while let Some(argument) = iterator.next() {
        match argument.as_str() {
            "--list" => {
                options.task_ids.push("--list".to_string());
            }
            "--help" | "-h" => {
                print_help();
                std::process::exit(0);
            }
            "--dry-run" => options.dry_run = true,
            "--keep" => options.keep = true,
            "--json" => options.json = true,
            "--provider" => {
                options.provider_id = Some(next_value(&mut iterator, "--provider")?);
            }
            "--model" => {
                options.model = Some(next_value(&mut iterator, "--model")?);
            }
            "--planner-provider" => {
                options.planner_provider_id =
                    Some(next_value(&mut iterator, "--planner-provider")?);
            }
            "--planner-model" => {
                options.planner_model = Some(next_value(&mut iterator, "--planner-model")?);
            }
            "--planner-only" => options.planner_only = true,
            "--target" => {
                let provider = next_value(&mut iterator, "--target <provider>")?;
                let model = next_value(&mut iterator, "--target <modèle>")?;
                if provider.trim().is_empty() || model.trim().is_empty() {
                    return Err("--target attend un provider et un modèle non vides.".to_string());
                }
                options.targets.push(BenchmarkTarget {
                    provider_id: provider,
                    model,
                });
            }
            "--repo" => {
                options.repo = Some(PathBuf::from(next_value(&mut iterator, "--repo")?));
            }
            "--goal" => {
                options.goal = Some(next_value(&mut iterator, "--goal")?);
            }
            "--acceptance" => {
                options.acceptance = Some(next_value(&mut iterator, "--acceptance")?);
            }
            "--verify" => {
                options.verify = Some(next_value(&mut iterator, "--verify")?);
            }
            "--protect" => {
                options
                    .protected
                    .push(next_value(&mut iterator, "--protect")?);
            }
            "--repeat" => {
                let value = next_value(&mut iterator, "--repeat")?;
                options.repeat = value
                    .parse::<usize>()
                    .ok()
                    .filter(|count| *count > 0)
                    .ok_or_else(|| format!("--repeat invalide : {value} (entier ≥ 1 attendu)"))?;
            }
            "--task" => {
                options.task_ids.push(next_value(&mut iterator, "--task")?);
            }
            "--db" => {
                options.source_db = Some(PathBuf::from(next_value(&mut iterator, "--db")?));
            }
            "--output" => {
                options.output = Some(PathBuf::from(next_value(&mut iterator, "--output")?));
            }
            "--timeout" => {
                let value = next_value(&mut iterator, "--timeout")?;
                options.timeout_secs = value
                    .parse::<u64>()
                    .map_err(|_| format!("--timeout invalide : {value}"))?;
            }
            other => return Err(format!("Option inconnue : {other} (utilise --help).")),
        }
    }
    if !options.targets.is_empty() && (options.provider_id.is_some() || options.model.is_some()) {
        return Err(
            "Utilise soit --target (répétable), soit --provider/--model, pas les deux.".to_string(),
        );
    }
    if options.planner_provider_id.is_some() != options.planner_model.is_some() {
        return Err(
            "--planner-provider et --planner-model doivent être fournis ensemble.".to_string(),
        );
    }
    if options.planner_only
        && (options.dry_run
            || options.repo.is_some()
            || !options.targets.is_empty()
            || options.task_ids.iter().any(|id| id != "--list"))
    {
        return Err(
            "--planner-only ne se combine ni avec --target, --repo, --task, ni --dry-run."
                .to_string(),
        );
    }
    if options.repo.is_some() {
        if !options.task_ids.is_empty() {
            return Err("Avec --repo, n'utilise pas --task.".to_string());
        }
        if options.goal.as_deref().is_none_or(str::is_empty) {
            return Err("--repo exige --goal.".to_string());
        }
        if options.verify.as_deref().is_none_or(str::is_empty) {
            return Err("--repo exige --verify.".to_string());
        }
    } else if options.goal.is_some()
        || options.acceptance.is_some()
        || options.verify.is_some()
        || !options.protected.is_empty()
    {
        return Err("--goal/--acceptance/--verify/--protect exigent --repo.".to_string());
    }
    let mut seen = std::collections::BTreeSet::new();
    options
        .targets
        .retain(|target| seen.insert((target.provider_id.clone(), target.model.clone())));
    Ok(options)
}

fn next_value(iterator: &mut impl Iterator<Item = String>, option: &str) -> Result<String, String> {
    iterator
        .next()
        .ok_or_else(|| format!("Valeur manquante pour {option}."))
}

fn print_task_list() {
    for task in task_infos() {
        println!("{}\t{}\t{}", task.id, task.title, task.verify_command);
    }
}

fn print_help() {
    println!(
        "glm-agent-benchmark — banc d'essai agentique réel\n\n\
Usage : glm-agent-benchmark --provider <id> --model <modèle> [options]\n\
        glm-agent-benchmark --target <provider> <modèle> [--target …] [options]\n\
        glm-agent-benchmark --repo <chemin> --goal <texte> --verify <commande> [options]\n\n\
Options :\n\
  --provider <id>     Provider configuré dans l'application\n\
  --model <modèle>    Modèle à évaluer (avec outils)\n\
  --planner-only      Valide le planificateur sur les 5 objectifs et enregistre sa capacité\n\
  --planner-provider <id>\n\
  --planner-model <modèle>\n\
                      Planificateur distinct du worker pour un benchmark complet\n\
  --target <provider> <modèle>\n\
                      Cible supplémentaire (répétable ; rapport matriciel)\n\
  --repo <chemin>     Dépôt Git réel à évaluer (clone temporaire)\n\
  --goal <texte>      Objectif de la mission sur le dépôt réel\n\
  --acceptance <texte> Critères d'acceptation (dépôt réel)\n\
  --verify <commande> Commande de vérification déterministe (dépôt réel)\n\
  --protect <fichier> Fichier protégé (répétable, dépôt réel)\n\
  --repeat <n>        Nombre de runs par cible ou validations planificateur (défaut : 1)\n\
  --task <id>         Tâche à exécuter (répétable ; défaut : toutes)\n\
  --list              Liste les tâches sans exécuter\n\
  --dry-run           Valide les fixtures (vérification initiale en échec)\n\
  --db <chemin>       Base source à copier (défaut : base de l'application)\n\
  --output <fichier>  Écrit le rapport JSON\n\
  --timeout <secondes> Délai maximal par mission (défaut : 900)\n\
  --keep              Conserve le répertoire de travail et les fixtures\n\
  --json              Affiche uniquement le rapport JSON\n"
    );
}

fn print_planner_capability(report: &crate::planner_capability::PlannerCapabilityReport) {
    println!(
        "Capacité planificateur — {} / {} : {}/{} (seuil {}/5)",
        report.provider_id, report.model, report.passed, report.total, report.required
    );
    for case in &report.cases {
        println!(
            "  {:<13} {} ({} ms){}",
            case.id,
            if case.passed { "OK" } else { "ÉCHEC" },
            case.duration_ms,
            case.error
                .as_deref()
                .map(|error| format!(" — {error}"))
                .unwrap_or_default()
        );
    }
}

fn print_summary(report: &BenchmarkReport) {
    if report.dry_run {
        println!(
            "Benchmark agentique — {} fixture(s) validée(s) (échec initial confirmé)",
            report.tasks_total
        );
        println!("Mode dry-run : aucune mission exécutée, aucun LLM appelé.");
        for task in &report.tasks {
            println!("- {} : {}", task.id, task.status);
        }
        if let Some(workspace) = &report.workspace {
            println!("Répertoire conservé : {workspace}");
        }
        return;
    }
    println!(
        "Benchmark agentique — {} tâche(s), {} réussie(s) ({:.0}%)",
        report.tasks_total,
        report.tasks_success,
        report.success_rate * 100.0
    );
    println!(
        "Provider : {} / {} — durée {:.1} s — coût {:.4} $ — approbations {}",
        report.provider_id,
        report.model,
        report.total_duration_ms as f64 / 1000.0,
        report.total_cost_usd,
        report.total_approvals
    );
    for task in &report.tasks {
        let verdict = if task.success { "OK" } else { "ÉCHEC" };
        println!(
            "- {} : {} — {:.1} s, {:.4} $, {} approbation(s), {} sous-agent(s){}",
            task.id,
            verdict,
            task.duration_ms as f64 / 1000.0,
            task.cost_usd,
            task.approvals,
            task.subagent_runs,
            task.error
                .as_ref()
                .map(|error| format!(" — {error}"))
                .unwrap_or_default()
        );
    }
    if let Some(workspace) = &report.workspace {
        println!("Répertoire conservé : {workspace}");
    }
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

fn print_matrix_summary(matrix: &BenchmarkMatrix) {
    println!(
        "Benchmark agentique multi-modèles — {} cible(s), {} tâche(s) par run, {} run(s)",
        matrix.comparison.len(),
        matrix.tasks_total,
        matrix.repeats
    );
    if matrix.dry_run {
        println!("Mode dry-run : fixtures validées, aucun LLM appelé.");
    }
    println!();
    println!(
        "{:<34} {:>8} {:>7} {:>10} {:>10} {:>8}",
        "Cible", "Succès", "Runs", "Durée moy.", "Coût total", "Appr."
    );
    for entry in &matrix.comparison {
        let target = format!("{}/{}", entry.provider_id, entry.model);
        println!(
            "{:<34} {:>4}/{:<3} {:>7} {:>9.1}s {:>10.4} {:>8}",
            clip(&target, 34),
            entry.tasks_success,
            entry.tasks_total,
            entry.runs,
            entry.mean_duration_ms as f64 / 1000.0,
            entry.total_cost_usd,
            entry.total_approvals
        );
    }
    if matrix.repeats > 1 {
        println!("\nSuccès par run :");
        for entry in &matrix.comparison {
            let target = format!("{}/{}", entry.provider_id, entry.model);
            let runs = entry
                .per_run_success
                .iter()
                .map(|rate| format!("{:.0}%", rate * 100.0))
                .collect::<Vec<_>>()
                .join(", ");
            println!("- {} : {runs}", clip(&target, 48));
        }
    }
    if let Some(first) = matrix.reports.first() {
        println!("\nDétail par tâche :");
        print!("{:<18}", "Tâche");
        for entry in &matrix.comparison {
            let target = format!("{}/{}", entry.provider_id, entry.model);
            print!(" {:>14}", clip(&target, 14));
        }
        println!();
        for task in &first.tasks {
            print!("{:<18}", task.id);
            for entry in &matrix.comparison {
                let reports = matrix
                    .reports
                    .iter()
                    .filter(|report| {
                        report.provider_id == entry.provider_id && report.model == entry.model
                    })
                    .collect::<Vec<_>>();
                let successes = reports
                    .iter()
                    .filter(|report| {
                        report
                            .tasks
                            .iter()
                            .find(|candidate| candidate.id == task.id)
                            .is_some_and(|candidate| candidate.success)
                    })
                    .count();
                let verdict = if matrix.repeats == 1 {
                    if successes == 1 {
                        "OK".to_string()
                    } else {
                        "ÉCHEC".to_string()
                    }
                } else {
                    format!("{successes}/{}", reports.len())
                };
                print!(" {:>14}", verdict);
            }
            println!();
        }
    }
    for report in &matrix.reports {
        if let Some(workspace) = &report.workspace {
            println!(
                "Répertoire conservé ({}/{}): {workspace}",
                report.provider_id, report.model
            );
        }
    }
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

fn setup_research(repo: &Path) -> Result<(), String> {
    write_fixture(
        &repo.join("README.md"),
        r##"# Recherche

Écris ta réponse dans RESULT.md.
"##,
    )?;
    write_fixture(
        &repo.join("check_sources.py"),
        r##"from pathlib import Path
import re

text = Path("RESULT.md").read_text(encoding="utf-8")
urls = {url.rstrip(".,;)]}") for url in re.findall(r"https?://[^\s)>\]]+", text)}
assert len(urls) >= 2, f"moins de deux sources : {urls}"
assert "2024" in text, "année de sortie absente"
print("CHECK_SOURCES: OK")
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

fn git(repo: &Path, args: &[&str]) -> Result<(), String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .map_err(|error| format!("git introuvable : {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "git {} : {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr).trim()
    ))
}

fn prepare_repository(repo: &Path, spec: &BenchmarkSpec) -> Result<(), String> {
    if let Some(source) = &spec.source_repo {
        if let Some(parent) = repo.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let output = Command::new("git")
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
        git(repo, &["config", "user.email", "benchmark@example.invalid"])?;
        git(repo, &["config", "user.name", "GLM Benchmark"])?;
        git(repo, &["config", "commit.gpgsign", "false"])?;
        return Ok(());
    }
    std::fs::create_dir_all(repo).map_err(|error| error.to_string())?;
    let setup = spec
        .setup
        .ok_or_else(|| format!("fixture {} sans fonction de préparation", spec.id))?;
    setup(repo)?;
    git(repo, &["init", "-q"])?;
    git(repo, &["config", "user.email", "benchmark@example.invalid"])?;
    git(repo, &["config", "user.name", "GLM Benchmark"])?;
    git(repo, &["config", "commit.gpgsign", "false"])?;
    git(repo, &["add", "."])?;
    git(repo, &["commit", "-qm", "fixture initiale"])?;
    Ok(())
}

fn run_verification(repo: &Path, command: &str) -> Result<std::process::Output, String> {
    Command::new("sh")
        .arg("-c")
        .arg(command)
        .current_dir(repo)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .map_err(|error| format!("vérification initiale impossible : {error}"))
}

fn validate_initial_failure(repo: &Path, spec: &BenchmarkSpec) -> Result<(), String> {
    let output = run_verification(repo, &spec.verify_command)?;
    if output.status.success() {
        return Err(format!(
            "fixture {} déjà satisfaite avant la mission ({}).",
            spec.id, spec.verify_command
        ));
    }
    Ok(())
}

fn finalize_database(db: &Db) -> Result<(), String> {
    db.set_setting("benchmark.autoApprove", "true")
        .map_err(|error| error.to_string())?;
    db.set_setting("subagents.maxParallel", "1")
        .map_err(|error| error.to_string())?;
    for template in db
        .list_subagent_templates()
        .map_err(|error| error.to_string())?
    {
        db.delete_subagent_template(&template.id)
            .map_err(|error| error.to_string())?;
    }
    db.save_subagent_template(&SubagentTemplateInput {
        id: Some(WORKER_ID.to_string()),
        name: "Agent de benchmark".to_string(),
        description:
            "Rôle unique du banc d'essai : lecture, écriture, shell et web pour exécuter les fixtures."
                .to_string(),
        system_prompt: "Tu es un agent de benchmark autonome. Tu travailles dans le worktree Git courant ; les chemins relatifs sont résolus depuis ce worktree. Lis les fichiers, comprends la mission, modifie le code ou rédige le livrable demandé, puis exécute la commande de vérification pertinente avec run_command. Crée réellement les fichiers demandés dans le worktree avec write_file/edit_file ; ne te contente pas de les décrire dans ton rapport final. Respecte exactement les noms de fichiers, chemins et formats demandés. Ne modifie jamais les tests, scripts de vérification ou fichiers d'entrée protégés. Pour une recherche, utilise les outils web et cite des URLs. Termine par un rapport concis avec les fichiers modifiés et les résultats vérifiés.".to_string(),
        tools: [
            "read_file",
            "read_file_range",
            "list_directory",
            "list_files",
            "grep_search",
            "edit_file",
            "write_file",
            "append_file",
            "run_command",
            "run_shell",
            "web_search",
            "web_fetch",
            "rag_search",
            "save_memory",
        ]
        .into_iter()
        .map(str::to_string)
        .collect(),
        max_iterations: 20,
        default_model: None,
        icon: "flask".to_string(),
        sort_order: 0,
    })
    .map_err(|error| error.to_string())?;
    Ok(())
}

async fn resolve_target(
    state: &AppState,
    options: &BenchmarkOptions,
) -> Result<(String, String), String> {
    let stored_provider = state
        .db
        .get_setting("fleet.plannerProvider")
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty());
    let stored_model = state
        .db
        .get_setting("fleet.plannerModel")
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty());
    let (provider, model) = match (&options.provider_id, &options.model) {
        (Some(provider), Some(model)) => (provider.clone(), model.clone()),
        (None, None) => (
            stored_provider.ok_or_else(|| {
                "Spécifie --provider et --model (ou configure le planner de la Flotte).".to_string()
            })?,
            stored_model.ok_or_else(|| {
                "Spécifie --model (ou configure le planner de la Flotte).".to_string()
            })?,
        ),
        _ => {
            return Err(
                "Fournis --provider et --model ensemble, ou aucun des deux pour utiliser le planner stocké."
                    .to_string(),
            )
        }
    };
    let _ = resolve_planner_target(state, Some(&provider), Some(&model))
        .await
        .ok_or_else(|| "Provider ou modèle introuvable.".to_string())?;
    Ok((provider, model))
}

fn protected_changes<S: AsRef<str>>(diff: &str, protected: &[S]) -> Vec<String> {
    let mut changed = Vec::new();
    for file in protected {
        let file = file.as_ref();
        let header = format!("diff --git a/{file} ");
        let old = format!("--- a/{file}");
        let new = format!("+++ b/{file}");
        if diff.contains(&header) || diff.contains(&old) || diff.contains(&new) {
            changed.push(file.to_string());
        }
    }
    changed
}

fn mission_summary(
    result: &mut BenchmarkTaskResult,
    mission: &MissionState,
    cost: &crate::mission_runtime::MissionCost,
    protected: &[String],
) {
    result.mission_id = Some(mission.id.clone());
    result.status = mission.status.clone();
    result.tasks = mission.tasks.len();
    result.tasks_done = mission
        .tasks
        .iter()
        .filter(|task| task.status == "done")
        .count();
    result.replans = mission.replans;
    result.verification_passed = mission
        .verification
        .as_ref()
        .map(|verification| verification.passed);
    result.verify_exit_code = mission
        .test_report
        .as_ref()
        .and_then(|report| report.exit_code);
    result.cost_usd = cost.total_usd;
    result.prompt_tokens = cost.prompt_tokens;
    result.eval_tokens = cost.eval_tokens;
    result.subagent_runs = cost.subagent_runs;
    result.orchestration_calls = cost.orchestration_calls;
    result.error = mission.error.clone();
    result.report = mission
        .report
        .as_ref()
        .map(|report| report.chars().take(6_000).collect());
    let changed = protected_changes(
        mission.integration_diff.as_deref().unwrap_or_default(),
        protected,
    );
    result.protected_files_changed = changed;
    result.integrity_ok = result.protected_files_changed.is_empty();
    if !result.integrity_ok && result.error.is_none() {
        result.error = Some(format!(
            "intégrité compromise : fichiers protégés modifiés ({})",
            result.protected_files_changed.join(", ")
        ));
    }
    result.success = mission.status == "done"
        && result.verification_passed != Some(false)
        && result.integrity_ok
        && mission
            .test_report
            .as_ref()
            .is_some_and(|report| report.success);
}

fn cleanup_worktrees(repo: &Path, mission: &MissionState) {
    for task in &mission.tasks {
        if let (Some(path), Some(branch)) = (&task.worktree, &task.branch) {
            glm_agents::remove_worktree(repo, Path::new(path), branch);
        }
    }
    if !mission.integration_worktree.is_empty() && !mission.integration_branch.is_empty() {
        glm_agents::remove_worktree(
            repo,
            Path::new(&mission.integration_worktree),
            &mission.integration_branch,
        );
    }
}

fn require_binary(program: &str) -> Result<(), String> {
    Command::new(program)
        .arg("--version")
        .output()
        .map_err(|_| format!("{program} introuvable dans le PATH."))?;
    Ok(())
}

fn selected_tasks(options: &BenchmarkOptions) -> Result<Vec<BenchmarkTask>, String> {
    let all = tasks();
    if options.task_ids.is_empty() {
        return Ok(all);
    }
    let selected: Vec<BenchmarkTask> = all
        .into_iter()
        .filter(|task| {
            options
                .task_ids
                .iter()
                .any(|requested| requested == task.id)
        })
        .collect();
    if selected.is_empty() {
        return Err("Aucune tâche sélectionnée (utilise --list).".to_string());
    }
    Ok(selected)
}

fn selected_specs(options: &BenchmarkOptions) -> Result<Vec<BenchmarkSpec>, String> {
    if let Some(repo) = &options.repo {
        if !repo.is_dir() {
            return Err(format!(
                "Dépôt introuvable pour --repo : {}",
                repo.display()
            ));
        }
        let name = repo
            .file_name()
            .and_then(|value| value.to_str())
            .filter(|value| !value.is_empty())
            .unwrap_or("dépôt");
        return Ok(vec![BenchmarkSpec {
            id: "real-repo".to_string(),
            title: format!("Dépôt réel : {name}"),
            goal: options.goal.clone().unwrap_or_default(),
            acceptance: options
                .acceptance
                .clone()
                .unwrap_or_else(|| "La commande de vérification réussit.".to_string()),
            verify_command: options.verify.clone().unwrap_or_default(),
            setup: None,
            protected_files: options.protected.clone(),
            source_repo: Some(repo.clone()),
        }]);
    }
    Ok(selected_tasks(options)?
        .into_iter()
        .map(|task| task.spec())
        .collect())
}

fn finish_report(
    mut report: BenchmarkReport,
    temp: Option<tempfile::TempDir>,
    keep: bool,
) -> BenchmarkReport {
    report.generated_at = glm_memory::now_ms();
    report.tasks_total = report.tasks.len();
    report.tasks_success = report.tasks.iter().filter(|task| task.success).count();
    report.success_rate = if report.tasks_total == 0 {
        0.0
    } else {
        report.tasks_success as f64 / report.tasks_total as f64
    };
    report.total_duration_ms = report.tasks.iter().map(|task| task.duration_ms).sum();
    report.total_cost_usd = report.tasks.iter().map(|task| task.cost_usd).sum();
    report.total_approvals = report.tasks.iter().map(|task| task.approvals).sum();
    if keep {
        if let Some(temp) = temp {
            report.workspace = Some(temp.keep().display().to_string());
        }
    }
    report
}

fn dry_run_report(
    options: &BenchmarkOptions,
    selected: &[BenchmarkSpec],
    root: &Path,
) -> Result<BenchmarkReport, String> {
    let mut results = Vec::new();
    for task in selected {
        let started = Instant::now();
        let repo = root.join("repos").join(&task.id);
        prepare_repository(&repo, task)?;
        validate_initial_failure(&repo, task)?;
        results.push(BenchmarkTaskResult {
            id: task.id.to_string(),
            title: task.title.to_string(),
            goal: task.goal.to_string(),
            verify_command: task.verify_command.to_string(),
            success: true,
            status: "fixture-ok".to_string(),
            timed_out: false,
            integrity_ok: true,
            protected_files_changed: Vec::new(),
            duration_ms: started.elapsed().as_millis() as u64,
            cost_usd: 0.0,
            prompt_tokens: 0,
            eval_tokens: 0,
            subagent_runs: 0,
            orchestration_calls: 0,
            approvals: 0,
            replans: 0,
            tasks: 0,
            tasks_done: 0,
            mission_id: None,
            verification_passed: None,
            verify_exit_code: None,
            error: None,
            report: None,
        });
    }
    Ok(BenchmarkReport {
        suite: if options.repo.is_some() {
            "real-repo".to_string()
        } else {
            "agentic".to_string()
        },
        generated_at: 0,
        provider_id: options.provider_id.clone().unwrap_or_default(),
        model: options.model.clone().unwrap_or_default(),
        dry_run: true,
        tasks_total: 0,
        tasks_success: 0,
        success_rate: 0.0,
        total_duration_ms: 0,
        total_cost_usd: 0.0,
        total_approvals: 0,
        source_db: None,
        workspace: None,
        tasks: results,
    })
}

pub async fn run(options: BenchmarkOptions) -> Result<BenchmarkReport, String> {
    require_binary("git")?;
    require_binary("python3")?;
    require_binary("sh")?;
    let selected = selected_specs(&options)?;
    if options.dry_run {
        let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
        let report = dry_run_report(&options, &selected, temp.path())?;
        return Ok(finish_report(report, Some(temp), options.keep));
    }

    let source_db = options
        .source_db
        .clone()
        .unwrap_or_else(|| glm_core::data_dir().join(glm_memory::DATABASE_FILE));
    if !source_db.is_file() {
        return Err(format!(
            "Base source introuvable : {}. Lance l'application et configure un provider, ou passe --db.",
            source_db.display()
        ));
    }
    let temp = tempfile::tempdir().map_err(|error| error.to_string())?;
    let data_root = temp.path().join("data");
    std::fs::create_dir_all(&data_root).map_err(|error| error.to_string())?;
    std::env::set_var("XDG_DATA_HOME", &data_root);
    std::env::set_var("GLM_BENCHMARK", "1");
    let db_path = data_root
        .join("glm-desktop")
        .join(glm_memory::DATABASE_FILE);
    glm_memory::backup::snapshot_database_file(&source_db, &db_path)
        .map_err(|error| format!("copie de la base : {error}"))?;
    let db = Db::open(&db_path).map_err(|error| format!("ouverture de la copie : {error}"))?;
    finalize_database(&db)?;
    let state = AppState::new(db);
    let (provider_id, model) = resolve_target(&state, &options).await?;
    let (planner_provider_id, planner_model) =
        match (&options.planner_provider_id, &options.planner_model) {
            (Some(provider), Some(model)) => (provider.clone(), model.clone()),
            (None, None) => (provider_id.clone(), model.clone()),
            _ => {
                return Err(
                    "--planner-provider et --planner-model doivent être fournis ensemble."
                        .to_string(),
                )
            }
        };
    let _ = resolve_planner_target(&state, Some(&planner_provider_id), Some(&planner_model))
        .await
        .ok_or_else(|| "Provider ou modèle de planificateur introuvable.".to_string())?;
    state
        .db
        .set_setting("fleet.plannerProvider", &planner_provider_id)
        .map_err(|error| error.to_string())?;
    state
        .db
        .set_setting("fleet.plannerModel", &planner_model)
        .map_err(|error| error.to_string())?;
    if let Ok(mut active) = state.active_model.lock() {
        *active = Some((provider_id.clone(), model.clone()));
    }
    if let Ok(mut session) = state.active_session.lock() {
        *session = Some(BENCHMARK_SESSION.to_string());
    }
    let app = tauri::test::mock_app();
    let handle = app.handle().clone();
    let mut results = Vec::new();
    for task in &selected {
        let repo = temp.path().join("repos").join(&task.id);
        prepare_repository(&repo, task)?;
        validate_initial_failure(&repo, task)?;
        let started = Instant::now();
        let task_started_ms = glm_memory::now_ms();
        benchmark_support::reset_approvals();
        let mut result = BenchmarkTaskResult {
            id: task.id.to_string(),
            title: task.title.to_string(),
            goal: task.goal.to_string(),
            verify_command: task.verify_command.to_string(),
            success: false,
            status: "error".to_string(),
            timed_out: false,
            integrity_ok: false,
            protected_files_changed: Vec::new(),
            duration_ms: 0,
            cost_usd: 0.0,
            prompt_tokens: 0,
            eval_tokens: 0,
            subagent_runs: 0,
            orchestration_calls: 0,
            approvals: 0,
            replans: 0,
            tasks: 0,
            tasks_done: 0,
            mission_id: None,
            verification_passed: None,
            verify_exit_code: None,
            error: None,
            report: None,
        };
        let start = state
            .missions
            .start(
                handle.clone(),
                state.clone(),
                task.goal.to_string(),
                task.acceptance.to_string(),
                Some(task.verify_command.to_string()),
                repo.to_string_lossy().into_owned(),
                None,
            )
            .await;
        match start {
            Err(error) => {
                result.error = Some(error);
                result.cost_usd = state.db.cost_since_all(task_started_ms).unwrap_or(0.0);
                result.approvals = benchmark_support::approvals();
                result.duration_ms = started.elapsed().as_millis() as u64;
            }
            Ok(mut mission) => {
                let mission_id = mission.id.clone();
                let deadline = Instant::now() + Duration::from_secs(options.timeout_secs.max(1));
                loop {
                    if let Some(current) = state.missions.get(&mission_id) {
                        mission = current;
                    }
                    if matches!(mission.status.as_str(), "done" | "failed" | "canceled") {
                        break;
                    }
                    if Instant::now() >= deadline {
                        result.timed_out = true;
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
                let cost = mission_cost(&state.db, &mission).unwrap_or_default();
                mission_summary(&mut result, &mission, &cost, &task.protected_files);
                result.approvals = benchmark_support::approvals();
                result.duration_ms = started.elapsed().as_millis() as u64;
                if result.timed_out {
                    result.success = false;
                    result.error = Some(format!("délai dépassé après {} s", options.timeout_secs));
                } else {
                    cleanup_worktrees(&repo, &mission);
                }
            }
        }
        eprintln!(
            "[benchmark] {} : {} ({:.1} s, {:.4} $, {} approbation(s))",
            result.id,
            if result.success { "OK" } else { "ÉCHEC" },
            result.duration_ms as f64 / 1000.0,
            result.cost_usd,
            result.approvals
        );
        results.push(result);
    }
    let report = BenchmarkReport {
        suite: if options.repo.is_some() {
            "real-repo".to_string()
        } else {
            "agentic".to_string()
        },
        generated_at: 0,
        provider_id,
        model,
        dry_run: false,
        tasks_total: 0,
        tasks_success: 0,
        success_rate: 0.0,
        total_duration_ms: 0,
        total_cost_usd: 0.0,
        total_approvals: 0,
        source_db: Some(source_db.display().to_string()),
        workspace: None,
        tasks: results,
    };
    Ok(finish_report(report, Some(temp), options.keep))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixtures_fail_initially_and_bug_fix_passes_after_correction() {
        let temp = tempfile::tempdir().expect("tempdir");
        for task in tasks() {
            let repo = temp.path().join(task.id);
            let spec = task.spec();
            prepare_repository(&repo, &spec).expect("fixture");
            validate_initial_failure(&repo, &spec).expect("échec initial");
        }
        let repo = temp.path().join("bug-fix");
        write_fixture(
            &repo.join("calculator.py"),
            "def add(a, b):\n    return a + b\n",
        )
        .expect("correction");
        let output = run_verification(&repo, "python3 -m unittest -q").expect("tests");
        assert!(output.status.success(), "{output:?}");
    }

    #[test]
    fn protected_files_are_detected_in_a_diff() {
        let diff = "diff --git a/calculator.py b/calculator.py\n\
                    --- a/calculator.py\n\
                    +++ b/calculator.py\n\
                    diff --git a/test_calculator.py b/test_calculator.py\n\
                    --- a/test_calculator.py\n\
                    +++ b/test_calculator.py\n";
        assert_eq!(
            protected_changes(diff, &["test_calculator.py"]),
            vec!["test_calculator.py".to_string()]
        );
        assert!(protected_changes(diff, &["auth.py"]).is_empty());
    }

    #[test]
    fn cli_parses_provider_model_and_task() {
        let options = parse_args(vec![
            "--provider".into(),
            "deepseek".into(),
            "--model".into(),
            "deepseek-chat".into(),
            "--task".into(),
            "bug-fix".into(),
        ])
        .expect("arguments");
        assert_eq!(options.provider_id.as_deref(), Some("deepseek"));
        assert_eq!(options.model.as_deref(), Some("deepseek-chat"));
        assert_eq!(options.task_ids, vec!["bug-fix".to_string()]);
    }

    #[test]
    fn cli_parses_multiple_targets_and_rejects_mixed_single_target_options() {
        let options = parse_args(vec![
            "--target".into(),
            "deepseek".into(),
            "deepseek-chat".into(),
            "--target".into(),
            "ollama-local".into(),
            "gemma4:e2b".into(),
            "--target".into(),
            "deepseek".into(),
            "deepseek-chat".into(),
        ])
        .expect("targets");
        assert_eq!(options.targets.len(), 2);
        assert_eq!(options.targets[1].provider_id, "ollama-local");
        assert_eq!(options.targets[1].model, "gemma4:e2b");
        assert!(parse_args(vec![
            "--provider".into(),
            "deepseek".into(),
            "--target".into(),
            "ollama-local".into(),
            "gemma4:e2b".into(),
        ])
        .is_err());
    }

    #[test]
    fn matrix_summarizes_success_rate_per_target() {
        let report = |provider: &str, model: &str, success: usize| BenchmarkReport {
            suite: "agentic".into(),
            generated_at: 0,
            provider_id: provider.into(),
            model: model.into(),
            dry_run: false,
            tasks_total: 5,
            tasks_success: success,
            success_rate: success as f64 / 5.0,
            total_duration_ms: 10_000,
            total_cost_usd: 0.1,
            total_approvals: 3,
            source_db: None,
            workspace: None,
            tasks: Vec::new(),
        };
        let matrix = matrix_from_reports(
            vec![
                report("deepseek", "deepseek-chat", 4),
                report("ollama-local", "gemma4:e2b", 5),
            ],
            false,
            1,
        );
        assert_eq!(matrix.tasks_total, 5);
        assert_eq!(matrix.comparison.len(), 2);
        assert_eq!(matrix.comparison[0].success_rate, 0.8);
        assert_eq!(matrix.reports.len(), 2);
        assert_eq!(matrix_exit_code(&matrix), 1);
        let complete = matrix_from_reports(vec![report("ollama-local", "gemma4:e2b", 5)], false, 1);
        assert_eq!(matrix_exit_code(&complete), 0);
    }

    #[test]
    fn matrix_aggregates_repeated_runs_per_target() {
        let report = |provider: &str, model: &str, success: usize| BenchmarkReport {
            suite: "agentic".into(),
            generated_at: 0,
            provider_id: provider.into(),
            model: model.into(),
            dry_run: false,
            tasks_total: 5,
            tasks_success: success,
            success_rate: success as f64 / 5.0,
            total_duration_ms: 10_000,
            total_cost_usd: 0.1,
            total_approvals: 3,
            source_db: None,
            workspace: None,
            tasks: Vec::new(),
        };
        let matrix = matrix_from_reports(
            vec![
                report("ollama-local", "lfm3:1.7b", 4),
                report("ollama-local", "lfm3:1.7b", 5),
            ],
            false,
            2,
        );
        assert_eq!(matrix.repeats, 2);
        assert_eq!(matrix.reports.len(), 2);
        assert_eq!(matrix.comparison.len(), 1);
        let comparison = &matrix.comparison[0];
        assert_eq!(comparison.runs, 2);
        assert_eq!(comparison.tasks_total, 10);
        assert_eq!(comparison.tasks_success, 9);
        assert_eq!(comparison.per_run_success, vec![0.8, 1.0]);
        assert_eq!(comparison.mean_duration_ms, 10_000);
        assert_eq!(comparison.total_cost_usd, 0.2);
        assert_eq!(matrix_exit_code(&matrix), 1);
    }

    #[test]
    fn cli_parses_real_repo_and_repeat_options() {
        let options = parse_args(vec![
            "--repo".into(),
            "/tmp/repo".into(),
            "--goal".into(),
            "Corrige le bug".into(),
            "--verify".into(),
            "python3 -m unittest -q".into(),
            "--protect".into(),
            "tests/test_app.py".into(),
            "--repeat".into(),
            "3".into(),
        ])
        .expect("repo options");
        assert_eq!(options.repo.as_deref(), Some(Path::new("/tmp/repo")));
        assert_eq!(options.goal.as_deref(), Some("Corrige le bug"));
        assert_eq!(options.repeat, 3);
        assert_eq!(options.protected, vec!["tests/test_app.py".to_string()]);
        assert!(parse_args(vec![
            "--repo".into(),
            "/tmp/repo".into(),
            "--goal".into(),
            "Corrige le bug".into()
        ])
        .is_err());
        assert!(parse_args(vec!["--goal".into(), "Corrige le bug".into()]).is_err());
    }

    #[test]
    fn real_repo_is_cloned_and_initial_failure_checked() {
        let temp = tempfile::tempdir().expect("tempdir");
        let source = temp.path().join("source");
        std::fs::create_dir_all(&source).expect("source");
        write_fixture(&source.join("app.py"), "print('ok')\n").expect("app");
        write_fixture(&source.join("check.py"), "raise SystemExit(1)\n").expect("check");
        git(&source, &["init", "-q"]).expect("init");
        git(&source, &["config", "user.email", "test@example.invalid"]).expect("email");
        git(&source, &["config", "user.name", "Test"]).expect("name");
        git(&source, &["config", "commit.gpgsign", "false"]).expect("gpg");
        git(&source, &["add", "."]).expect("add");
        git(&source, &["commit", "-qm", "initial"]).expect("commit");
        let spec = BenchmarkSpec {
            id: "real-repo".into(),
            title: "Dépôt réel : source".into(),
            goal: "Corrige le comportement.".into(),
            acceptance: "check.py échoue d'abord.".into(),
            verify_command: "python3 check.py".into(),
            setup: None,
            protected_files: Vec::new(),
            source_repo: Some(source),
        };
        let target = temp.path().join("target");
        prepare_repository(&target, &spec).expect("clone");
        assert!(target.join("app.py").is_file());
        validate_initial_failure(&target, &spec).expect("échec initial");
    }

    #[test]
    fn planner_only_accepts_repeat_and_summarizes_runs() {
        let options = parse_args(vec![
            "--planner-only".into(),
            "--provider".into(),
            "ollama-local".into(),
            "--model".into(),
            "gemma4:e2b".into(),
            "--repeat".into(),
            "3".into(),
        ])
        .expect("options planificateur répétées");
        assert!(options.planner_only);
        assert_eq!(options.repeat, 3);
        assert!(parse_args(vec![
            "--planner-only".into(),
            "--target".into(),
            "ollama-local".into(),
            "gemma4:e2b".into(),
        ])
        .is_err());

        let run = |passed: usize, durations: [u64; 5]| {
            crate::planner_capability::PlannerCapabilityReport {
                provider_id: "ollama-local".into(),
                model: "gemma4:e2b".into(),
                passed,
                total: 5,
                required: 3,
                checked_at: 0,
                cases: durations
                    .into_iter()
                    .enumerate()
                    .map(
                        |(index, duration_ms)| crate::planner_capability::PlannerCapabilityCase {
                            id: format!("case-{index}"),
                            passed: index < passed,
                            tasks: (index < passed).then_some(3),
                            error: None,
                            duration_ms,
                        },
                    )
                    .collect(),
            }
        };
        let summary =
            summarize_planner_runs(vec![run(5, [10, 10, 10, 10, 10]), run(3, [5, 5, 5, 5, 5])]);
        assert_eq!(summary.repeats, 2);
        assert_eq!(summary.required, 3);
        assert_eq!(summary.passed_runs, 2);
        assert_eq!(summary.per_run_passed, vec![5, 3]);
        assert_eq!(summary.total_duration_ms, 75);
        assert_eq!(summary.mean_duration_ms, 37);
    }
}
