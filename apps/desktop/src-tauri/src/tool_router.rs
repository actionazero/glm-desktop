//! Routage sûr des outils : un socle toujours exposé, le reste chargé à la
//! demande par `search_tools`.
//!
//! Contrairement à un filtrage par mots-clés silencieux, le modèle voit
//! toujours les outils essentiels (fichiers, shell, web, RAG, mémoire,
//! sous-agents, missions, worktrees) et peut demander explicitement
//! n'importe quel autre outil. Le registre complet reste utilisé pour
//! l'exécution, les approbations et la découverte.
//!
//! La découverte est hybride : classement BM25 sur le nom et la description
//! (avec synonymes bilingues) fusionné par RRF avec la similarité cosinus
//! d'embeddings. Le chemin asynchrone utilise le moteur d'embeddings configuré
//! (`nomic-embed-text` via Ollama par défaut, cache SQLite, repli local
//! déterministe) ; le chemin synchrone reste le repli local instantané.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use glm_memory::{cosine_similarity, local_embedding, reciprocal_rank_fusion, Db};
use serde_json::Value;

use crate::tools::ToolSpec;

const BM25_K1: f64 = 1.2;
const BM25_B: f64 = 0.75;
/// Le nom de l'outil pèse plus lourd que sa description dans BM25.
const BM25_NAME_WEIGHT: f64 = 3.0;
/// Seuil minimal de similarité cosinus pour retenir un candidat vectoriel.
const MIN_EMBEDDING_COSINE: f32 = 0.08;

pub const SETTING_KEY: &str = "agent.toolRouting";
pub const SETTING_SEMANTIC_KEY: &str = "agent.toolRoutingSemantic";

/// Outils toujours exposés : ils couvrent le travail courant et les
/// fonctionnalités explicitement citées par le prompt système.
pub const CORE_TOOLS: &[&str] = &[
    "search_tools",
    "read_file",
    "read_file_range",
    "list_directory",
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
    "consult_bot",
];

const STOPWORDS: &[&str] = &[
    "les", "des", "une", "dans", "pour", "avec", "sur", "par", "pas", "que", "qui", "quoi", "est",
    "sont", "mon", "mes", "ton", "tes", "son", "ses", "nos", "vos", "leur", "leurs", "aux", "du",
    "de", "la", "le", "un", "et", "ou", "en", "au", "ce", "cet", "cette", "ces", "the", "and",
    "for", "with", "from", "this", "that", "your", "you", "please", "peux", "peut", "veux", "veut",
    "fais", "faire", "moi", "toi", "lui", "nous", "vous", "mais", "donc", "car", "comme", "tout",
    "tous", "toute", "toutes", "plus", "moins", "il", "elle", "on", "se", "sa", "ma", "ta", "ne",
    "ni", "si", "me", "te", "tu", "je",
];

fn normalize(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.to_lowercase().chars() {
        let mapped = match character {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' | 'ì' => 'i',
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'œ' => 'o',
            '’' | '\'' => ' ',
            _ => character,
        };
        if mapped.is_alphanumeric() {
            out.push(mapped);
        } else {
            out.push(' ');
        }
    }
    out
}

fn raw_tokens(value: &str) -> Vec<String> {
    normalize(value)
        .split_whitespace()
        .filter(|word| word.chars().count() >= 2 && !STOPWORDS.contains(word))
        .map(|word| {
            let mut word = word.to_string();
            if word.ends_with('s') && word.chars().count() > 4 {
                word.pop();
            }
            word
        })
        .collect()
}

