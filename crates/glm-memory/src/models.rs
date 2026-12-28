//! Types du domaine de persistance.

use super::*;

#[derive(Debug, thiserror::Error)]
pub enum MemoryError {
    #[error("base de données : {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("session inconnue : {0}")]
    SessionNotFound(String),
    #[error("message inconnu : {0}")]
    MessageNotFound(String),
    #[error("bot inconnu : {0}")]
    BotNotFound(String),
    #[error("mémoire inconnue : {0}")]
    MemoryNotFound(String),
    #[error("provider inconnu : {0}")]
    ProviderNotFound(String),
    #[error("accès concurrent à la base : {0}")]
    Poisoned(String),
    #[error("entrée invalide : {0}")]
    Invalid(String),
}

/// Session de conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub title: String,
    pub model: Option<String>,
    pub bot_id: String,
    pub created_at: i64,
    pub updated_at: i64,
    /// Date d'épinglage (affichée en tête de la barre latérale).
    pub pinned_at: Option<i64>,
    /// Date d'archivage (masquée de la liste active, recherche conservée).
    pub archived_at: Option<i64>,
}

/// Dossier local surveillé pour l'indexation automatique des documents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchedFolder {
    pub id: String,
    pub path: String,
    pub enabled: bool,
    pub created_at: i64,
    pub last_scan_at: Option<i64>,
    pub last_added: u32,
    pub last_updated: u32,
    pub last_removed: u32,
    pub last_failed: u32,
    pub last_error: Option<String>,
}

/// Compétence injectée dans un message (instantané au moment de l'envoi).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageSkill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub content: String,
    pub score: f64,
}

/// Message persisté.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub session_id: String,
    pub role: String,
    pub content: String,
    pub reasoning: Option<String>,
    pub model: Option<String>,
    pub tokens_in: Option<u32>,
    pub tokens_out: Option<u32>,
    pub provider_id: Option<String>,
    pub cost_usd: Option<f64>,
    pub created_at: i64,
    pub seq: i64,
    #[serde(default)]
    pub skills: Vec<MessageSkill>,
}

/// Message à insérer.
#[derive(Debug, Clone)]
pub struct NewMessage<'a> {
    pub session_id: &'a str,
    pub role: &'a str,
    pub content: &'a str,
    pub reasoning: Option<&'a str>,
    pub model: Option<&'a str>,
}

/// Bot compagnon (Dot) : persona, avatar déterministe et permissions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bot {
    pub id: String,
    pub name: String,
    pub persona: String,
    pub avatar_seed: String,
    pub avatar_palette: Option<String>,
    pub model: Option<String>,
    pub provider_id: Option<String>,
    pub tools: Vec<String>,
    pub skills: Vec<String>,
    pub memory_scope: String,
    pub memory_enabled: bool,
    pub temperature: Option<f64>,
    pub max_tokens: Option<u32>,
    pub top_p: Option<f64>,
    pub voice_id: Option<String>,
    pub status: String,
    pub is_preset: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Charge utile complète de création/mise à jour d'un bot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BotInput {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    pub persona: String,
    #[serde(default)]
    pub avatar_seed: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub provider_id: Option<String>,
    #[serde(default)]
    pub tools: Vec<String>,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default = "default_true")]
    pub memory_enabled: bool,
    #[serde(default)]
    pub temperature: Option<f64>,
    #[serde(default)]
    pub max_tokens: Option<u32>,
    #[serde(default)]
    pub top_p: Option<f64>,
    #[serde(default)]
    pub voice_id: Option<String>,
}

fn default_true() -> bool {
    true
}

/// Statistiques agrégées d'un bot (messages, tokens, coût, dernière activité).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BotStats {
    pub bot_id: String,
    pub messages: i64,
    pub tokens_in: i64,
    pub tokens_out: i64,
    pub cost_usd: f64,
    pub last_used_at: Option<i64>,
    pub providers: Vec<String>,
}

/// Fait mémorisé par l'utilisateur (mémoire sémantique).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryItem {
    pub id: String,
    pub content: String,
    pub scope: String,
    pub bot_id: Option<String>,
    pub session_id: Option<String>,
    pub pinned: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Mémoire persistante de l'utilisateur (conversations), distincte des Dots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserMemory {
    pub id: String,
    pub content: String,
    pub category: String,
    pub importance: i64,
    pub pinned: bool,
    pub source: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub last_used_at: Option<i64>,
}

