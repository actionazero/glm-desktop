//! Détection de commande de test et analyse structurée des sorties
//! (`cargo test`, `pytest`, Vitest/Jest, `go test`).

use std::path::Path;

use serde::Serialize;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestCounts {
    pub passed: u64,
    pub failed: u64,
    pub skipped: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestRunSummary {
    pub command: String,
    pub success: bool,
    pub exit_code: i32,
    pub counts: TestCounts,
    pub framework: String,
}

/// Détecte la commande de test la plus probable à la racine du projet.
pub fn detect_test_command(root: &Path) -> Option<String> {
    if root.join("Cargo.toml").is_file() {
        return Some("cargo test --quiet".to_string());
    }
    if root.join("go.mod").is_file() {
        return Some("go test ./...".to_string());
    }
    if root.join("package.json").is_file() {
        let manifest = std::fs::read_to_string(root.join("package.json")).ok()?;
        let value: serde_json::Value = serde_json::from_str(&manifest).ok()?;
        let test_script = value
            .get("scripts")
            .and_then(|scripts| scripts.get("test"))
            .and_then(|script| script.as_str())
            .map(str::trim)
            .filter(|script| !script.is_empty());
        if test_script.is_some() {
            if root.join("pnpm-lock.yaml").is_file() {
                return Some("pnpm test".to_string());
            }
            if root.join("yarn.lock").is_file() {
                return Some("yarn test".to_string());
            }
            if root.join("package-lock.json").is_file() {
                return Some("npm test".to_string());
            }
            return Some("npm test".to_string());
        }
    }
    let python_markers = [
        "pyproject.toml",
        "pytest.ini",
        "setup.cfg",
        "tox.ini",
        "requirements.txt",
    ];
    if python_markers
        .iter()
        .any(|marker| root.join(marker).is_file())
        || root.join("tests").is_dir()
    {
        return Some("python3 -m pytest -q".to_string());
    }
    None
}

fn add_count(text: &str, counts: &mut TestCounts) {
    // Analyse simple : "<nombre> passed|failed|skipped|ignored|pending".
    let words: Vec<&str> = text.split_whitespace().collect();
    for pair in words.windows(2) {
        let Ok(number) = pair[0]
            .trim_matches(|character: char| !character.is_ascii_digit())
            .parse::<u64>()
        else {
            continue;
        };
        let label = pair[1].trim_matches(|character: char| !character.is_ascii_alphabetic());
        match label {
            "passed" | "passing" => counts.passed += number,
            "failed" | "failing" | "error" | "errors" => counts.failed += number,
            "skipped" | "ignored" | "pending" | "todo" => counts.skipped += number,
            _ => {}
        }
    }
}

/// Analyse la sortie d'une commande de test pour en extraire les compteurs.
pub fn parse_test_output(
    command: &str,
    success: bool,
    exit_code: i32,
    stdout: &str,
    stderr: &str,
) -> TestRunSummary {
    let combined = format!("{stdout}\n{stderr}");
    let framework = if command.contains("cargo") {
        "cargo"
    } else if command.contains("pytest") {
        "pytest"
    } else if command.contains("go test") {
        "go"
    } else if command.contains("vitest")
        || command.contains("jest")
        || command.contains("pnpm test")
        || command.contains("npm test")
        || command.contains("yarn test")
    {
        "node"
    } else {
        "generic"
    };
    let mut counts = TestCounts::default();
    match framework {
        "cargo" => {
            for line in combined.lines() {
                let line = line.trim();
                if let Some(rest) = line.strip_prefix("test result:") {
                    add_count(rest, &mut counts);
                }
            }
        }
        "go" => {
            for line in combined.lines() {
                let line = line.trim();
                if line.starts_with("--- PASS:") || line.starts_with("ok ") {
                    counts.passed += 1;
                } else if line.starts_with("--- FAIL:") || line.starts_with("FAIL\t") {
                    counts.failed += 1;
                } else if line.contains("[no test files]") {
                    counts.skipped += 1;
                }
            }
        }
        _ => {
            for line in combined.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("Tests")
                    || trimmed.starts_with("Test Files")
                    || trimmed.starts_with("test result:")
                    || (trimmed.contains(" passed") && trimmed.contains("failed"))
                {
                    add_count(trimmed, &mut counts);
                }
            }
        }
    }
    let success = success && counts.failed == 0;
    TestRunSummary {
        command: command.to_string(),
        success,
        exit_code,
        counts,
        framework: framework.to_string(),
    }
}