fn synonyms(token: &str) -> &'static [&'static str] {
    match token {
        "fichier" | "fichiers" | "file" | "files" => &["file", "fichier", "files", "fichiers"],
        "dossier" | "dossiers" | "repertoire" | "repertoires" | "directory" | "folder" | "dir" => {
            &["directory", "folder", "dir", "dossier", "repertoire"]
        }
        "recherche" | "rechercher" | "cherche" | "chercher" | "search" | "find" => {
            &["search", "find", "recherche", "chercher"]
        }
        "image" | "images" | "picture" | "pictures" | "photo" | "photos" => {
            &["image", "picture", "photo"]
        }
        "video" | "videos" => &["video"],
        "heure" | "heures" | "date" | "temps" | "time" | "clock" => {
            &["time", "date", "clock", "heure"]
        }
        "musique" | "music" | "audio" => &["music", "audio", "musique"],
        "mail" | "mails" | "email" | "emails" | "courriel" | "courriels" => {
            &["mail", "email", "courriel"]
        }
        "calendrier" | "agenda" | "calendar" => &["calendar", "event", "agenda", "calendrier"],
        "ecran" | "ecrans" | "screen" | "screenshot" | "screenshots" => {
            &["screen", "screenshot", "ecran", "capture"]
        }
        "souris" | "mouse" => &["mouse", "pointer", "cursor", "souris"],
        "clavier" | "keyboard" => &["keyboard", "type", "key", "clavier"],
        "navigateur" | "navigation" | "naviguer" | "browser" | "navigate" => {
            &["browser", "navigate", "web", "navigateur"]
        }
        "competence" | "competences" | "skill" | "skills" => {
            &["skill", "competence", "competences"]
        }
        "sous" | "agent" | "agents" | "subagent" | "subagents" => {
            &["subagent", "agent", "delegation"]
        }
        "connecteur" | "connecteurs" | "integration" | "integrations" | "connection"
        | "connector" => &["connection", "connector", "integration", "connecteur"],
        "processus" | "process" => &["process"],
        "document" | "documents" | "doc" | "docs" => &["document", "file", "doc"],
        "erreur" | "erreurs" | "bug" | "bugs" | "error" | "fix" => {
            &["error", "bug", "fix", "erreur"]
        }
        "corrige" | "corriger" | "correction" => &["fix", "edit"],
        "test" | "tests" | "tester" => &["test", "browser"],
        _ => &[],
    }
}

fn expanded_tokens(query: &str) -> BTreeSet<String> {
    let mut expanded = BTreeSet::new();
    for token in raw_tokens(query) {
        expanded.insert(token.clone());
        for synonym in synonyms(&token) {
            expanded.insert((*synonym).to_string());
        }
    }
    expanded
}

struct ToolDocument {
    term_frequencies: HashMap<String, f64>,
    length: f64,
    embedding: Vec<f32>,
    normalized_name: String,
}

fn embedding_text(spec: &ToolSpec) -> String {
    let normalized_name = normalize(&spec.definition.name);
    format!(
        "{normalized_name} {normalized_name} {}",
        spec.definition.description
    )
}

fn build_tool_document(spec: &ToolSpec) -> ToolDocument {
    let mut term_frequencies: HashMap<String, f64> = HashMap::new();
    let mut length = 0.0;
    for token in raw_tokens(&spec.definition.name) {
        *term_frequencies.entry(token).or_default() += BM25_NAME_WEIGHT;
        length += BM25_NAME_WEIGHT;
    }
    for token in raw_tokens(&spec.definition.description) {
        *term_frequencies.entry(token).or_default() += 1.0;
        length += 1.0;
    }
    let normalized_name = normalize(&spec.definition.name);
    let embedding_text = embedding_text(spec);
    ToolDocument {
        term_frequencies,
        length,
        embedding: local_embedding(&embedding_text),
        normalized_name,
    }
}

fn normalize_limit(limit: Option<u64>) -> usize {
    (limit.unwrap_or(6) as usize).clamp(1, 12)
}

fn rank_vector_scores(registry: &[ToolSpec], mut scored: Vec<(usize, f32)>) -> Vec<String> {
    scored.retain(|(_, score)| *score >= MIN_EMBEDDING_COSINE);
    scored.sort_by(|left, right| {
        right
            .1
            .partial_cmp(&left.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                registry[left.0]
                    .definition
                    .name
                    .cmp(&registry[right.0].definition.name)
            })
    });
    scored
        .into_iter()
        .map(|(index, _)| registry[index].definition.name.clone())
        .collect()
}

