//! Requêtes et formatage de l'index de code (partagés entre l'application
//! desktop et le serveur headless `glm serve`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::{CodeCallRecord, CodeImportRecord, CodeSymbolRecord, Db};

const MAX_SOURCE_BYTES: usize = 512 * 1024;

pub fn format_impact(
    db: &Db,
    root: Option<&str>,
    symbol: &str,
    max_depth: u32,
) -> Result<String, String> {
    let symbol = symbol.trim();
    if symbol.is_empty() {
        return Err("Nom du symbole requis pour l'analyse d'impact.".into());
    }
    let max_depth = max_depth.clamp(1, 5);
    let mut seen: HashSet<String> = HashSet::from([symbol.to_lowercase()]);
    let mut frontier: Vec<String> = vec![symbol.to_string()];
    let mut impacted: HashSet<String> = HashSet::new();
    let mut out = String::new();
    let mut total_calls = 0usize;
    for depth in 1..=max_depth {
        let mut next: Vec<String> = Vec::new();
        for target in &frontier {
            let callers = db
                .code_callers_exact(root, target, 100)
                .map_err(|error| error.to_string())?;
            for call in callers {
                total_calls += 1;
                impacted.insert(call.caller.to_lowercase());
                out.push_str(&format!(
                    "- [profondeur {depth}] {}:{} [{}] {} → {}\n",
                    call.file_path, call.line, call.language, call.caller, call.callee
                ));
                if seen.insert(call.caller.to_lowercase()) {
                    next.push(call.caller);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        frontier = next;
    }
    if total_calls == 0 {
        return Ok(format!("Aucun appelant trouvé pour `{symbol}`."));
    }
    Ok(format!(
        "Impact — appelants transitifs de `{symbol}` (profondeur max {max_depth}) : {total_calls} appel(s), {} symbole(s) impliqué(s) :\n{out}",
        impacted.len()
    ))
}

pub fn is_test_path(path: &str) -> bool {
    let lower = path.to_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    lower.contains("/tests/")
        || lower.starts_with("tests/")
        || lower.contains("/test/")
        || lower.starts_with("test/")
        || lower.contains("/__tests__/")
        || name.contains(".test.")
        || name.contains(".spec.")
        || name.contains("_test.")
        || name.contains("_spec.")
        || name.starts_with("test_")
}

pub fn file_stem_for_match(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let stem = name.split_once('.').map(|(stem, _)| stem).unwrap_or(&name);
    let mut stem = stem
        .trim_start_matches("test_")
        .trim_start_matches("test-")
        .strip_suffix("_test")
        .or_else(|| stem.strip_suffix("-test"))
        .or_else(|| stem.strip_suffix("_spec"))
        .or_else(|| stem.strip_suffix("-spec"))
        .unwrap_or(stem)
        .to_string();
    if stem.is_empty() {
        stem = name;
    }
    stem
}

/// Heuristique déterministe de sélection des tests probablement impactés par
/// une liste de fichiers modifiés (conventions de nommage et proximité).
pub fn impacted_test_candidates(changed: &[String], all_files: &[String]) -> Vec<String> {
    let mut changed_set: std::collections::HashSet<String> = std::collections::HashSet::new();
    for path in changed {
        changed_set.insert(path.trim().trim_start_matches("./").to_string());
    }
    let mut out: Vec<String> = Vec::new();
    for candidate in all_files {
        let candidate = candidate.trim().trim_start_matches("./");
        if !is_test_path(candidate) {
            continue;
        }
        let candidate_stem = file_stem_for_match(candidate);
        let candidate_dir = candidate.rsplit_once('/').map(|(dir, _)| dir).unwrap_or("");
        let related = changed_set.iter().any(|changed| {
            if changed == candidate {
                return true;
            }
            let changed_stem = file_stem_for_match(changed);
            let stem_match = changed_stem.len() >= 3
                && (candidate_stem == changed_stem
                    || candidate_stem.contains(&changed_stem)
                    || changed_stem.contains(&candidate_stem));
            if stem_match {
                return true;
            }
            if let Some((module, _)) = candidate.split_once("/tests/") {
                if !module.is_empty() && changed.starts_with(&format!("{module}/")) {
                    return true;
                }
            }
            !candidate_dir.is_empty()
                && changed.rsplit_once('/').map(|(dir, _)| dir) == Some(candidate_dir)
        });
        if related {
            out.push(candidate.to_string());
        }
    }
    out.sort();
    out.dedup();
    out.truncate(50);
    out
}

/// Recherche sémantique locale de symboles (embeddings lexicaux déterministes
/// sur nom qualifié, kind et signature).
pub fn format_semantic_symbols(
    db: &Db,
    root: Option<&str>,
    query: &str,
    limit: u32,
) -> Result<String, String> {
    let query = query.trim();
    if query.is_empty() {
        return Err("Requête requise pour la recherche sémantique.".into());
    }
    let limit = limit.clamp(1, 100);
    let scored = db
        .code_semantic_symbols(root, query, limit)
        .map_err(|error| error.to_string())?;
    if scored.is_empty() {
        return Ok("Aucun symbole sémantiquement proche.".to_string());
    }
    let mut out = format!("Symboles proches de « {query} » (embeddings locaux persistés) :\n");
    for (score, symbol) in scored {
        out.push_str(&format!(
            "- {}:{} [{}] {} ({}) — {} · score {:.3}\n",
            symbol.file_path,
            symbol.line,
            symbol.language,
            symbol.qualified_name,
            symbol.kind,
            symbol.signature,
            score
        ));
    }
    Ok(out)
}

/// Synthèse « Ask the repo » : meilleurs symboles sémantiques, contexte
/// appelants/appelés des trois premiers et tests probablement impactés.
pub fn format_repo_ask(
    db: &Db,
    root: Option<&str>,
    question: &str,
    limit: u32,
) -> Result<String, String> {
    let question = question.trim();
    if question.is_empty() {
        return Err("Question requise pour relation=ask.".into());
    }
    let top = db
        .code_semantic_symbols(root, question, limit.clamp(1, 8))
        .map_err(|error| error.to_string())?;
    if top.is_empty() {
        return Ok(format!(
            "Aucun symbole pertinent pour « {question} » (indexez le dépôt avec code_index)."
        ));
    }
    let mut out = format!("Contexte « Ask the repo » pour « {question} » :\n");
    out.push_str("\n## Symboles pertinents\n");
    for (score, symbol) in &top {
        out.push_str(&format!(
            "- {}:{} [{}] {} ({}) — {} · score {:.3}\n",
            symbol.file_path,
            symbol.line,
            symbol.language,
            symbol.qualified_name,
            symbol.kind,
            symbol.signature,
            score
        ));
    }
    out.push_str("\n## Contexte des meilleurs symboles\n");
    let mut seen_names: HashSet<String> = HashSet::new();
    let mut with_context = 0usize;
    for (_, symbol) in &top {
        if with_context >= 3 {
            break;
        }
        if !seen_names.insert(symbol.name.to_lowercase()) {
            continue;
        }
        with_context += 1;
        out.push_str(&format!(
            "\n### `{}` — {}:{}\n",
            symbol.qualified_name, symbol.file_path, symbol.line
        ));
        let callers = db
            .code_search_calls(root, &symbol.name, "callers", 5)
            .map_err(|error| error.to_string())?;
        let callees = db
            .code_search_calls(root, &symbol.name, "callees", 5)
            .map_err(|error| error.to_string())?;
        out.push_str("Appelants :\n");
        out.push_str(&format_calls_resolved(db, root, &callers, "callers"));
        out.push_str("Appelés :\n");
        out.push_str(&format_calls_resolved(db, root, &callees, "callees"));
    }
    out.push_str("\n## Tests probablement impactés\n");
    if let Some(root_key) = root {
        let files = db
            .code_files_for_root(root_key)
            .map_err(|error| error.to_string())?;
        let all: Vec<String> = files.into_iter().map(|file| file.path).collect();
        let changed: Vec<String> = top
            .iter()
            .map(|(_, symbol)| symbol.file_path.clone())
            .collect();
        let candidates = impacted_test_candidates(&changed, &all);
        if candidates.is_empty() {
            out.push_str("Aucun test candidat identifié.\n");
        } else {
            for path in candidates {
                out.push_str(&format!("- {path}\n"));
            }
        }
    } else {
        out.push_str("Racine inconnue : tests impactés non calculés.\n");
    }
    Ok(out)
}

/// Contexte complet d'un symbole : définitions, appelants, appelés et imports
/// correspondants (briques « Ask the repo » sans lecture de fichiers entiers).
pub fn format_symbol_context(
    db: &Db,
    root: Option<&str>,
    symbol: &str,
    limit: u32,
) -> Result<String, String> {
    let symbol = symbol.trim();
    if symbol.is_empty() {
        return Err("Nom du symbole requis pour relation=context.".into());
    }
    let limit = limit.clamp(1, 100);
    let symbols = db
        .code_search_symbols(root, symbol, None, limit)
        .map_err(|error| error.to_string())?;
    let callers = db
        .code_search_calls(root, symbol, "callers", limit)
        .map_err(|error| error.to_string())?;
    let callees = db
        .code_search_calls(root, symbol, "callees", limit)
        .map_err(|error| error.to_string())?;
    let imports = db
        .code_search_imports(root, symbol, limit)
        .map_err(|error| error.to_string())?;
    let mut out = format!("Contexte du symbole `{symbol}` :\n");
    out.push_str("\n## Définitions\n");
    out.push_str(&format_symbols(&symbols));
    out.push_str("\n## Appelants\n");
    out.push_str(&format_calls_resolved(db, root, &callers, "callers"));
    out.push_str("\n## Appelés\n");
    out.push_str(&format_calls_resolved(db, root, &callees, "callees"));
    out.push_str("\n## Imports\n");
    out.push_str(&format_imports(&imports));
    Ok(out)
}

fn safe_source_path(root: &Path, relative: &str) -> Option<PathBuf> {
    let candidate = Path::new(relative);
    if candidate.is_absolute() || relative.contains('\\') {
        return None;
    }
    let mut path = root.to_path_buf();
    for component in candidate.components() {
        match component {
            std::path::Component::Normal(part) => path.push(part),
            std::path::Component::CurDir => {}
            _ => return None,
        }
    }
    path.is_file().then_some(path)
}

/// Extrait le code source borné des meilleurs symboles correspondant à la
/// requête (fichier:ligne + lignes numérotées), sans relire tout le fichier.
pub fn format_symbol_snippet(
    db: &Db,
    root: Option<&str>,
    symbol: &str,
    limit: u32,
    max_lines: u32,
) -> Result<String, String> {
    let symbol = symbol.trim();
    if symbol.is_empty() {
        return Err("Nom du symbole requis pour relation=snippet.".into());
    }
    let resolved_root;
    let root_key = match root {
        Some(root) => root.to_string(),
        None => {
            resolved_root = db
                .code_root_for_symbol(symbol)
                .map_err(|error| error.to_string())?;
            match resolved_root {
                Some(root) => root,
                None => return Ok(format!("Aucun symbole trouvé pour « {symbol} ».")),
            }
        }
    };
    let mut symbols = db
        .code_search_symbols(Some(&root_key), symbol, None, limit.clamp(1, 10))
        .map_err(|error| error.to_string())?;
    if symbols.is_empty() {
        return Ok(format!("Aucun symbole trouvé pour « {symbol} »."));
    }
    symbols.sort_by_key(|candidate| {
        if candidate.name.eq_ignore_ascii_case(symbol)
            || candidate.qualified_name.eq_ignore_ascii_case(symbol)
        {
            0
        } else {
            1
        }
    });
    let max_lines = max_lines.clamp(5, 120) as usize;
    let root_path = Path::new(&root_key);
    let mut out = String::new();
    let mut shown = 0usize;
    for candidate in symbols {
        if shown >= 3 {
            break;
        }
        let Some(path) = safe_source_path(root_path, &candidate.file_path) else {
            continue;
        };
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        if source.len() > MAX_SOURCE_BYTES {
            continue;
        }
        let lines: Vec<&str> = source.lines().collect();
        if lines.is_empty() {
            continue;
        }
        let start = candidate.line.saturating_sub(1) as usize;
        if start >= lines.len() {
            continue;
        }
        let declared_end = if candidate.end_line >= candidate.line {
            candidate.end_line as usize
        } else {
            candidate.line as usize
        };
        let end = declared_end.min(lines.len()).min(start + max_lines);
        out.push_str(&format!(
            "## `{}` — {}:{} [{}] ({})\n",
            candidate.qualified_name,
            candidate.file_path,
            candidate.line,
            candidate.language,
            candidate.kind
        ));
        if !candidate.doc.trim().is_empty() {
            let doc = candidate
                .doc
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            out.push_str(&format!(
                "// {}\n",
                doc.chars().take(160).collect::<String>()
            ));
        }
        out.push_str(&format!("~~~{}\n", candidate.language));
        for (offset, line) in lines[start..end].iter().enumerate() {
            out.push_str(&format!("{}: {}\n", start + offset + 1, line));
        }
        out.push_str("~~~\n");
        let remaining = declared_end.min(lines.len()).saturating_sub(end);
        if remaining > 0 {
            out.push_str(&format!(
                "… {remaining} ligne(s) omise(s) — augmentez max_lines pour en voir davantage.\n"
            ));
        }
        out.push('\n');
        shown += 1;
    }
    if shown == 0 {
        return Ok(format!(
            "Source indisponible pour les symboles de « {symbol} » (fichier absent ou déplacé ; relancez code_index)."
        ));
    }
    Ok(out.trim_end().to_string())
}

/// Plan compact d'un fichier indexé (symboles, imports et appels).
pub fn format_file_outline(
    db: &Db,
    root: Option<&str>,
    file_query: &str,
    limit: u32,
) -> Result<String, String> {
    let query = file_query.trim();
    if query.is_empty() {
        return Err("Chemin ou nom de fichier requis pour relation=file.".into());
    }
    let matches = db
        .code_files_matching(root, query, 3)
        .map_err(|error| error.to_string())?;
    if matches.is_empty() {
        return Ok(format!(
            "Aucun fichier indexé ne correspond à « {query} » (relancez code_index ou vérifiez le chemin)."
        ));
    }
    let limit = limit.clamp(1, 200);
    let mut out = String::new();
    for (file_root, file_path, language) in matches {
        let symbols = db
            .code_file_symbols(Some(&file_root), &file_path, limit)
            .map_err(|error| error.to_string())?;
        let imports = db
            .code_file_imports(Some(&file_root), &file_path, limit.min(80))
            .map_err(|error| error.to_string())?;
        let calls = db
            .code_file_calls(Some(&file_root), &file_path, limit.min(120))
            .map_err(|error| error.to_string())?;
        out.push_str(&format!(
            "## `{file_path}` [{language}] — {} symbole(s), {} import(s), {} appel(s)\n",
            symbols.len(),
            imports.len(),
            calls.len()
        ));
        out.push_str("### Symboles\n");
        if symbols.is_empty() {
            out.push_str("Aucun symbole indexé pour ce fichier.\n");
        } else {
            for symbol in &symbols {
                out.push_str(&format!(
                    "- L{}-{} `[{}]` {} — {}\n",
                    symbol.line,
                    symbol.end_line,
                    symbol.kind,
                    symbol.qualified_name,
                    symbol.signature
                ));
                if !symbol.doc.trim().is_empty() {
                    let doc = symbol.doc.split_whitespace().collect::<Vec<_>>().join(" ");
                    out.push_str(&format!(
                        "  doc : {}\n",
                        doc.chars().take(140).collect::<String>()
                    ));
                }
            }
        }
        if !imports.is_empty() {
            out.push_str("### Imports\n");
            for import in &imports {
                let alias = if import.alias.is_empty() {
                    String::new()
                } else {
                    format!(" (alias {})", import.alias)
                };
                out.push_str(&format!("- L{} {}{alias}\n", import.line, import.module));
            }
        }
        if !calls.is_empty() {
            out.push_str("### Appels\n");
            for call in &calls {
                out.push_str(&format!(
                    "- L{} {} → {}\n",
                    call.line, call.caller, call.callee
                ));
            }
        }
        out.push('\n');
    }
    Ok(out.trim_end().to_string())
}

/// Liste les références (usages et définitions) d'un symbole extraites par
/// Tree-sitter, avec le symbole englobant.
pub fn format_symbol_references(
    db: &Db,
    root: Option<&str>,
    symbol: &str,
    limit: u32,
) -> Result<String, String> {
    let symbol = symbol.trim();
    if symbol.is_empty() {
        return Err("Nom du symbole requis pour relation=references.".into());
    }
    let limit = limit.clamp(1, 200);
    let references = db
        .code_references_for_symbol(root, symbol, limit)
        .map_err(|error| error.to_string())?;
    if references.is_empty() {
        return Ok(format!(
            "Aucune référence trouvée pour « {symbol} » (relancez code_index si le dépôt a changé)."
        ));
    }
    let symbols = db
        .code_search_symbols(root, symbol, None, 100)
        .map_err(|error| error.to_string())?;
    let definitions: HashSet<(String, u32)> = symbols
        .into_iter()
        .filter(|candidate| candidate.name.eq_ignore_ascii_case(symbol))
        .map(|candidate| (candidate.file_path, candidate.line))
        .collect();
    let mut out = format!("{} référence(s) pour « {symbol} » :\n", references.len());
    for reference in &references {
        let is_definition = definitions.contains(&(reference.file_path.clone(), reference.line));
        let role = if is_definition {
            "définition".to_string()
        } else if reference.container.is_empty() {
            "usage".to_string()
        } else {
            format!("dans {}", reference.container)
        };
        out.push_str(&format!(
            "- {}:{} [{}] {} — {}\n",
            reference.file_path, reference.line, reference.language, reference.name, role
        ));
    }
    Ok(out)
}

/// Formate un résultat de recherche de symboles pour l'agent.
pub fn format_symbols(symbols: &[CodeSymbolRecord]) -> String {
    if symbols.is_empty() {
        return "Aucun symbole trouvé.".to_string();
    }
    let mut out = format!("{} symbole(s) trouvé(s) :\n", symbols.len());
    for symbol in symbols {
        out.push_str(&format!(
            "- `{}` [{}] {}:{} — {}\n",
            symbol.qualified_name, symbol.kind, symbol.file_path, symbol.line, symbol.signature
        ));
        if !symbol.doc.trim().is_empty() {
            let doc = symbol.doc.split_whitespace().collect::<Vec<_>>().join(" ");
            out.push_str(&format!(
                "  doc : {}\n",
                doc.chars().take(160).collect::<String>()
            ));
        }
    }
    out
}

/// Formate des imports ou des appels.
pub fn format_imports(imports: &[CodeImportRecord]) -> String {
    if imports.is_empty() {
        return "Aucun import trouvé.".to_string();
    }
    let mut out = format!("{} import(s) trouvé(s) :\n", imports.len());
    for import in imports {
        out.push_str(&format!(
            "- {}:{} [{}] {}\n",
            import.file_path, import.line, import.language, import.module
        ));
    }
    out
}

/// Formate les appels et tente de résoudre le symbole appelé vers une
/// définition unique de l'index (fichier:ligne).
pub fn format_calls_resolved(
    db: &Db,
    root: Option<&str>,
    calls: &[CodeCallRecord],
    direction: &str,
) -> String {
    if calls.is_empty() {
        return "Aucun appel trouvé.".to_string();
    }
    let mut cache: HashMap<String, Option<String>> = HashMap::new();
    let mut out = format!("{} appel(s) ({direction}) :\n", calls.len());
    for call in calls {
        let resolution = if let Some(cached) = cache.get(&call.callee) {
            cached.clone()
        } else {
            let symbols = db
                .code_search_symbols(root, &call.callee, None, 12)
                .unwrap_or_default();
            let exact: Vec<_> = symbols
                .into_iter()
                .filter(|symbol| {
                    symbol.name.eq_ignore_ascii_case(&call.callee)
                        && matches!(symbol.kind.as_str(), "function" | "method")
                })
                .collect();
            let resolved =
                (exact.len() == 1).then(|| format!("{}:{}", exact[0].file_path, exact[0].line));
            cache.insert(call.callee.clone(), resolved.clone());
            resolved
        };
        let target = resolution
            .map(|location| format!(" (défini dans {location})"))
            .unwrap_or_default();
        out.push_str(&format!(
            "- {}:{} [{}] {} → {}{target}\n",
            call.file_path, call.line, call.language, call.caller, call.callee
        ));
    }
    out
}

/// Recherche de code structurée, partagée par `DesktopBackend` et `CliBackend`.
/// Retourne les mêmes relations que l'outil `code_search` de l'agent.
pub fn code_search_json(
    db: &Db,
    query: &str,
    relation: &str,
    limit: u32,
    max_lines: Option<u32>,
) -> Result<serde_json::Value, String> {
    let limit = limit.clamp(1, 100);
    let query = query.trim();
    if query.is_empty() {
        return Err("Paramètre `q` requis.".to_string());
    }
    match relation {
        "semantic" => {
            let scored = db
                .code_semantic_symbols(None, query, limit)
                .map_err(|error| error.to_string())?;
            Ok(serde_json::json!({
                "relation": "semantic",
                "results": scored.into_iter().map(|(score, symbol)| serde_json::json!({
                    "filePath": symbol.file_path,
                    "language": symbol.language,
                    "kind": symbol.kind,
                    "name": symbol.name,
                    "qualifiedName": symbol.qualified_name,
                    "line": symbol.line,
                    "endLine": symbol.end_line,
                    "signature": symbol.signature,
                    "doc": symbol.doc,
                    "score": score,
                })).collect::<Vec<_>>()
            }))
        }
        "file" => {
            let files = db
                .code_files_matching(None, query, limit)
                .map_err(|error| error.to_string())?;
            let outline = format_file_outline(db, None, query, limit).unwrap_or_default();
            Ok(serde_json::json!({
                "relation": "file",
                "results": files.into_iter().map(|(root, path, language)| serde_json::json!({
                    "root": root, "path": path, "language": language
                })).collect::<Vec<_>>(),
                "result": outline,
            }))
        }
        "references" => {
            let refs = db
                .code_references_for_symbol(None, query, limit)
                .map_err(|error| error.to_string())?;
            Ok(serde_json::json!({
                "relation": "references",
                "results": refs.into_iter().map(|reference| serde_json::json!({
                    "filePath": reference.file_path,
                    "language": reference.language,
                    "name": reference.name,
                    "container": reference.container,
                    "line": reference.line,
                })).collect::<Vec<_>>()
            }))
        }
        "snippet" => {
            let max_lines = max_lines.unwrap_or(60).clamp(5, 120);
            Ok(serde_json::json!({
                "relation": "snippet",
                "query": query,
                "maxLines": max_lines,
                "result": format_symbol_snippet(db, None, query, limit, max_lines)?,
            }))
        }
        "ask" => Ok(serde_json::json!({
            "relation": "ask",
            "query": query,
            "result": format_repo_ask(db, None, query, limit)?,
        })),
        "impact" => {
            let depth = limit.clamp(1, 5);
            Ok(serde_json::json!({
                "relation": "impact",
                "query": query,
                "depth": depth,
                "result": format_impact(db, None, query, depth)?,
            }))
        }
        "context" => Ok(serde_json::json!({
            "relation": "context",
            "query": query,
            "result": format_symbol_context(db, None, query, limit)?,
        })),
        _ => {
            let symbols = db
                .code_search_symbols(None, query, None, limit)
                .map_err(|error| error.to_string())?;
            Ok(serde_json::json!({
                "relation": "symbols",
                "results": symbols.into_iter().map(|symbol| serde_json::json!({
                    "filePath": symbol.file_path,
                    "language": symbol.language,
                    "kind": symbol.kind,
                    "name": symbol.name,
                    "qualifiedName": symbol.qualified_name,
                    "line": symbol.line,
                    "endLine": symbol.end_line,
                    "signature": symbol.signature,
                    "doc": symbol.doc,
                })).collect::<Vec<_>>()
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CodeCallRecord, CodeImportRecord, CodeReferenceRecord};

    fn fixture(db: &Db, root: &str) {
        std::fs::write(
            format!("{root}/lib.rs"),
            "/// Calcule alpha.\npub fn alpha() -> i32 { 1 }\n/// Utilise alpha.\npub fn beta() -> i32 { alpha() }\n",
        )
        .expect("source");
        let symbols = vec![
            CodeSymbolRecord {
                file_path: "lib.rs".into(),
                language: "rust".into(),
                kind: "function".into(),
                name: "alpha".into(),
                qualified_name: "alpha".into(),
                line: 2,
                end_line: 2,
                signature: "pub fn alpha() -> i32".into(),
                doc: "Calcule alpha.".into(),
            },
            CodeSymbolRecord {
                file_path: "lib.rs".into(),
                language: "rust".into(),
                kind: "function".into(),
                name: "beta".into(),
                qualified_name: "beta".into(),
                line: 4,
                end_line: 4,
                signature: "pub fn beta() -> i32".into(),
                doc: "Utilise alpha.".into(),
            },
        ];
        db.replace_code_file(
            root,
            "lib.rs",
            "rust",
            1,
            100,
            &symbols,
            &[CodeImportRecord {
                file_path: "lib.rs".into(),
                language: "rust".into(),
                module: "std::fmt".into(),
                alias: String::new(),
                line: 1,
            }],
            &[CodeCallRecord {
                file_path: "lib.rs".into(),
                language: "rust".into(),
                caller: "beta".into(),
                callee: "alpha".into(),
                line: 4,
            }],
            &[CodeReferenceRecord {
                file_path: "lib.rs".into(),
                language: "rust".into(),
                name: "alpha".into(),
                container: "beta".into(),
                line: 4,
            }],
        )
        .expect("index");
        db.mark_code_index_version(root, 2).expect("version");
    }

    #[test]
    fn code_search_relations_share_json_shapes_and_persist_docstrings() {
        let db = Db::open_in_memory().expect("db");
        let dir = tempfile::tempdir().expect("dir");
        let root = dir.path().to_string_lossy().into_owned();
        fixture(&db, &root);
        let symbols = code_search_json(&db, "alpha", "symbols", 10, None).expect("symbols");
        assert_eq!(symbols["results"][0]["doc"], "Calcule alpha.");
        let semantic = code_search_json(&db, "alpha", "semantic", 5, None).expect("semantic");
        assert!(semantic["results"][0]["doc"]
            .as_str()
            .unwrap_or("")
            .contains("alpha"));
        let snippet = code_search_json(&db, "alpha", "snippet", 5, Some(20)).expect("snippet");
        assert!(snippet["result"]
            .as_str()
            .unwrap_or("")
            .contains("2: pub fn alpha"));
        assert!(snippet["result"]
            .as_str()
            .unwrap_or("")
            .contains("// Calcule alpha."));
        let file = code_search_json(&db, "lib.rs", "file", 5, None).expect("file");
        assert!(file["result"]
            .as_str()
            .unwrap_or("")
            .contains("## `lib.rs`"));
        let outline = format_file_outline(&db, None, "lib.rs", 20).expect("outline");
        assert!(outline.contains("doc : Calcule alpha."), "{outline}");
        let context = code_search_json(&db, "alpha", "context", 10, None).expect("context");
        assert!(context["result"]
            .as_str()
            .unwrap_or("")
            .contains("beta → alpha"));
        let impact = code_search_json(&db, "alpha", "impact", 3, None).expect("impact");
        assert!(impact["result"]
            .as_str()
            .unwrap_or("")
            .contains("beta → alpha"));
        let ask = code_search_json(&db, "alpha", "ask", 5, None).expect("ask");
        assert!(ask["result"]
            .as_str()
            .unwrap_or("")
            .contains("Ask the repo"));
        let references =
            code_search_json(&db, "alpha", "references", 10, None).expect("references");
        assert_eq!(references["results"][0]["filePath"], "lib.rs");
        // La docstring est persistée en base et relue par les requêtes.
        let stored = db
            .code_search_symbols(Some(&root), "alpha", None, 5)
            .expect("stored");
        assert_eq!(stored[0].doc, "Calcule alpha.");
        let root_resolved = db.code_root_for_symbol("alpha").expect("root");
        assert_eq!(root_resolved.as_deref(), Some(root.as_str()));
    }
}