/// Formate un résumé lisible pour l'agent.
pub fn format_summary(summary: &TestRunSummary, output: &str) -> String {
    format!(
        "Résultat des tests : {}\nCommande : `{}`\nFramework : {}\nCode de sortie : {}\nCompteurs : {} réussi(s), {} échec(s), {} ignoré(s)\nExtrait :\n{}",
        if summary.success { "OK" } else { "ÉCHEC" },
        summary.command,
        summary.framework,
        summary.exit_code,
        summary.counts.passed,
        summary.counts.failed,
        summary.counts.skipped,
        output.chars().take(6_000).collect::<String>()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_project_test_commands() {
        let dir = tempfile::tempdir().expect("dir");
        assert_eq!(detect_test_command(dir.path()), None);
        std::fs::write(dir.path().join("Cargo.toml"), "[package]\nname = \"x\"\n").expect("write");
        assert_eq!(
            detect_test_command(dir.path()).as_deref(),
            Some("cargo test --quiet")
        );
        let node = tempfile::tempdir().expect("dir");
        std::fs::write(
            node.path().join("package.json"),
            r#"{"scripts":{"test":"vitest run"}}"#,
        )
        .expect("write");
        std::fs::write(node.path().join("pnpm-lock.yaml"), "lockfileVersion: 1\n").expect("write");
        assert_eq!(
            detect_test_command(node.path()).as_deref(),
            Some("pnpm test")
        );
        let python = tempfile::tempdir().expect("dir");
        std::fs::create_dir_all(python.path().join("tests")).expect("tests");
        assert_eq!(
            detect_test_command(python.path()).as_deref(),
            Some("python3 -m pytest -q")
        );
    }

    #[test]
    fn parses_cargo_vitest_and_go_outputs() {
        let cargo = parse_test_output(
            "cargo test --quiet",
            true,
            0,
            "test result: ok. 12 passed; 0 failed; 1 ignored; 0 measured\n",
            "",
        );
        assert_eq!(cargo.framework, "cargo");
        assert!(cargo.success);
        assert_eq!(cargo.counts.passed, 12);
        assert_eq!(cargo.counts.failed, 0);
        assert_eq!(cargo.counts.skipped, 1);

        let failed = parse_test_output(
            "cargo test",
            true,
            101,
            "test result: FAILED. 3 passed; 2 failed; 0 ignored\n",
            "",
        );
        assert!(!failed.success);
        assert_eq!(failed.counts.failed, 2);

        let node = parse_test_output(
            "pnpm test",
            false,
            1,
            " Tests  4 passed | 2 failed | 1 skipped\n",
            "",
        );
        assert_eq!(node.framework, "node");
        assert!(!node.success);
        assert_eq!(node.counts.passed, 4);
        assert_eq!(node.counts.failed, 2);
        assert_eq!(node.counts.skipped, 1);

        let go = parse_test_output(
            "go test ./...",
            true,
            0,
            "ok  \tpkg/a\t0.1s\n--- PASS: TestX (0.00s)\nFAIL\tpkg/b\t0.2s\n",
            "",
        );
        assert_eq!(go.framework, "go");
        assert!(!go.success);
        assert!(go.counts.passed >= 1);
        assert!(go.counts.failed >= 1);
    }
}