/// Souvenir utilisateur accompagné de son vecteur d'embedding stocké.
#[derive(Debug, Clone)]
pub struct UserMemoryVector {
    pub memory: UserMemory,
    pub embedding: Vec<f32>,
    pub embed_model: String,
}

/// État non secret d'un connecteur applicatif.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionRecord {
    pub id: String,
    pub enabled: bool,
    pub send_allowed: bool,
    pub config: String,
    pub state: String,
    pub message: Option<String>,
    pub error_code: Option<String>,
    pub retry_count: i64,
    pub next_retry_at: Option<i64>,
    pub last_sync: Option<i64>,
    pub last_sync_items: i64,
    pub last_test: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionLog {
    pub id: String,
    pub connection_id: String,
    pub level: String,
    pub message: String,
    pub items: i64,
    pub kind: String,
    pub created_at: i64,
}

/// Conversation accumulée par connecteur (Telegram, messageries…).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionConversation {
    pub connection_id: String,
    pub external_id: String,
    pub title: String,
    pub last_sender: Option<String>,
    pub last_message: String,
    pub last_message_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionEvent {
    pub id: String,
    pub connection_id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub created_at: i64,
}

/// Serveur MCP configuré (stdio).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServer {
    pub id: String,
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: std::collections::BTreeMap<String, String>,
    pub transport: String,
    pub enabled: bool,
    pub created_at: i64,
}

/// Pièce jointe ingérée (texte extrait + découpage RAG).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: String,
    pub session_id: String,
    pub name: String,
    pub path: String,
    pub kind: String,
    pub size: u64,
    pub chars: u64,
    pub created_at: i64,
}

/// Extrait de pièce jointe trouvé par recherche plein texte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChunkHit {
    pub attachment_id: String,
    pub name: String,
    pub content: String,
}

/// Point de restauration Git créé avant une modification de l'agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentCheckpoint {
    pub id: String,
    pub session_id: String,
    pub message_id: String,
    pub repo: String,
    pub commit_sha: String,
    pub created_at: i64,
    pub rolled_back: bool,
}

/// Profil d'agent personnalisé (CLI quelconque).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomAgent {
    pub id: String,
    pub name: String,
    pub avatar_seed: String,
    pub detection_command: String,
    pub command_template: String,
    pub output_format: String,
    pub env: String,
    pub doc_url: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Exécution d'un agent de code sur un worktree isolé.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentRun {
    pub id: String,
    pub repo: String,
    pub agent: String,
    pub task: String,
    pub worktree: String,
    pub branch: String,
    pub mode: String,
    pub status: String,
    pub exit_code: Option<i32>,
    pub output: String,
    pub diff: String,
    pub files_changed: u32,
    pub insertions: u32,
    pub deletions: u32,
    /// Fournisseur effectif du run (identifiant interne, optionnel).
    pub provider_id: Option<String>,
    /// Nom lisible du fournisseur effectif du run.
    pub provider_name: Option<String>,
    /// Modèle effectif du run, s'il a été imposé.
    pub model: Option<String>,
    /// Coût estimé du run en USD (0 si inconnu).
    pub cost_usd: f64,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Tâche d'une mission de flotte planifiée (graphe DAG).
/// Tâche produite par un replan adaptatif (sous-DAG des tâches restantes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetReplanTask {
    pub task_id: String,
    pub agent_id: String,
    pub prompt: String,
    #[serde(default)]
    pub depends_on: Vec<String>,
}

/// Historique persistant d'un replan de mission (un seul par mission).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetReplan {
    pub id: String,
    pub run_id: String,
    pub failed_task_id: String,
    pub error: String,
    pub tasks: Vec<FleetReplanTask>,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetTask {
    /// Identifiant de la mission de flotte (regroupe les tâches).
    pub run_id: String,
    pub task_id: String,
    pub agent_id: String,
    pub status: String,
    pub depends_on: Vec<String>,
    pub prompt: String,
    pub result_summary: String,
    pub diff: String,
    pub files_scope: Vec<String>,
    pub acceptance: String,
    pub agent_run_id: Option<String>,
    pub position: i64,
    pub repo: String,
    pub mode: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Exécution persistée d'un sous-agent (survit au redémarrage).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubagentRun {
    pub id: String,
    pub parent_session_id: String,
    pub task: String,
    pub worktree: String,
    pub branch: String,
    pub template_id: Option<String>,
    pub template_name: Option<String>,
    pub template_icon: Option<String>,
    pub profile_id: Option<String>,
    pub profile_name: Option<String>,
    pub status: String,
    pub output: String,
    pub reasoning: String,
    pub logs: String,
    pub report: String,
    pub diff: String,
    pub files_changed: u32,
    pub insertions: u32,
    pub deletions: u32,
    pub budget_used: u32,
    pub budget_total: u32,
    pub budget_exhausted: bool,
    pub tokens_in: u32,
    pub tokens_out: u32,
    pub cost_usd: f64,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
}