fn search_tools_internal(
    registry: &[ToolSpec],
    query: &str,
    limit: usize,
    external_embeddings: Option<(&[f32], &[Vec<f32>])>,
) -> Vec<ToolSpec> {
    let query = query.trim();
    if query.is_empty() || registry.is_empty() {
        return Vec::new();
    }
    let documents: Vec<ToolDocument> = registry.iter().map(build_tool_document).collect();
    let expanded = expanded_tokens(query);
    let normalized_query = normalize(query);

    let mut exact_ids = Vec::new();
    let mut contained_ids = Vec::new();
    for (spec, document) in registry.iter().zip(&documents) {
        let name = spec.definition.name.as_str();
        if document.normalized_name == normalized_query {
            exact_ids.push(name.to_string());
        } else if !normalized_query.is_empty()
            && document.normalized_name.contains(&normalized_query)
        {
            contained_ids.push(name.to_string());
        }
    }
    exact_ids.sort();
    contained_ids.sort();

    // BM25 : IDF sur le corpus de tools, normalisation par la longueur.
    let document_count = documents.len() as f64;
    let mut document_frequency: HashMap<&str, usize> = HashMap::new();
    for document in &documents {
        for term in document.term_frequencies.keys() {
            *document_frequency.entry(term.as_str()).or_default() += 1;
        }
    }
    let average_length = (documents
        .iter()
        .map(|document| document.length)
        .sum::<f64>()
        / document_count)
        .max(1.0);
    let mut bm25_scores: Vec<(usize, f64)> = Vec::new();
    for (index, document) in documents.iter().enumerate() {
        let mut score = 0.0;
        for term in &expanded {
            let Some(term_frequency) = document.term_frequencies.get(term).copied() else {
                continue;
            };
            if term_frequency <= 0.0 {
                continue;
            }
            let frequency = document_frequency.get(term.as_str()).copied().unwrap_or(0) as f64;
            let idf = (1.0 + (document_count - frequency + 0.5) / (frequency + 0.5)).ln();
            let denominator = term_frequency
                + BM25_K1 * (1.0 - BM25_B + BM25_B * (document.length / average_length));
            score += idf * (term_frequency * (BM25_K1 + 1.0)) / denominator;
        }
        if score > 0.0 {
            bm25_scores.push((index, score));
        }
    }
    bm25_scores.sort_by(|left, right| {
        right
            .1
            .partial_cmp(&left.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                registry[left.0]
                    .definition
                    .name
                    .cmp(&registry[right.0].definition.name)
            })
    });
    let bm25_ids: Vec<String> = bm25_scores
        .into_iter()
        .map(|(index, _)| registry[index].definition.name.clone())
        .collect();

    // Embeddings : vecteurs du moteur configuré s'ils sont fournis, sinon
    // repli local enrichi des synonymes de la requête.
    let vector_ids: Vec<String> = match external_embeddings {
        Some((query_vector, document_vectors))
            if document_vectors.len() == documents.len()
                && document_vectors
                    .iter()
                    .all(|vector| vector.len() == query_vector.len() && !vector.is_empty()) =>
        {
            let scored = document_vectors
                .iter()
                .enumerate()
                .map(|(index, vector)| (index, cosine_similarity(query_vector, vector)))
                .collect();
            rank_vector_scores(registry, scored)
        }
        _ => {
            let mut query_text = normalized_query;
            for token in &expanded {
                query_text.push(' ');
                query_text.push_str(token);
            }
            let query_embedding = local_embedding(&query_text);
            let scored = documents
                .iter()
                .enumerate()
                .map(|(index, document)| {
                    (
                        index,
                        cosine_similarity(&query_embedding, &document.embedding),
                    )
                })
                .collect();
            rank_vector_scores(registry, scored)
        }
    };

    let mut rankings: Vec<Vec<String>> = Vec::new();
    for ranking in [exact_ids, contained_ids, bm25_ids, vector_ids] {
        if !ranking.is_empty() {
            rankings.push(ranking);
        }
    }
    if rankings.is_empty() {
        return Vec::new();
    }
    let by_name: HashMap<&str, &ToolSpec> = registry
        .iter()
        .map(|spec| (spec.definition.name.as_str(), spec))
        .collect();
    reciprocal_rank_fusion(&rankings, registry.len())
        .into_iter()
        .filter_map(|(name, _)| by_name.get(name.as_str()).map(|spec| (*spec).clone()))
        .take(limit.clamp(1, 12))
        .collect()
}

/// Recherche hybride synchrone avec l'embedding local déterministe.
/// Un nom exact reste toujours prioritaire.
pub fn search_tools(registry: &[ToolSpec], query: &str, limit: usize) -> Vec<ToolSpec> {
    search_tools_internal(registry, query, limit, None)
}

/// Vrai si le routage sémantique par le moteur d'embeddings configuré est
/// activé (ON par défaut).
pub fn semantic_routing_enabled(db: &Db) -> bool {
    let env_disabled = std::env::var("GLM_DISABLE_SEMANTIC_TOOL_ROUTER")
        .ok()
        .is_some_and(|value| matches!(value.trim(), "1" | "true" | "yes"));
    if env_disabled {
        return false;
    }
    db.get_setting(SETTING_SEMANTIC_KEY)
        .ok()
        .flatten()
        .map(|value| {
            !matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "false" | "0" | "off"
            )
        })
        .unwrap_or(true)
}

