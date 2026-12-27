//! Indexation syntaxique du code via Tree-sitter (Rust, Python, JS/TS/TSX, Go).
//!
//! Extrait les symboles (fonctions, méthodes, classes, structures, traits,
//! types, constantes), les imports et les appels dans SQLite pour permettre
//! aux agents de naviguer par symbole sans relire des fichiers entiers.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub use glm_memory::{
    format_calls_resolved, format_file_outline, format_impact, format_imports, format_repo_ask,
    format_semantic_symbols, format_symbol_context, format_symbol_references,
    format_symbol_snippet, format_symbols, impacted_test_candidates,
};
use glm_memory::{CodeCallRecord, CodeImportRecord, CodeReferenceRecord, CodeSymbolRecord, Db};
use tree_sitter::{Language, Node, Parser};

pub const MAX_INDEX_FILE_BYTES: u64 = 512 * 1024;
pub const MAX_INDEX_FILES: usize = 2_000;

const SKIP_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    "out",
    ".venv",
    "venv",
    "env",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    ".next",
    ".nuxt",
    ".cache",
    "coverage",
    ".idea",
    ".vscode",
    "vendor",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedFile {
    pub language: String,
    pub symbols: Vec<CodeSymbolRecord>,
    pub imports: Vec<CodeImportRecord>,
    pub calls: Vec<CodeCallRecord>,
    pub references: Vec<CodeReferenceRecord>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IndexOutcome {
    pub root: String,
    pub files_indexed: usize,
    pub files_unchanged: usize,
    pub files_removed: usize,
    pub symbols: usize,
    pub imports: usize,
    pub calls: usize,
}

/// Langage Tree-sitter correspondant au nom interne.
pub fn ts_language(language: &str) -> Option<Language> {
    match language {
        "rust" => Some(tree_sitter_rust::LANGUAGE.into()),
        "python" => Some(tree_sitter_python::LANGUAGE.into()),
        "javascript" => Some(tree_sitter_javascript::LANGUAGE.into()),
        "typescript" => Some(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
        "tsx" => Some(tree_sitter_typescript::LANGUAGE_TSX.into()),
        "go" => Some(tree_sitter_go::LANGUAGE.into()),
        "java" => Some(tree_sitter_java::LANGUAGE.into()),
        "ruby" => Some(tree_sitter_ruby::LANGUAGE.into()),
        "c" => Some(tree_sitter_c::LANGUAGE.into()),
        "cpp" => Some(tree_sitter_cpp::LANGUAGE.into()),
        "bash" => Some(tree_sitter_bash::LANGUAGE.into()),
        _ => None,
    }
}

/// Langage détecté depuis l'extension du fichier.
pub fn language_for_path(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    match extension.as_str() {
        "rs" => Some("rust"),
        "py" | "pyi" => Some("python"),
        "js" | "jsx" | "mjs" | "cjs" => Some("javascript"),
        "ts" | "mts" | "cts" => Some("typescript"),
        "tsx" => Some("tsx"),
        "go" => Some("go"),
        "java" => Some("java"),
        "rb" | "rake" | "gemspec" => Some("ruby"),
        "c" | "h" => Some("c"),
        "cc" | "cpp" | "cxx" | "hh" | "hpp" | "hxx" => Some("cpp"),
        "sh" | "bash" => Some("bash"),
        _ => None,
    }
}

fn node_text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or("")
}

fn compact(text: &str, max: usize) -> String {
    let compacted = text.split_whitespace().collect::<Vec<_>>().join(" ");
    compacted.chars().take(max).collect()
}

fn symbol_kind(language: &str, node: Node<'_>) -> Option<&'static str> {
    let kind = node.kind();
    let mapped = match language {
        "rust" => match kind {
            "function_item" => "function",
            "struct_item" => "struct",
            "enum_item" => "enum",
            "trait_item" => "trait",
            "mod_item" => "module",
            "const_item" | "static_item" => "constant",
            "type_item" => "type",
            "macro_definition" => "macro",
            _ => return None,
        },
        "python" => match kind {
            "function_definition" => "function",
            "class_definition" => "class",
            _ => return None,
        },
        "javascript" | "typescript" | "tsx" => match kind {
            "function_declaration" | "function_expression" | "generator_function_declaration" => {
                "function"
            }
            "class_declaration" => "class",
            "method_definition" => "method",
            "interface_declaration" => "interface",
            "type_alias_declaration" => "type",
            "enum_declaration" => "enum",
            "variable_declarator" => {
                let value = node.child_by_field_name("value");
                let is_function = value.is_some_and(|value| {
                    matches!(
                        value.kind(),
                        "arrow_function" | "function_expression" | "function"
                    )
                });
                if !is_function {
                    return None;
                }
                "function"
            }
            _ => return None,
        },
        "go" => match kind {
            "function_declaration" => "function",
            "method_declaration" => "method",
            "type_spec" => {
                let value_kind = node
                    .child_by_field_name("type")
                    .map(|value| value.kind())
                    .unwrap_or("");
                match value_kind {
                    "struct_type" => "struct",
                    "interface_type" => "interface",
                    _ => "type",
                }
            }
            _ => return None,
        },
        "java" => match kind {
            "class_declaration" | "record_declaration" => "class",
            "interface_declaration" | "annotation_type_declaration" => "interface",
            "enum_declaration" => "enum",
            "method_declaration" | "constructor_declaration" => "method",
            _ => return None,
        },
        "ruby" => match kind {
            "method" | "singleton_method" => "method",
            "class" => "class",
            "module" => "module",
            _ => return None,
        },
        "c" | "cpp" => match kind {
            "function_definition" => "function",
            "struct_specifier" => "struct",
            "union_specifier" => "struct",
            "enum_specifier" => "enum",
            "type_definition" => "type",
            "class_specifier" if language == "cpp" => "class",
            "namespace_definition" if language == "cpp" => "module",
            "alias_declaration" if language == "cpp" => "type",
            _ => return None,
        },
        "bash" => match kind {
            "function_definition" => "function",
            _ => return None,
        },
        _ => return None,
    };
    Some(mapped)
}

fn is_container(language: &str, node: Node<'_>) -> bool {
    let kind = node.kind();
    match language {
        "rust" => matches!(kind, "impl_item" | "trait_item" | "mod_item"),
        "python" => kind == "class_definition",
        "javascript" | "typescript" | "tsx" => {
            matches!(kind, "class_declaration" | "class")
        }
        "go" => false,
        "java" => matches!(
            kind,
            "class_declaration"
                | "interface_declaration"
                | "enum_declaration"
                | "record_declaration"
                | "annotation_type_declaration"
        ),
        "ruby" => matches!(kind, "class" | "module"),
        "cpp" => matches!(
            kind,
            "class_specifier" | "struct_specifier" | "namespace_definition"
        ),
        _ => false,
    }
}

fn container_name(language: &str, node: Node<'_>, source: &str) -> Option<String> {
    let kind = node.kind();
    let name = match language {
        "rust" if node.kind() == "impl_item" => node
            .child_by_field_name("type")
            .map(|value| node_text(value, source)),
        "rust" => node
            .child_by_field_name("name")
            .map(|value| node_text(value, source)),
        "python" | "javascript" | "typescript" | "tsx" | "java" | "ruby" | "bash" => node
            .child_by_field_name("name")
            .map(|value| node_text(value, source)),
        "cpp"
            if matches!(
                kind,
                "class_specifier" | "struct_specifier" | "namespace_definition"
            ) =>
        {
            node.child_by_field_name("name")
                .map(|value| node_text(value, source))
        }
        _ => None,
    }?;
    let cleaned: String = name
        .split(|character: char| !character.is_alphanumeric() && character != '_')
        .rfind(|part| !part.is_empty())
        .unwrap_or("")
        .to_string();
    (!cleaned.is_empty()).then_some(cleaned)
}

fn declarator_name(node: Node<'_>, source: &str) -> Option<String> {
    let kind = node.kind();
    if matches!(
        kind,
        "identifier" | "field_identifier" | "type_identifier" | "destructor_name" | "operator_name"
    ) {
        let name = node_text(node, source).trim();
        return (!name.is_empty()).then(|| name.to_string());
    }
    if let Some(inner) = node.child_by_field_name("declarator") {
        if let Some(name) = declarator_name(inner, source) {
            return Some(name);
        }
    }
    if let Some(name_node) = node.child_by_field_name("name") {
        if let Some(name) = declarator_name(name_node, source) {
            return Some(name);
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if let Some(name) = declarator_name(child, source) {
            return Some(name);
        }
    }
    None
}

fn symbol_name(node: Node<'_>, source: &str, language: &str) -> Option<String> {
    if let Some(raw) = node.child_by_field_name("name") {
        let name = node_text(raw, source).trim();
        return (!name.is_empty()).then(|| name.to_string());
    }
    if matches!(language, "c" | "cpp") {
        if let Some(declarator) = node.child_by_field_name("declarator") {
            return declarator_name(declarator, source);
        }
    }
    None
}

fn method_receiver(node: Node<'_>, source: &str) -> Option<String> {
    if node.kind() != "method_declaration" {
        return None;
    }
    let receiver = node.child_by_field_name("receiver")?;
    let text = node_text(receiver, source);
    let cleaned: String = text
        .chars()
        .filter(|character| character.is_alphanumeric() || *character == '_')
        .collect();
    (!cleaned.is_empty()).then_some(cleaned)
}

fn signature(node: Node<'_>, source: &str, language: &str) -> String {
    let raw = node_text(node, source);
    let head = raw.split('{').next().unwrap_or(raw);
    let head = if matches!(language, "python" | "ruby" | "bash") {
        head.lines().next().unwrap_or(head)
    } else {
        head
    };
    compact(head, 180)
}

fn symbol_doc(language: &str, node: Node<'_>, source: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut previous = node.prev_named_sibling();
    let mut steps = 0;
    while let Some(sibling) = previous {
        if steps >= 12 {
            break;
        }
        if !sibling.kind().contains("comment") {
            break;
        }
        let text = node_text(sibling, source).trim();
        if !text.is_empty() {
            parts.push(text.to_string());
        }
        previous = sibling.prev_named_sibling();
        steps += 1;
    }
    if language == "python" {
        if let Some(body) = node.child_by_field_name("body") {
            if let Some(first) = body.named_child(0) {
                if first.kind() == "expression_statement" {
                    let text = node_text(first, source).trim();
                    if text.starts_with('"') || text.starts_with('\'') {
                        parts.push(text.to_string());
                    }
                }
            }
        }
    }
    let joined = parts.join(" ");
    joined.chars().take(800).collect()
}

fn collect_symbols(
    language: &str,
    node: Node<'_>,
    source: &str,
    file_path: &str,
    container: &Option<String>,
    out: &mut Vec<CodeSymbolRecord>,
) {
    let mut next_container = container.clone();
    if is_container(language, node) {
        if let Some(name) = container_name(language, node, source) {
            next_container = Some(name);
        }
    }
    if let Some(kind) = symbol_kind(language, node) {
        if let Some(name) = symbol_name(node, source, language) {
            let parent = if language == "go" && node.kind() == "method_declaration" {
                method_receiver(node, source)
            } else {
                container.clone()
            };
            let qualified_name = match parent.as_deref() {
                Some(parent) if !parent.is_empty() => format!("{parent}::{name}"),
                _ => name.clone(),
            };
            out.push(CodeSymbolRecord {
                file_path: file_path.to_string(),
                language: language.to_string(),
                kind: kind.to_string(),
                name,
                qualified_name,
                line: node.start_position().row as u32 + 1,
                end_line: node.end_position().row as u32 + 1,
                signature: signature(node, source, language),
                doc: symbol_doc(language, node, source),
            });
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_symbols(language, child, source, file_path, &next_container, out);
    }
}

fn collect_imports(
    language: &str,
    node: Node<'_>,
    source: &str,
    file_path: &str,
    out: &mut Vec<CodeImportRecord>,
) {
    let kind = node.kind();
    let is_import = match language {
        "rust" => kind == "use_declaration",
        "python" => matches!(kind, "import_statement" | "import_from_statement"),
        "javascript" | "typescript" | "tsx" => kind == "import_statement",
        "go" => kind == "import_spec",
        "java" => matches!(kind, "import_declaration" | "package_declaration"),
        "c" | "cpp" => kind == "preproc_include",
        _ => false,
    };
    let ruby_require = language == "ruby" && node.kind() == "call" && {
        let text = node_text(node, source).trim_start();
        text.starts_with("require") || text.starts_with("load ")
    };
    if is_import || ruby_require {
        let module = compact(node_text(node, source), 240);
        if !module.is_empty() {
            out.push(CodeImportRecord {
                file_path: file_path.to_string(),
                language: language.to_string(),
                module,
                alias: String::new(),
                line: node.start_position().row as u32 + 1,
            });
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_imports(language, child, source, file_path, out);
    }
}

fn callee_name(raw: &str) -> Option<String> {
    let before_args = raw.split(['(', '<']).next().unwrap_or(raw).trim();
    let last = before_args
        .rsplit(['.', ':', '>', '-'])
        .find(|part| !part.trim().is_empty())?
        .trim();
    let cleaned: String = last
        .chars()
        .take_while(|character| character.is_alphanumeric() || *character == '_')
        .collect();
    if cleaned.is_empty()
        || !cleaned
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_')
    {
        return None;
    }
    Some(cleaned)
}

fn call_function_node<'a>(language: &str, node: Node<'a>) -> Option<Node<'a>> {
    match (language, node.kind()) {
        ("java", "method_invocation") => node.child_by_field_name("name"),
        ("java", "object_creation_expression") => node.child_by_field_name("type"),
        ("ruby", "call") => node.child_by_field_name("method"),
        (_, "call_expression" | "call" | "new_expression") => node
            .child_by_field_name("function")
            .or_else(|| node.child_by_field_name("constructor")),
        (_, "macro_invocation") => node.child_by_field_name("macro"),
        _ => None,
    }
}

fn collect_calls(
    language: &str,
    node: Node<'_>,
    source: &str,
    file_path: &str,
    symbols: &[CodeSymbolRecord],
    out: &mut Vec<CodeCallRecord>,
) {
    let is_call = match (language, node.kind()) {
        (_, "call_expression") => matches!(
            language,
            "rust" | "c" | "cpp" | "javascript" | "typescript" | "tsx" | "go"
        ),
        ("ruby", "call") | ("python", "call") => true,
        ("javascript" | "typescript" | "tsx", "new_expression") => true,
        ("java", "method_invocation" | "object_creation_expression") => true,
        ("rust", "macro_invocation") => true,
        _ => false,
    };
    if is_call {
        if let Some(function) = call_function_node(language, node) {
            if let Some(callee) = callee_name(node_text(function, source)) {
                let line = node.start_position().row as u32 + 1;
                let caller = symbols
                    .iter()
                    .filter(|symbol| {
                        symbol.file_path == file_path
                            && symbol.line <= line
                            && line <= symbol.end_line
                    })
                    .min_by_key(|symbol| symbol.end_line.saturating_sub(symbol.line))
                    .map(|symbol| symbol.qualified_name.clone())
                    .unwrap_or_else(|| "<module>".to_string());
                out.push(CodeCallRecord {
                    file_path: file_path.to_string(),
                    language: language.to_string(),
                    caller,
                    callee,
                    line,
                });
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_calls(language, child, source, file_path, symbols, out);
    }
}

/// Analyse un source et retourne symboles, imports et appels.
fn reference_identifier_kind(kind: &str) -> bool {
    matches!(
        kind,
        "identifier"
            | "type_identifier"
            | "field_identifier"
            | "property_identifier"
            | "shorthand_property_identifier"
            | "shorthand_property_identifier_pattern"
            | "namespace_identifier"
            | "simple_identifier"
            | "variable_name"
            | "class_identifier"
            | "method_name"
    )
}

fn is_definition_name(node: Node<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    if parent
        .child_by_field_name("name")
        .is_some_and(|name| name.id() == node.id())
    {
        let kind = parent.kind();
        return kind.contains("function")
            || kind.contains("method")
            || kind.contains("class")
            || kind.contains("struct")
            || kind.contains("enum")
            || kind.contains("trait")
            || kind.contains("interface")
            || kind.contains("definition")
            || kind.contains("declaration")
            || kind.contains("item")
            || kind == "variable_declarator"
            || kind == "const_item"
            || kind == "type_item"
            || kind == "module";
    }
    false
}

fn enclosing_symbol(symbols: &[CodeSymbolRecord], line: u32) -> Option<&CodeSymbolRecord> {
    symbols
        .iter()
        .filter(|symbol| symbol.line <= line && line <= symbol.end_line)
        .min_by_key(|symbol| symbol.end_line.saturating_sub(symbol.line))
}

fn collect_references(
    node: Node<'_>,
    source: &str,
    language: &str,
    file_path: &str,
    symbols: &[CodeSymbolRecord],
    out: &mut Vec<CodeReferenceRecord>,
) {
    if out.len() >= 4_000 {
        return;
    }
    if reference_identifier_kind(node.kind()) && !is_definition_name(node) {
        let name = node_text(node, source).trim();
        if !name.is_empty() && name.len() <= 120 && !name.chars().any(char::is_whitespace) {
            let line = node.start_position().row as u32 + 1;
            let container = enclosing_symbol(symbols, line)
                .map(|symbol| symbol.qualified_name.clone())
                .unwrap_or_default();
            let duplicate = out.iter().any(|existing| {
                existing.name == name && existing.line == line && existing.container == container
            });
            if !duplicate {
                out.push(CodeReferenceRecord {
                    file_path: file_path.to_string(),
                    language: language.to_string(),
                    name: name.to_string(),
                    container,
                    line,
                });
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_references(child, source, language, file_path, symbols, out);
    }
}

pub fn parse_source(language: &str, file_path: &str, source: &str) -> Option<ParsedFile> {
    let ts_lang = ts_language(language)?;
    let mut parser = Parser::new();
    parser.set_language(&ts_lang).ok()?;
    let tree = parser.parse(source, None)?;
    let root = tree.root_node();
    let mut symbols = Vec::new();
    collect_symbols(language, root, source, file_path, &None, &mut symbols);
    let mut imports = Vec::new();
    collect_imports(language, root, source, file_path, &mut imports);
    let mut calls = Vec::new();
    collect_calls(language, root, source, file_path, &symbols, &mut calls);
    let mut references = Vec::new();
    collect_references(root, source, language, file_path, &symbols, &mut references);
    Some(ParsedFile {
        language: language.to_string(),
        symbols,
        imports,
        calls,
        references,
    })
}

fn collect_repo_files(directory: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if out.len() >= MAX_INDEX_FILES {
        return Ok(());
    }
    let entries = std::fs::read_dir(directory).map_err(|error| error.to_string())?;
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if out.len() >= MAX_INDEX_FILES {
            break;
        }
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            if SKIP_DIRS.contains(&name) || name.starts_with('.') {
                continue;
            }
            collect_repo_files(&path, out)?;
        } else if metadata.is_file()
            && metadata.len() <= MAX_INDEX_FILE_BYTES
            && language_for_path(&path).is_some()
        {
            out.push(path);
        }
    }
    Ok(())
}

/// Indexe (ou met à jour) tous les fichiers de code d'un dépôt/dossier.
pub fn index_repository(db: &Db, root: &Path, force: bool) -> Result<IndexOutcome, String> {
    let root = std::fs::canonicalize(root).map_err(|error| error.to_string())?;
    if !root.is_dir() {
        return Err("Le chemin à indexer n'est pas un dossier.".into());
    }
    let root_key = root.to_string_lossy().into_owned();
    let existing: HashMap<String, glm_memory::CodeFileRecord> = db
        .code_files_for_root(&root_key)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|file| (file.path.clone(), file))
        .collect();
    // Une racine indexée avec un format antérieur (références, docstrings,
    // embeddings) est réindexée une seule fois, même si elle ne contient
    // légitimement aucune référence.
    let force = force
        || (!existing.is_empty()
            && db.code_index_version(&root_key).unwrap_or(0) < CODE_INDEX_VERSION);
    let mut candidates = Vec::new();
    collect_repo_files(&root, &mut candidates)?;
    let mut seen: HashSet<String> = HashSet::new();
    let mut outcome = IndexOutcome {
        root: root_key.clone(),
        ..IndexOutcome::default()
    };
    for path in candidates {
        let relative = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let Some(language) = language_for_path(&path) else {
            continue;
        };
        seen.insert(relative.clone());
        let metadata = std::fs::metadata(&path).map_err(|error| error.to_string())?;
        let size = metadata.len() as i64;
        let mtime = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_millis() as i64)
            .unwrap_or(0);
        if !force
            && existing.get(&relative).is_some_and(|file| {
                file.mtime == mtime && file.size == size && file.language == language
            })
        {
            outcome.files_unchanged += 1;
            continue;
        }
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Some(parsed) = parse_source(language, &relative, &source) else {
            continue;
        };
        db.replace_code_file(
            &root_key,
            &relative,
            &parsed.language,
            mtime,
            size,
            &parsed.symbols,
            &parsed.imports,
            &parsed.calls,
            &parsed.references,
        )
        .map_err(|error| error.to_string())?;
        outcome.files_indexed += 1;
        outcome.symbols += parsed.symbols.len();
        outcome.imports += parsed.imports.len();
        outcome.calls += parsed.calls.len();
    }
    for path in existing.keys() {
        if !seen.contains(path) {
            db.code_delete_file(&root_key, path)
                .map_err(|error| error.to_string())?;
            outcome.files_removed += 1;
        }
    }
    db.mark_code_index_version(&root_key, CODE_INDEX_VERSION)
        .map_err(|error| error.to_string())?;
    Ok(outcome)
}

/// Calcule et formate les appelants transitifs d'un symbole (analyse
/// d'impact) jusqu'à `max_depth` niveaux.
pub const CODE_INDEX_VERSION: i64 = 2;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rust_symbols_imports_and_calls() {
        let source = r#"
use std::collections::HashMap;
use serde::Serialize as Ser;

pub struct Engine {
    count: usize,
}

impl Engine {
    pub fn run(&mut self, value: usize) -> usize {
        helper(value);
        self.count + value
    }
}

fn helper(value: usize) -> usize {
    value + 1
}
"#;
        let parsed = parse_source("rust", "src/engine.rs", source).expect("parse rust");
        let names: Vec<&str> = parsed
            .symbols
            .iter()
            .map(|symbol| symbol.qualified_name.as_str())
            .collect();
        assert!(names.contains(&"Engine"), "{names:?}");
        assert!(names.contains(&"Engine::run"), "{names:?}");
        assert!(names.contains(&"helper"), "{names:?}");
        assert!(parsed.symbols.iter().any(|symbol| symbol.kind == "struct"));
        assert!(parsed
            .imports
            .iter()
            .any(|import| import.module.contains("std::collections::HashMap")));
        assert!(parsed
            .calls
            .iter()
            .any(|call| call.callee == "helper" && call.caller == "Engine::run"));
    }

    #[test]
    fn parses_python_javascript_and_go_symbols() {
        let python = parse_source(
            "python",
            "app.py",
            "import os\nfrom pathlib import Path\n\nclass Service:\n    def handle(self, item):\n        return process(item)\n\ndef process(item):\n    return item\n",
        )
        .expect("parse python");
        let python_names: Vec<&str> = python
            .symbols
            .iter()
            .map(|symbol| symbol.name.as_str())
            .collect();
        assert!(python_names.contains(&"Service"));
        assert!(python_names.contains(&"handle"));
        assert!(python_names.contains(&"process"));
        assert!(python.imports.len() >= 2);
        assert!(python.calls.iter().any(|call| call.callee == "process"));

        let js = parse_source(
            "typescript",
            "web.ts",
            "import { helper } from './utils';\nexport function run(value: number) {\n  return helper(value);\n}\nclass Client {\n  connect() { return run(1); }\n}\n",
        )
        .expect("parse ts");
        let js_names: Vec<&str> = js
            .symbols
            .iter()
            .map(|symbol| symbol.name.as_str())
            .collect();
        assert!(js_names.contains(&"run"), "{js_names:?}");
        assert!(js_names.contains(&"Client"), "{js_names:?}");
        assert!(js_names.contains(&"connect"), "{js_names:?}");
        assert!(js
            .imports
            .iter()
            .any(|import| import.module.contains("./utils")));

        let go = parse_source(
            "go",
            "main.go",
            "package main\nimport \"fmt\"\ntype Server struct { name string }\nfunc (s *Server) Start() { fmt.Println(\"ok\") }\nfunc main() { Start() }\n",
        )
        .expect("parse go");
        let go_names: Vec<&str> = go
            .symbols
            .iter()
            .map(|symbol| symbol.name.as_str())
            .collect();
        assert!(go_names.contains(&"Server"), "{go_names:?}");
        assert!(go_names.contains(&"Start"), "{go_names:?}");
        assert!(go_names.contains(&"main"), "{go_names:?}");
        assert!(go
            .imports
            .iter()
            .any(|import| import.module.contains("fmt")));
    }

    #[test]
    fn parses_java_ruby_c_cpp_and_bash_symbols() {
        let java = parse_source(
            "java",
            "src/Service.java",
            "package demo;\nimport java.util.List;\nclass Service {\n  public void run(int x) { helper(x); }\n  void helper(int x) {}\n}\n",
        )
        .expect("parse java");
        let java_names: Vec<&str> = java
            .symbols
            .iter()
            .map(|symbol| symbol.qualified_name.as_str())
            .collect();
        assert!(java_names.contains(&"Service"), "{java_names:?}");
        assert!(java_names.contains(&"Service::run"), "{java_names:?}");
        assert!(java_names.contains(&"Service::helper"), "{java_names:?}");
        assert!(java
            .imports
            .iter()
            .any(|import| import.module.contains("java.util.List")));
        assert!(java
            .calls
            .iter()
            .any(|call| call.callee == "helper" && call.caller == "Service::run"));

        let ruby = parse_source(
            "ruby",
            "app.rb",
            "require 'json'\nclass Service\n  def run(x)\n    helper(x)\n  end\n  def helper(x)\n    x\n  end\nend\n",
        )
        .expect("parse ruby");
        let ruby_names: Vec<&str> = ruby
            .symbols
            .iter()
            .map(|symbol| symbol.qualified_name.as_str())
            .collect();
        assert!(ruby_names.contains(&"Service"), "{ruby_names:?}");
        assert!(ruby_names.contains(&"Service::run"), "{ruby_names:?}");
        assert!(ruby
            .imports
            .iter()
            .any(|import| import.module.contains("require")));
        assert!(ruby.calls.iter().any(|call| call.callee == "helper"));

        let c = parse_source(
            "c",
            "main.c",
            "#include <stdio.h>\nstruct Point { int x; };\nint helper(int x) { return x + 1; }\nint main(void) { return helper(1); }\n",
        )
        .expect("parse c");
        let c_names: Vec<&str> = c
            .symbols
            .iter()
            .map(|symbol| symbol.name.as_str())
            .collect();
        assert!(c_names.contains(&"Point"), "{c_names:?}");
        assert!(c_names.contains(&"helper"), "{c_names:?}");
        assert!(c_names.contains(&"main"), "{c_names:?}");
        assert!(c
            .imports
            .iter()
            .any(|import| import.module.contains("stdio.h")));
        assert!(c
            .calls
            .iter()
            .any(|call| call.callee == "helper" && call.caller == "main"));

        let cpp = parse_source(
            "cpp",
            "app.cpp",
            "#include <vector>\nclass Engine {\n public:\n  void run() { helper(); }\n  void helper() {}\n};\nnamespace ns {\nint compute(int x) { return x; }\n}\n",
        )
        .expect("parse cpp");
        let cpp_names: Vec<&str> = cpp
            .symbols
            .iter()
            .map(|symbol| symbol.qualified_name.as_str())
            .collect();
        assert!(cpp_names.contains(&"Engine"), "{cpp_names:?}");
        assert!(cpp_names.contains(&"Engine::run"), "{cpp_names:?}");
        assert!(cpp_names.contains(&"ns::compute"), "{cpp_names:?}");
        assert!(cpp
            .imports
            .iter()
            .any(|import| import.module.contains("vector")));
        assert!(cpp.calls.iter().any(|call| call.callee == "helper"));

        let bash = parse_source(
            "bash",
            "deploy.sh",
            "#!/bin/bash\nfunction deploy() {\n  echo ok\n}\ndeploy\n",
        )
        .expect("parse bash");
        assert!(bash
            .symbols
            .iter()
            .any(|symbol| symbol.name == "deploy" && symbol.kind == "function"));
    }

    #[test]
    fn indexes_a_repository_incrementally_and_searches_symbols() {
        let directory = tempfile::tempdir().expect("dir");
        let root = directory.path();
        std::fs::create_dir_all(root.join("src")).expect("src");
        std::fs::write(
            root.join("src/lib.rs"),
            "pub fn gamma() -> i32 { alpha() }\npub fn alpha() -> i32 { beta() }\nfn beta() -> i32 { 1 }\n",
        )
        .expect("lib.rs");
        std::fs::write(root.join("README.md"), "# Doc\n").expect("readme");
        let db = Db::open_in_memory().expect("db");
        let first = index_repository(&db, root, false).expect("index");
        assert_eq!(first.files_indexed, 1);
        assert_eq!(first.symbols, 3);
        let second = index_repository(&db, root, false).expect("index 2");
        assert_eq!(second.files_indexed, 0);
        assert_eq!(second.files_unchanged, 1);
        let root_key = root
            .canonicalize()
            .expect("canon")
            .to_string_lossy()
            .into_owned();
        let symbols = db
            .code_search_symbols(Some(&root_key), "alpha", None, 10)
            .expect("search");
        assert_eq!(symbols.len(), 1);
        assert_eq!(symbols[0].file_path, "src/lib.rs");
        let callers = db
            .code_search_calls(Some(&root_key), "beta", "callers", 10)
            .expect("callers");
        assert!(callers.iter().any(|call| call.caller == "alpha"));
        let formatted = format_calls_resolved(&db, Some(&root_key), &callers, "callers");
        assert!(
            formatted.contains("défini dans src/lib.rs:3"),
            "{formatted}"
        );
        let impact = format_impact(&db, Some(&root_key), "beta", 3).expect("impact");
        assert!(impact.contains("alpha → beta"), "{impact}");
        assert!(impact.contains("gamma → alpha"), "{impact}");
        assert!(impact.contains("profondeur 2"), "{impact}");
        assert!(format_impact(&db, Some(&root_key), "beta", 1)
            .expect("impact 1")
            .contains("alpha → beta"));
        assert!(format_impact(&db, Some(&root_key), "inconnu", 3)
            .expect("impact vide")
            .contains("Aucun appelant"));
        let context = format_symbol_context(&db, Some(&root_key), "alpha", 10).expect("context");
        assert!(context.contains("Définitions"), "{context}");
        assert!(context.contains("alpha"), "{context}");
        assert!(context.contains("gamma → alpha"), "{context}");
        assert!(context.contains("alpha → beta"), "{context}");
        let semantic = format_semantic_symbols(&db, Some(&root_key), "gamma", 5).expect("sem");
        assert!(semantic.contains("gamma"), "{semantic}");
        let references =
            format_symbol_references(&db, Some(&root_key), "alpha", 20).expect("references");
        assert!(references.contains("src/lib.rs:1"), "{references}");
        assert!(format_symbol_references(&db, Some(&root_key), " ", 20).is_err());
        let snippet = format_symbol_snippet(&db, Some(&root_key), "gamma", 5, 20).expect("snippet");
        assert!(
            snippet.contains("pub fn gamma() -> i32 { alpha() }"),
            "{snippet}"
        );
        assert!(snippet.contains("1: "), "{snippet}");
        assert!(
            format_symbol_snippet(&db, Some(&root_key), "inconnu", 5, 20)
                .expect("snippet absent")
                .contains("Aucun symbole")
        );
        let outline = format_file_outline(&db, Some(&root_key), "lib.rs", 50).expect("file");
        assert!(outline.contains("## `src/lib.rs` [rust]"), "{outline}");
        assert!(outline.contains("`[function]` gamma"), "{outline}");
        assert!(outline.contains("gamma → alpha"), "{outline}");
        assert!(format_file_outline(&db, Some(&root_key), "absent.rs", 50)
            .expect("file absent")
            .contains("Aucun fichier"));
        assert!(format_file_outline(&db, Some(&root_key), " ", 50).is_err());
        let scored = db
            .code_semantic_symbols(Some(&root_key), "gamma", 5)
            .expect("semantic scored");
        assert_eq!(
            scored.first().map(|(_, symbol)| symbol.name.as_str()),
            Some("gamma")
        );
        std::fs::create_dir_all(root.join("tests")).expect("tests dir");
        std::fs::write(
            root.join("tests/lib_test.rs"),
            "#[test]\nfn gamma_works() { assert_eq!(1, 1); }\n",
        )
        .expect("test file");
        let refreshed = index_repository(&db, root, false).expect("reindex tests");
        assert_eq!(refreshed.files_indexed, 1, "{refreshed:?}");
        let ask = format_repo_ask(&db, Some(&root_key), "gamma appelle alpha", 5).expect("ask");
        assert!(ask.contains("Ask the repo"), "{ask}");
        assert!(ask.contains("Symboles pertinents"), "{ask}");
        assert!(ask.contains("gamma"), "{ask}");
        assert!(ask.contains("tests/lib_test.rs"), "{ask}");
        assert!(format_repo_ask(&db, Some(&root_key), "  ", 5).is_err());
        std::fs::remove_file(root.join("tests/lib_test.rs")).expect("remove test");
        std::fs::remove_file(root.join("src/lib.rs")).expect("remove");
        let third = index_repository(&db, root, false).expect("index 3");
        assert_eq!(third.files_removed, 2);
        assert!(db
            .code_search_symbols(Some(&root_key), "alpha", None, 10)
            .expect("search")
            .is_empty());
        assert_eq!(
            db.code_index_version(&root_key).expect("version"),
            CODE_INDEX_VERSION
        );
    }

    #[test]
    fn repository_without_references_is_not_reindexed_every_time() {
        let db = Db::open_in_memory().expect("db");
        let dir = tempfile::tempdir().expect("repo");
        let root = dir.path();
        std::fs::create_dir_all(root.join("src")).expect("src");
        // Fichier de code contenant uniquement une déclaration isolée : zéro
        // référence, mais l'index reste à jour grâce au marqueur de version.
        std::fs::write(root.join("src/consts.rs"), "const VERSION: u32 = 1;\n").expect("write");
        let root_key = std::fs::canonicalize(root)
            .expect("canonical")
            .to_string_lossy()
            .into_owned();
        let first = index_repository(&db, root, false).expect("index 1");
        assert_eq!(first.files_indexed, 1, "{first:?}");
        let second = index_repository(&db, root, false).expect("index 2");
        assert_eq!(second.files_indexed, 0, "{second:?}");
        assert_eq!(second.files_unchanged, 1, "{second:?}");
        db.mark_code_index_version(&root_key, 0).expect("reset");
        let forced = index_repository(&db, root, false).expect("index après migration");
        assert_eq!(forced.files_indexed, 1, "{forced:?}");
        let after = index_repository(&db, root, false).expect("index stable");
        assert_eq!(after.files_indexed, 0, "{after:?}");
    }

    #[test]
    fn stores_and_reads_mission_lessons() {
        let db = Db::open_in_memory().expect("db");
        db.save_mission_lesson(
            "/repo/a",
            "cargo test",
            "Vérifier le module X avant de lancer les tests.",
            Some("m1"),
        )
        .expect("lesson");
        db.save_mission_lesson("/repo/a", "cargo test", "Leçon mise à jour.", Some("m2"))
            .expect("lesson 2");
        db.save_mission_lesson("/repo/b", "npm test", "Autre dépôt.", Some("m3"))
            .expect("lesson 3");
        let lessons = db.mission_lessons_for_repo("/repo/a", 10).expect("lessons");
        assert_eq!(lessons.len(), 1);
        assert_eq!(lessons[0].lesson, "Leçon mise à jour.");
        assert_eq!(lessons[0].source_mission.as_deref(), Some("m2"));
        let id = lessons[0].id;
        assert!(db
            .update_mission_lesson(id, "Leçon éditée à la main.")
            .expect("update"));
        let lessons = db.mission_lessons_for_repo("/repo/a", 10).expect("lessons");
        assert_eq!(lessons[0].lesson, "Leçon éditée à la main.");
        assert!(db.delete_mission_lesson(id).expect("delete"));
        assert!(!db.delete_mission_lesson(id).expect("delete idempotent"));
        let lessons = db.mission_lessons_for_repo("/repo/a", 10).expect("lessons");
        assert!(lessons.is_empty());
    }
}