/// Entrée d'insertion d'une tâche de flotte.
#[derive(Debug, Clone)]
pub struct FleetTaskInput {
    pub run_id: String,
    pub task_id: String,
    pub agent_id: String,
    pub prompt: String,
    pub depends_on: Vec<String>,
    pub files_scope: Vec<String>,
    pub acceptance: String,
    pub repo: String,
    pub mode: String,
    pub position: i64,
}

/// Provider configuré (local ou cloud). La clé vit dans Secret Service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub base_url: String,
    pub enabled: bool,
    pub is_builtin: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Appel d'outil exécuté pendant une génération.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCallRecord {
    pub id: String,
    pub message_id: String,
    pub name: String,
    pub arguments: String,
    pub result: String,
    pub status: String,
    pub duration_ms: Option<u64>,
    pub auto_approved: bool,
    pub security: Option<String>,
    pub error_class: Option<String>,
    pub injection_severity: Option<u8>,
    pub injection_excerpt: Option<String>,
    pub created_at: i64,
}

/// Événement du journal d'audit (catalogue, approbations, etc.).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEvent {
    pub id: String,
    pub category: String,
    pub action: String,
    pub detail: String,
    pub created_at: i64,
    #[serde(default)]
    pub prev_hash: String,
    #[serde(default)]
    pub hash: String,
}

/// Résultat de vérification de la chaîne d'audit scellée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditChainReport {
    pub ok: bool,
    pub events: usize,
    pub broken_at: Option<String>,
    pub message: String,
}

/// Appel d'outil récent enrichi du titre de session pour le journal d'audit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditToolCall {
    pub id: String,
    pub session_id: String,
    pub session_title: String,
    pub name: String,
    pub arguments: String,
    pub result: String,
    pub status: String,
    pub duration_ms: Option<u64>,
    pub auto_approved: bool,
    pub security: Option<String>,
    pub error_class: Option<String>,
    pub injection_severity: Option<u8>,
    pub created_at: i64,
}

/// Approbation persistante « Toujours autoriser » d'un outil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolApprovalRecord {
    pub tool_name: String,
    pub scope: String,
    pub created_at: i64,
    pub times_used: i64,
    pub last_used_at: Option<i64>,
}

/// Document de la bibliothèque RAG (fichier indexé).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub id: String,
    pub name: String,
    pub path: String,
    pub kind: String,
    pub size: u64,
    pub chars: u64,
    pub pages: Option<u32>,
    pub title: Option<String>,
    pub status: String,
    pub error: Option<String>,
    pub chunk_count: u64,
    pub embed_model: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub indexed_at: Option<i64>,
    /// URL d'origine pour une page web capturée dans la bibliothèque.
    #[serde(default)]
    pub source_url: Option<String>,
    /// Collections/étiquettes du document (table `document_tags`).
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Normalise des étiquettes de collection de documents (minuscules, 8 max,
/// 32 caractères max, sans doublon ni valeur vide).
pub fn normalize_document_tags(raw: &[String]) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for value in raw {
        let normalized: String = value
            .trim()
            .to_lowercase()
            .chars()
            .take(32)
            .collect::<String>()
            .trim()
            .to_string();
        if normalized.is_empty() || tags.contains(&normalized) {
            continue;
        }
        tags.push(normalized);
        if tags.len() >= 8 {
            break;
        }
    }
    tags
}

/// Mission planifiée (exécution différée d'un plan validé).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledMissionRecord {
    pub id: String,
    pub goal: String,
    pub repo: String,
    pub acceptance: String,
    pub verify_command: Option<String>,
    pub budget_usd: Option<f64>,
    pub plan_json: String,
    pub critique_json: Option<String>,
    pub run_at: i64,
    pub status: String,
    pub mission_id: Option<String>,
    pub error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Extrait prêt à être inséré (vecteur déjà calculé ou absent).
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentChunkDraft {
    pub content: String,
    pub section: Option<String>,
    pub page: Option<u32>,
    pub chars: u64,
    pub content_hash: String,
    pub embedding: Option<Vec<f32>>,
    pub embed_model: Option<String>,
}