/// Recherche hybride asynchrone : BM25 + embeddings du moteur configuré
/// (`nomic-embed-text` via Ollama par défaut, cache SQLite partagé avec les
/// documents, repli local déterministe si le provider est indisponible).
pub async fn search_tools_semantic(
    db: &Db,
    registry: &[ToolSpec],
    query: &str,
    limit: usize,
) -> Vec<ToolSpec> {
    let query = query.trim();
    if query.is_empty() || registry.is_empty() || !semantic_routing_enabled(db) {
        return search_tools(registry, query, limit);
    }
    let config = crate::documents::EmbeddingConfig::load(db);
    if config.provider == "local" {
        return search_tools(registry, query, limit);
    }
    let mut items: Vec<(String, String)> = Vec::with_capacity(registry.len() + 1);
    items.push((crate::documents::content_hash(query), query.to_string()));
    for spec in registry {
        let text = embedding_text(spec);
        items.push((crate::documents::content_hash(&text), text));
    }
    let outcome = crate::documents::embed_hashed(db, &config, &items).await;
    if outcome.model == glm_memory::LOCAL_EMBEDDING_MODEL || outcome.vectors.len() != items.len() {
        return search_tools_internal(registry, query, limit, None);
    }
    let Some((query_vector, document_vectors)) = outcome.vectors.split_first() else {
        return search_tools_internal(registry, query, limit, None);
    };
    search_tools_internal(
        registry,
        query,
        limit,
        Some((query_vector.as_slice(), document_vectors)),
    )
}

pub fn routing_enabled(db: &glm_memory::Db) -> bool {
    let env_disabled = std::env::var("GLM_DISABLE_TOOL_ROUTER")
        .ok()
        .is_some_and(|value| matches!(value.trim(), "1" | "true" | "yes"));
    if env_disabled {
        return false;
    }
    db.get_setting(SETTING_KEY)
        .ok()
        .flatten()
        .map(|value| {
            !matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "false" | "0" | "off"
            )
        })
        .unwrap_or(true)
}

/// Réglage de pré-sélection par intention (`agent.toolPreselect`, activé par
/// défaut ; désactivable par `false`/`0`/`off` ou `GLM_DISABLE_TOOL_PRESELECT=1`).
pub const PRESELECT_KEY: &str = "agent.toolPreselect";

pub fn preselect_enabled(db: &glm_memory::Db) -> bool {
    let env_disabled = std::env::var("GLM_DISABLE_TOOL_PRESELECT")
        .ok()
        .is_some_and(|value| matches!(value.trim(), "1" | "true" | "yes"));
    if env_disabled {
        return false;
    }
    db.get_setting(PRESELECT_KEY)
        .ok()
        .flatten()
        .map(|value| {
            !matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "false" | "0" | "off"
            )
        })
        .unwrap_or(true)
}

/// Outils exposés au premier tour : le socle, ou tout le registre si le
/// routage est désactivé.
pub fn initial_names(registry: &[ToolSpec], routing: bool) -> BTreeSet<String> {
    if !routing {
        return registry
            .iter()
            .map(|spec| spec.definition.name.clone())
            .collect();
    }
    registry
        .iter()
        .filter(|spec| CORE_TOOLS.contains(&spec.definition.name.as_str()))
        .map(|spec| spec.definition.name.clone())
        .collect()
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| haystack.contains(needle))
}

fn code_intent(lower: &str, original: &str) -> bool {
    if original.contains("```")
        || contains_any(
            lower,
            &[
                "code",
                "coder",
                "fichier",
                "file",
                "bug",
                "test",
                "compile",
                "build",
                "refactor",
                "implemente",
                "implémente",
                "corrige",
                "corriger",
                "fix",
                "edit",
                "edite",
                "édite",
                "ecris",
                "écris",
                "write",
                "script",
                "terminal",
                "commande",
                "command",
                "shell",
                "git",
                "commit",
                "branche",
                "branch",
                "fonction",
                "function",
                "module",
                "classe",
                "class",
                "rust",
                "typescript",
                "javascript",
                "python",
                "react",
                "css",
                "html",
                "sql",
                "json",
                "yaml",
                "toml",
                "docker",
                "package",
                "dépendance",
                "dependency",
                "lint",
                "migration",
                "endpoint",
                "snippet",
                "patch",
                "debug",
                "erreur",
                "error",
                "stack",
                "exécute",
                "execute",
                "lance",
                "lancer",
                "run",
            ],
        )
    {
        return true;
    }
    let extensions = [
        ".rs", ".ts", ".tsx", ".js", ".jsx", ".py", ".go", ".java", ".c", ".cpp", ".h", ".json",
        ".toml", ".yaml", ".yml", ".md", ".sh", ".css", ".html", ".sql",
    ];
    extensions.iter().any(|extension| lower.contains(extension))
}

fn web_intent(lower: &str) -> bool {
    contains_any(
        lower,
        &[
            "web",
            "internet",
            "cherche",
            "recherche",
            "rechercher",
            "actualité",
            "actualite",
            "news",
            "url",
            "http://",
            "https://",
            "site",
            "lien",
            "link",
            "google",
            "météo",
            "meteo",
            "prix",
            "compare",
            "comparer",
            "documentation",
            "doc",
            "docs",
            "source",
            "sources",
            "veille",
            "article",
            "wiki",
        ],
    )
}

fn rag_intent(lower: &str) -> bool {
    contains_any(
        lower,
        &[
            "document",
            "documents",
            "pdf",
            "rag",
            "corpus",
            "connaissances",
            "pièce jointe",
            "piece jointe",
            "fichier joint",
            "mes notes",
            "résume",
            "resume",
            "synthèse",
            "synthese",
        ],
    )
}

fn consult_intent(lower: &str) -> bool {
    contains_any(
        lower,
        &[
            "avis",
            "consult",
            "consulte",
            "consulter",
            "expert",
            "rôle",
            "role",
            "dot",
            "dots",
            "architecture",
            "sécurité",
            "securite",
            "rédige",
            "redige",
            "formulation",
            "risque",
        ],
    )
}

/// Pré-sélection par intention : expose un socle minimal toujours utile, puis
/// les outils correspondant au type de demande, `search_tools` restant le
/// filet de sécurité pour découvrir le reste. Un socle complet est conservé
/// quand la pré-sélection est désactivée.
pub fn initial_names_for_query(
    registry: &[ToolSpec],
    routing: bool,
    preselect: bool,
    query: &str,
) -> BTreeSet<String> {
    if !routing || !preselect {
        return initial_names(registry, routing);
    }
    let available: BTreeSet<&str> = registry
        .iter()
        .map(|spec| spec.definition.name.as_str())
        .filter(|name| CORE_TOOLS.contains(name))
        .collect();
    let mut selected: BTreeSet<String> = BTreeSet::new();
    let mut add = |name: &str| {
        if available.contains(name) {
            selected.insert(name.to_string());
        }
    };
    for name in [
        "search_tools",
        "read_file",
        "list_directory",
        "grep_search",
        "save_memory",
    ] {
        add(name);
    }
    let lower = query.to_lowercase();
    // Une demande vide ou trop courte garde le socle minimal : le modèle peut
    // toujours appeler search_tools pour charger le reste.
    if code_intent(&lower, query) {
        for name in [
            "read_file_range",
            "edit_file",
            "write_file",
            "append_file",
            "run_command",
            "run_shell",
        ] {
            add(name);
        }
    }
    if web_intent(&lower) {
        for name in ["web_search", "web_fetch"] {
            add(name);
        }
    }
    if rag_intent(&lower) {
        add("rag_search");
    }
    if consult_intent(&lower) {
        add("consult_bot");
    }
    selected
}

/// Noms à ajouter après des appels `search_tools` réussis, via le moteur
/// d'embeddings configuré (avec repli local automatique).
pub async fn discovered_names_semantic(
    db: &Db,
    registry: &[ToolSpec],
    query: &str,
    limit: Option<u64>,
) -> Vec<String> {
    search_tools_semantic(db, registry, query, normalize_limit(limit))
        .await
        .into_iter()
        .map(|spec| spec.definition.name)
        .collect()
}

/// Variante asynchrone de `discovered_from_calls`.
pub async fn discovered_from_calls_semantic(
    db: &Db,
    registry: &[ToolSpec],
    calls: &[glm_llm::ToolCall],
) -> Vec<String> {
    let mut names = BTreeSet::new();
    for call in calls {
        if call.name != "search_tools" {
            continue;
        }
        let query = call
            .arguments
            .get("query")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if query.is_empty() {
            continue;
        }
        let limit = call.arguments.get("limit").and_then(Value::as_u64);
        for name in discovered_names_semantic(db, registry, query, limit).await {
            names.insert(name);
        }
    }
    names.into_iter().collect()
}

fn truncate_chars(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }
    value.chars().take(max).collect::<String>() + "…"
}

fn tool_schema(spec: &ToolSpec) -> String {
    match serde_json::to_string(&spec.definition.parameters) {
        Ok(value) => truncate_chars(&value, 2_500),
        Err(_) => "{}".to_string(),
    }
}