/// Ligne brute de la recherche plein texte sur les extraits.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentChunkRow {
    pub chunk_id: String,
    pub document_id: String,
    pub name: String,
    pub path: String,
    pub seq: i64,
    pub content: String,
    pub section: Option<String>,
    pub page: Option<u32>,
    pub bm25: f32,
}

/// Extrait vectorisé chargé pour le calcul du cosinus en Rust.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentVectorRow {
    pub chunk_id: String,
    pub document_id: String,
    pub name: String,
    pub path: String,
    pub seq: i64,
    pub content: String,
    pub section: Option<String>,
    pub page: Option<u32>,
    pub embedding: Vec<f32>,
    pub embed_model: String,
}

/// Résultat de recherche hybride avec sa source de citation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentHit {
    pub chunk_id: String,
    pub document_id: String,
    pub name: String,
    pub path: String,
    pub seq: i64,
    pub content: String,
    pub section: Option<String>,
    pub page: Option<u32>,
    pub score: f32,
    pub cosine: Option<f32>,
    /// `hybride`, `plein-texte` ou `vecteur`.
    pub origin: String,
}

/// Source documentaire utilisée par l'auto-RAG pour une réponse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RagSource {
    pub document_id: String,
    pub name: String,
    pub path: String,
    pub chunk_id: String,
    pub seq: i64,
    pub page: Option<u32>,
    pub section: Option<String>,
    pub score: f64,
}

/// Source RAG associée à l'identifiant du message assistant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageRagSource {
    pub message_id: String,
    #[serde(flatten)]
    pub source: RagSource,
}

/// Statistiques du corpus, comparées au quota configuré.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentStats {
    pub documents: u64,
    pub chunks: u64,
    pub embedded_chunks: u64,
    pub corpus_bytes: u64,
    pub quota_bytes: u64,
    pub database_bytes: u64,
}

/// Image de la galerie locale (le PNG reste sur disque, la base ne garde que
/// les métadonnées utiles au filtrage et à l'affichage).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GalleryImage {
    pub id: String,
    pub path: String,
    pub prompt: String,
    pub provider: String,
    pub model: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    pub favorite: bool,
    pub created_at: i64,
    pub preset_id: Option<String>,
    pub platform: Option<String>,
    pub prompt_used: Option<String>,
    pub source_image_id: Option<String>,
    pub group_id: Option<String>,
}

/// Job de déclinaison multi-réseaux (file en arrière-plan).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageJob {
    pub id: String,
    pub kind: String,
    pub status: String,
    pub source_image_id: Option<String>,
    pub prompt: String,
    pub group_id: String,
    pub total: u32,
    pub completed: u32,
    pub error: Option<String>,
    pub chat_provider_id: Option<String>,
    pub chat_model: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub finished_at: Option<i64>,
}

/// Élément d'un job de déclinaison (un preset cible).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageJobItem {
    pub id: String,
    pub job_id: String,
    pub preset_id: String,
    pub platform: String,
    pub strategy: String,
    pub width: u32,
    pub height: u32,
    pub anchor: String,
    pub prompt_used: Option<String>,
    pub status: String,
    pub image_id: Option<String>,
    pub error: Option<String>,
    pub position: u32,
    pub created_at: i64,
    pub updated_at: i64,
    pub finished_at: Option<i64>,
}

/// Entrée de création d'un élément de job (sans identifiants générés).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewImageJobItem {
    pub preset_id: String,
    pub platform: String,
    pub strategy: String,
    pub width: u32,
    pub height: u32,
    pub anchor: String,
}

/// Profil de sous-agent : modèle, prompt système et sous-ensemble d'outils.
///
/// Distinct des agents CLI de la flotte : un profil ne lance aucun binaire, il
/// configure la boucle LLM interne (`subagents.rs`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubagentProfile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub avatar_seed: String,
    /// `None` = hériter du provider/modèle actif.
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub system_prompt: String,
    pub tools: Vec<String>,
    pub max_iterations: u32,
    pub temperature: Option<f64>,
    pub active: bool,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Charge utile de création/mise à jour d'un profil de sous-agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubagentProfileInput {
    pub id: Option<String>,
    pub name: String,
    pub description: String,
    pub avatar_seed: String,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub system_prompt: String,
    pub tools: Vec<String>,
    pub max_iterations: u32,
    pub temperature: Option<f64>,
    pub active: bool,
    pub sort_order: i64,
}