fn catalog(registry: &[ToolSpec]) -> String {
    let core = CORE_TOOLS.iter().copied().collect::<BTreeSet<_>>();
    let mut builtins = Vec::new();
    let mut skills = Vec::new();
    let mut mcp: BTreeMap<String, usize> = BTreeMap::new();
    let mut connections: BTreeMap<String, usize> = BTreeMap::new();
    let mut total = 0usize;
    for spec in registry {
        total += 1;
        let name = spec.definition.name.as_str();
        if core.contains(name) {
            continue;
        }
        if let Some(server_tool) = name.strip_prefix("mcp__") {
            let server = server_tool.split("__").next().unwrap_or("mcp");
            *mcp.entry(server.to_string()).or_default() += 1;
        } else if name.starts_with("skill__") {
            skills.push(name.to_string());
        } else if name.starts_with("connection_") {
            let connector = name
                .trim_start_matches("connection_")
                .split('_')
                .next()
                .unwrap_or(name);
            *connections.entry(connector.to_string()).or_default() += 1;
        } else if !name.starts_with("mcp__") {
            builtins.push(name.to_string());
        }
    }
    let mut out = format!(
        "Catalogue des outils ({} au total, dont {} dans le socle toujours exposé).\n",
        total,
        core.iter()
            .filter(|name| registry.iter().any(|spec| spec.definition.name == **name))
            .count()
    );
    if !builtins.is_empty() {
        out.push_str(&format!(
            "\nIntégrés hors socle : {}\n",
            builtins.join(", ")
        ));
    }
    if !skills.is_empty() {
        out.push_str(&format!(
            "\nCompétences ({}), chargeables par `skill__<id>` : {}\n",
            skills.len(),
            skills.join(", ")
        ));
    }
    if !mcp.is_empty() {
        out.push_str("\nServeurs MCP hors socle : ");
        out.push_str(
            &mcp.iter()
                .map(|(server, count)| format!("{server} ({count})"))
                .collect::<Vec<_>>()
                .join(", "),
        );
        out.push('\n');
    }
    if !connections.is_empty() {
        out.push_str("\nConnecteurs : ");
        out.push_str(
            &connections
                .iter()
                .map(|(connector, count)| format!("{connector} ({count})"))
                .collect::<Vec<_>>()
                .join(", "),
        );
        out.push('\n');
    }
    out.push_str(
        "\nUtilise `search_tools` avec des mots-clés ou un nom exact pour charger un outil, \
         puis appelle-le au tour suivant. Une requête vide affiche ce catalogue.\n",
    );
    out
}

fn format_search_result(query: &str, matches: Vec<ToolSpec>) -> String {
    if matches.is_empty() {
        return format!(
            "Aucun outil ne correspond à « {query} ». Essaie un mot-clé plus large \
             (ex. browser, navigateur, image, ocr, memory, gmail, skill, mission) \
             ou une requête vide pour afficher le catalogue."
        );
    }
    let core = CORE_TOOLS.iter().copied().collect::<BTreeSet<_>>();
    let mut out = format!(
        "Outils trouvés pour « {query} » ({}) — recherche hybride BM25 + embeddings. \
         Ceux qui ne sont pas déjà dans le socle sont ajoutés aux tours suivants :\n",
        matches.len()
    );
    for spec in &matches {
        let name = spec.definition.name.as_str();
        let core_label = if core.contains(name) {
            " (déjà dans le socle)"
        } else {
            ""
        };
        out.push_str(&format!(
            "\n- `{name}`{core_label} — {}\n",
            truncate_chars(&spec.definition.description, 400)
        ));
        if !core.contains(name) {
            out.push_str(&format!("  Schéma JSON : {}\n", tool_schema(spec)));
        }
    }
    while out.chars().count() > 18_000 {
        out.pop();
    }
    out
}

/// Exécution synchrone de `search_tools` (embedding local déterministe).
#[cfg(test)]
pub fn search_result(registry: &[ToolSpec], arguments: &Value) -> String {
    let query = arguments
        .get("query")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let limit = normalize_limit(arguments.get("limit").and_then(Value::as_u64));
    if query.is_empty() {
        return catalog(registry);
    }
    let matches = search_tools(registry, query, limit);
    format_search_result(query, matches)
}

/// Exécution asynchrone de `search_tools` avec le moteur d'embeddings
/// configuré (`nomic-embed-text`/Ollama ou provider OpenAI-compatible).
pub async fn search_result_semantic(db: &Db, registry: &[ToolSpec], arguments: &Value) -> String {
    let query = arguments
        .get("query")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let limit = normalize_limit(arguments.get("limit").and_then(Value::as_u64));
    if query.is_empty() {
        return catalog(registry);
    }
    let matches = search_tools_semantic(db, registry, query, limit).await;
    format_search_result(query, matches)
}

/// Résumé de diagnostic pour les journaux.
pub fn selection_summary(names: &BTreeSet<String>) -> String {
    let mut groups: BTreeMap<&str, usize> = BTreeMap::new();
    for name in names {
        let group = if name.starts_with("mcp__") {
            "mcp"
        } else if name.starts_with("skill__") {
            "skill"
        } else if name.starts_with("connection_") {
            "connection"
        } else {
            "builtin"
        };
        *groups.entry(group).or_default() += 1;
    }
    groups
        .into_iter()
        .map(|(group, count)| format!("{group}={count}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn tool(name: &str, description: &str) -> ToolSpec {
        ToolSpec {
            definition: glm_llm::ToolDefinition {
                name: name.into(),
                description: description.into(),
                parameters: serde_json::json!({ "type": "object", "properties": {} }),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        }
    }

    fn mcp_tool(server: &str, name: &str, description: &str) -> ToolSpec {
        ToolSpec {
            definition: glm_llm::ToolDefinition {
                name: format!("mcp__{server}__{name}"),
                description: description.into(),
                parameters: serde_json::json!({ "type": "object", "properties": {} }),
            },
            requires_approval: false,
            mcp: Some((server.into(), name.into())),
            connection: None,
        }
    }

    fn names(registry: &[ToolSpec], query: &str, limit: usize) -> BTreeSet<String> {
        search_tools(registry, query, limit)
            .into_iter()
            .map(|spec| spec.definition.name)
            .collect()
    }

    fn registry() -> Vec<ToolSpec> {
        vec![
            tool("search_tools", "Recherche les outils"),
            tool("spawn_subagent", "Lance un sous-agent"),
            tool("consult_bot", "Consulte un rôle expert"),
            tool("save_memory", "Enregistre une mémoire"),
            tool("wait_subagent", "Attend un sous-agent"),
            tool("run_mission", "Lance une mission"),
            tool("browser_navigate", "Navigateur Playwright"),
            tool("generate_image", "Génère une image"),
            tool("ocr", "OCR image"),
            tool("screenshot", "Capture d'écran Computer Use"),
            mcp_tool("memory", "search", "Recherche dans la mémoire MCP"),
            mcp_tool("git", "status", "Statut Git"),
            tool("skill__sql", "Compétence SQL : optimisation de requêtes"),
            tool(
                "connection_gmail_search",
                "Connecteur Gmail : recherche de messages",
            ),
        ]
    }

    #[test]
    fn core_never_hides_critical_capabilities() {
        let state = crate::state::AppState::new(glm_memory::Db::open_in_memory().expect("db"));
        let registry = crate::tools::definitions(&state);
        let initial = initial_names(&registry, true);
        for name in [
            "search_tools",
            "read_file",
            "read_file_range",
            "list_directory",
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
            "consult_bot",
        ] {
            assert!(initial.contains(name), "outil critique masqué : {name}");
        }
        assert!(!initial.contains("spawn_subagent"));
        assert!(!initial.contains("run_mission"));
        assert_eq!(CORE_TOOLS.len(), 15);
    }

    #[test]
    fn search_finds_every_tool_by_exact_name() {
        let registry = registry();
        for spec in &registry {
            let found = names(&registry, &spec.definition.name, 1);
            assert!(
                found.contains(&spec.definition.name),
                "introuvable par nom exact : {}",
                spec.definition.name
            );
        }
    }

    #[test]
    fn search_finds_categories_without_hiding_core() {
        let registry = registry();
        assert!(names(&registry, "gmail", 4).contains("connection_gmail_search"));
        assert!(names(&registry, "mémoire", 8).contains("mcp__memory__search"));
        assert!(names(&registry, "navigateur", 4).contains("browser_navigate"));
        assert!(names(&registry, "image", 4).contains("generate_image"));
        assert!(names(&registry, "ocr", 4).contains("ocr"));
        assert!(names(&registry, "sous-agent", 4).contains("spawn_subagent"));
        assert!(names(&registry, "skill", 8).contains("skill__sql"));
    }

    #[test]
    fn hybrid_search_uses_synonyms_and_embeddings() {
        let registry = registry();
        assert!(names(&registry, "browser", 4).contains("browser_navigate"));
        // « imag » n'est ni un mot complet ni un synonyme du corpus : seul le
        // classement vectoriel (trigrammes de l'embedding local) le retrouve.
        let fuzzy = vec![
            tool(
                "generate_image",
                "Génère une image à partir d'une description",
            ),
            tool("lire_pdf", "Extrait le texte d'un document PDF"),
        ];
        let found = names(&fuzzy, "imag", 1);
        assert!(found.contains("generate_image"), "{found:?}");
    }

    #[test]
    fn external_embeddings_drive_hybrid_ranking() {
        let registry = vec![
            tool("alpha", "description sans rapport avec la requête"),
            tool("beta", "description sans rapport avec la requête"),
        ];
        let query_vector = [1.0f32, 0.0];
        let document_vectors = vec![vec![0.0f32, 1.0], vec![1.0f32, 0.0]];
        let found = search_tools_internal(
            &registry,
            "terme introuvable",
            2,
            Some((&query_vector, &document_vectors)),
        );
        assert_eq!(found[0].definition.name, "beta");
    }

    #[tokio::test]
    async fn semantic_search_uses_configured_embeddings_or_falls_back_locally() {
        let db = Db::open_in_memory().expect("db");
        db.set_setting("documents.embedProvider", "local")
            .expect("setting");
        let registry = vec![
            tool(
                "generate_image",
                "Génère une image à partir d'une description",
            ),
            tool("lire_pdf", "Extrait le texte d'un document PDF"),
        ];
        let found = search_tools_semantic(&db, &registry, "image", 1).await;
        assert_eq!(found[0].definition.name, "generate_image");
        let text = search_result_semantic(
            &db,
            &registry,
            &serde_json::json!({ "query": "image", "limit": 1 }),
        )
        .await;
        assert!(text.contains("recherche hybride BM25 + embeddings"));
        assert!(text.contains("generate_image"));
    }

    #[tokio::test]
    #[ignore = "nécessite Ollama avec nomic-embed-text installé"]
    async fn live_semantic_routing_uses_nomic_embed_text() {
        let state = crate::state::AppState::new(Db::open_in_memory().expect("db"));
        state
            .db
            .set_setting("documents.embedProvider", "ollama")
            .expect("provider");
        state
            .db
            .set_setting("documents.embedModel", "nomic-embed-text")
            .expect("modèle");
        let registry = crate::tools::definitions(&state);
        let found = search_tools_semantic(
            &state.db,
            &registry,
            "take a picture of what is currently displayed on my desktop",
            8,
        )
        .await;
        let names: Vec<&str> = found
            .iter()
            .map(|spec| spec.definition.name.as_str())
            .collect();
        assert!(
            names
                .iter()
                .any(|name| matches!(*name, "screenshot" | "browser_screenshot")),
            "outils trouvés : {names:?}"
        );
    }

    #[test]
    fn routing_can_be_disabled_to_expose_everything() {
        let registry = registry();
        let initial = initial_names(&registry, true);
        assert!(!initial.contains("ocr"));
        assert!(!initial.contains("connection_gmail_search"));
        let all = initial_names(&registry, false);
        assert_eq!(all.len(), registry.len());
        assert!(all.contains("ocr"));
    }

    #[test]
    fn catalog_lists_non_core_tools_and_search_result_limits() {
        let registry = registry();
        let text = search_result(&registry, &serde_json::json!({}));
        assert!(text.contains("gmail"));
        assert!(text.contains("Compétences"));
        assert!(text.contains("MCP"));
        let found = search_result(
            &registry,
            &serde_json::json!({ "query": "navigateur", "limit": 1 }),
        );
        assert!(found.contains("browser_navigate"));
    }

    #[test]
    fn intent_preselect_exposes_code_web_rag_or_consult_subset_with_fallback() {
        let state = crate::state::AppState::new(glm_memory::Db::open_in_memory().expect("db"));
        let registry = crate::tools::definitions(&state);
        let code = initial_names_for_query(
            &registry,
            true,
            true,
            "Corrige le bug dans src/lib.rs et lance les tests",
        );
        assert!(code.contains("edit_file"));
        assert!(code.contains("run_command"));
        assert!(code.contains("search_tools"));
        assert!(!code.contains("web_search"));
        assert!(code.len() < initial_names(&registry, true).len());

        let web = initial_names_for_query(
            &registry,
            true,
            true,
            "Cherche sur internet la météo de demain",
        );
        assert!(web.contains("web_search"));
        assert!(web.contains("web_fetch"));
        assert!(!web.contains("edit_file"));

        let docs = initial_names_for_query(
            &registry,
            true,
            true,
            "Résume ce document PDF de mon corpus",
        );
        assert!(docs.contains("rag_search"));

        let consult = initial_names_for_query(&registry, true, true, "Demande un avis expert");
        assert!(consult.contains("consult_bot"));

        let greeting = initial_names_for_query(&registry, true, true, "Bonjour, comment vas-tu ?");
        assert!(greeting.contains("search_tools"));
        assert!(!greeting.contains("run_command"));
        assert!(!greeting.contains("edit_file"));

        // Désactivation : retour au socle complet des 15 outils cœur.
        let full = initial_names_for_query(&registry, true, false, "Bonjour");
        assert_eq!(full, initial_names(&registry, true));
    }
}