/// Rôle / template de sous-agent spécialisé (v2.6.0).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubagentTemplate {
    pub id: String,
    pub name: String,
    pub description: String,
    pub system_prompt: String,
    pub tools: Vec<String>,
    pub max_iterations: u32,
    pub default_model: Option<String>,
    pub icon: String,
    pub is_preset: bool,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Charge utile de création/mise à jour d'un template de sous-agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubagentTemplateInput {
    pub id: Option<String>,
    pub name: String,
    pub description: String,
    pub system_prompt: String,
    pub tools: Vec<String>,
    pub max_iterations: u32,
    pub default_model: Option<String>,
    pub icon: String,
    pub sort_order: i64,
}

/// Bornes du parallélisme des sous-agents (1 à 8 simultanés).
pub const SUBAGENT_PARALLEL_MIN: u32 = 1;
pub const SUBAGENT_PARALLEL_MAX: u32 = 8;
pub const SUBAGENT_PARALLEL_DEFAULT: u32 = 4;
/// Réglage SQLite du parallélisme maximal des sous-agents.
pub const SUBAGENT_PARALLEL_KEY: &str = "subagents.maxParallel";

/// Prompt réutilisable de la bibliothèque.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prompt {
    pub id: String,
    pub title: String,
    pub content: String,
    pub tags: Vec<String>,
    pub category: String,
    pub favorite: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Charge utile de création/mise à jour d'un prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptInput {
    pub id: Option<String>,
    pub title: String,
    pub content: String,
    pub tags: Vec<String>,
    pub category: String,
    pub favorite: bool,
}

fn default_action_kind() -> String {
    "prompt".to_string()
}

/// Automatisation planifiée (cron, intervalle, connecteur, fichier, mission ou webhook).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Automation {
    pub id: String,
    pub name: String,
    pub description: String,
    pub prompt: String,
    pub profile_id: Option<String>,
    /// `cron`, `interval`, `connector`, `file`, `mission` ou `webhook`.
    pub trigger_kind: String,
    pub trigger_config: serde_json::Value,
    pub enabled: bool,
    pub cursor: Option<String>,
    pub next_run_at: Option<i64>,
    pub last_run_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    /// `prompt` (exécution LLM) ou `mission` (lancement d'une mission interne).
    #[serde(default = "default_action_kind")]
    pub action_kind: String,
    #[serde(default)]
    pub action_config: serde_json::Value,
}

/// Charge utile de création/mise à jour d'une automatisation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationInput {
    pub id: Option<String>,
    pub name: String,
    pub description: String,
    pub prompt: String,
    pub profile_id: Option<String>,
    pub trigger_kind: String,
    pub trigger_config: serde_json::Value,
    pub enabled: bool,
    /// Prochaine exécution calculée par l'appelant (cron/intervalle).
    #[serde(default)]
    pub next_run_at: Option<i64>,
    #[serde(default = "default_action_kind")]
    pub action_kind: String,
    #[serde(default)]
    pub action_config: serde_json::Value,
}

/// Exécution d'une automatisation (historique).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationRun {
    pub id: String,
    pub automation_id: String,
    pub automation_name: String,
    /// Origine : `manual`, `schedule`, `connector` ou `file`.
    pub trigger: String,
    /// `queued`, `running`, `done`, `failed` ou `stopped`.
    pub status: String,
    pub summary: String,
    pub error: Option<String>,
    pub started_at: Option<i64>,
    pub ended_at: Option<i64>,
    pub duration_ms: Option<i64>,
    pub created_at: i64,
}

/// Entrée de la file d'attente persistée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationQueueItem {
    pub id: String,
    pub automation_id: String,
    pub trigger: String,
    pub scheduled_for: i64,
    pub created_at: i64,
}

/// Limite de longueur du prompt système d'un profil (caractères).
pub const SUBAGENT_PROMPT_MAX_CHARS: usize = 8_000;
/// Bornes du budget d'itérations d'un profil.
pub const SUBAGENT_ITERATIONS_MIN: u32 = 1;
pub const SUBAGENT_ITERATIONS_MAX: u32 = 50;
/// Longueur maximale du prompt d'une automatisation.
pub const AUTOMATION_PROMPT_MAX_CHARS: usize = 8_000;
/// Longueur maximale du contenu d'un prompt de bibliothèque.
pub const PROMPT_CONTENT_MAX_CHARS: usize = 20_000;
