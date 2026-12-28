//! État partagé de l'application.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use glm_llm::ollama::{OllamaClient, DEFAULT_BASE_URL};
use glm_llm::provider::ModelInfo;
use glm_memory::{Db, RagSource, UserMemory};
use tauri::AppHandle;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::automations::AutomationManager;
use crate::background::BackgroundManager;
use crate::compare::CompareManager;
use crate::connections::ConnectionManager;
use crate::conversation::VoiceEngine;
use crate::fleet::FleetManager;
use crate::mcp::McpManager;
use crate::mission_runtime::MissionManager;
use crate::server::ServerManager;
use crate::subagents::SubagentManager;
use crate::terminal::TerminalManager;

/// Approbation en attente d'une réponse de l'utilisateur. Une demande
/// groupée couvre plusieurs outils avec un seul `sender` partagé.
pub struct PendingApproval {
    #[allow(dead_code)]
    pub tool_name: String,
    pub tool_names: Vec<String>,
    pub sender: oneshot::Sender<bool>,
    pub session_id: String,
    /// Dossier de travail éligible à une approbation « modifications du
    /// dossier pour cette session » (uniquement pour les écritures sûres).
    pub workspace_root: Option<String>,
}

/// Rapport final d'un sous-agent à injecter comme observation outillée dans
/// la boucle du parent.
#[derive(Debug, Clone)]
pub struct SubagentReport {
    pub id: String,
    pub task: String,
    pub report: String,
}

/// Approbation de portée « session », perdue au redémarrage.
#[derive(Debug, Clone)]
pub struct SessionApproval {
    pub created_at: i64,
    pub times_used: i64,
    pub last_used_at: Option<i64>,
}

/// Entrée du cache de lecture : (mtime en ns, taille, contenu texte).
pub type FileReadCacheEntry = (i128, u64, String);

/// Provider construit mis en cache avec l'empreinte de sa configuration.
pub struct CachedProvider {
    pub fingerprint: u64,
    pub provider: Arc<dyn glm_llm::provider::Provider>,
}

/// Cache de résultat d'outil : (empreinte, texte, date d'insertion).
pub type ToolResultCacheEntry = (u64, String, Instant);

/// Cache du prompt système statique : (empreinte, texte).
pub type StaticPromptCacheEntry = (u64, Arc<String>);

/// Cache court de la liste des modèles d'un provider : (empreinte, date, modèles).
pub type ModelCacheEntry = (u64, Instant, Vec<ModelInfo>);

/// Cache du registre d'outils : (empreinte, spécifications).
pub type ToolDefinitionsCacheEntry = (u64, Arc<Vec<crate::tools::ToolSpec>>);

/// Compteurs cumulés des caches locaux (depuis le démarrage de l'application).
#[derive(Default)]
pub struct CacheCounters {
    pub provider_hits: AtomicU64,
    pub provider_misses: AtomicU64,
    pub prompt_hits: AtomicU64,
    pub prompt_misses: AtomicU64,
    pub tool_registry_hits: AtomicU64,
    pub tool_registry_misses: AtomicU64,
    pub tool_result_hits: AtomicU64,
    pub tool_result_misses: AtomicU64,
    pub summary_hits: AtomicU64,
    pub summary_misses: AtomicU64,
    pub query_cache_hits: AtomicU64,
    pub query_cache_misses: AtomicU64,
}

impl CacheCounters {
    pub fn inc(counter: &AtomicU64) {
        counter.fetch_add(1, Ordering::Relaxed);
    }
}

/// Entrée du cache de résultats de requête (mémoire, RAG) avec expiration.
pub struct QueryCacheEntry<T> {
    pub inserted: Instant,
    pub value: T,
}

pub type RecallCache = HashMap<String, QueryCacheEntry<Vec<UserMemory>>>;
pub type RagCache = HashMap<String, QueryCacheEntry<(String, Vec<RagSource>)>>;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub ollama: Arc<OllamaClient>,
    /// Générations en cours, indexées par identifiant de session.
    pub generations: Arc<Mutex<HashMap<String, CancellationToken>>>,
    /// Connexions MCP actives.
    pub mcp: Arc<McpManager>,
    /// Exécutions d'agents en cours.
    pub fleet: Arc<FleetManager>,
    /// Connecteurs applicatifs.
    pub connections: Arc<ConnectionManager>,
    /// Terminaux système (PTY).
    pub terminal: Arc<TerminalManager>,
    /// Session active (pour les outils qui ont besoin du contexte courant).
    pub active_session: Arc<Mutex<Option<String>>>,
    /// Provider et modèle de la génération en cours.
    pub active_model: Arc<Mutex<Option<(String, String)>>>,
    /// Sous-agents en cours ou terminés.
    pub subagents: Arc<SubagentManager>,
    /// Missions multi-étapes du chat (scheduler persistant).
    pub missions: Arc<MissionManager>,
    /// Automatisations planifiées et démon de planification.
    pub automation: Arc<AutomationManager>,
    /// Tâches shell en arrière-plan.
    pub background: Arc<BackgroundManager>,
    /// Dernière URL ouverte dans l'aperçu navigateur.
    pub browser_url: Arc<std::sync::Mutex<String>>,
    /// Handle Tauri pour les outils qui doivent émettre des événements.
    pub app_handle: Arc<Mutex<Option<AppHandle>>>,
    /// Approbations d'outils en attente.
    pub approvals: Arc<Mutex<HashMap<String, PendingApproval>>>,
    /// Approbations « Cette session » (mémoire uniquement).
    pub approval_session: Arc<Mutex<HashMap<String, SessionApproval>>>,
    /// Propositions de merge en attente d'approbation.
    pub merges: Arc<Mutex<HashMap<String, glm_agents::MergeProposal>>>,
    /// Sérialise la file d'indexation des documents (une ingestion à la fois).
    pub documents_lock: Arc<tokio::sync::Mutex<()>>,
    /// Génération de réindexation programmée (débounce des changements de
    /// modèle/provider d'embeddings).
    pub documents_reindex_generation: Arc<std::sync::atomic::AtomicU64>,
    /// Rapports de sous-agents terminés en attente d'injection dans la
    /// prochaine itération du parent (clé = session parente).
    pub pending_subagent_reports: Arc<Mutex<HashMap<String, Vec<SubagentReport>>>>,
    /// Mode conversation : capture continue, VAD et lecture Piper annulable.
    pub voice: Arc<VoiceEngine>,
    /// Serveur local compatible OpenAI (M14).
    pub server: Arc<ServerManager>,
    /// Derniers souvenirs utilisateur injectés par session (chips du composer).
    pub injected_memories: Arc<Mutex<HashMap<String, Vec<UserMemory>>>>,
    /// Jetons d'annulation des jobs de déclinaison d'images en cours.
    pub image_jobs: Arc<Mutex<HashMap<String, CancellationToken>>>,
    /// Téléchargement de modèle Ollama en cours (un seul à la fois).
    pub model_pull: Arc<Mutex<Option<CancellationToken>>>,
    /// Tentatives échouées de déverrouillage de l'application.
    pub lock_failures: Arc<Mutex<u32>>,
    /// Comparaisons de modèles en cours.
    pub compare: Arc<CompareManager>,
    /// Cache mémoire des lectures de fichiers validé par (mtime, taille).
    pub file_read_cache: Arc<Mutex<HashMap<String, FileReadCacheEntry>>>,
    /// Providers construits (clé API incluse, jamais journalisée) indexés par
    /// identifiant et validés par empreinte de configuration.
    pub provider_cache: Arc<Mutex<HashMap<String, CachedProvider>>>,
    /// Prompt système statique par session, validé par empreinte.
    pub static_prompt_cache: Arc<Mutex<HashMap<String, StaticPromptCacheEntry>>>,
    /// Registre d'outils (intégrés + MCP + connecteurs + compétences).
    pub tool_definitions_cache: Arc<Mutex<Option<ToolDefinitionsCacheEntry>>>,
    /// Résultats des lectures coûteuses (grep, list_directory, git status/diff).
    pub tool_result_cache: Arc<Mutex<HashMap<String, ToolResultCacheEntry>>>,
    /// Approbation « modifications du dossier pour cette session » :
    /// session_id → racine canonique du dossier approuvé.
    pub approval_workspace: Arc<Mutex<HashMap<String, String>>>,
    /// Durée du dernier accès au trousseau pour résoudre un provider.
    pub last_keyring_ms: Arc<AtomicU64>,
    /// Compteurs cumulés des caches locaux.
    pub cache_counters: Arc<CacheCounters>,
    /// Résultats de rappel mémoire mis en cache par requête (TTL court).
    pub recall_cache: Arc<Mutex<RecallCache>>,
    /// Résultats auto-RAG mis en cache par requête (TTL court).
    pub rag_cache: Arc<Mutex<RagCache>>,
    /// Dernier préchauffage réseau par provider (anti-rebond).
    pub prewarm_times: Arc<Mutex<HashMap<String, Instant>>>,
    /// Cache court des listes de modèles par provider (TTL 5 min).
    pub model_cache: Arc<Mutex<HashMap<String, ModelCacheEntry>>>,
}

impl AppState {
    pub fn new(db: Db) -> Self {
        let base_url = std::env::var("OLLAMA_HOST")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());

        let db = Arc::new(db);
        Self {
            db: db.clone(),
            ollama: Arc::new(OllamaClient::new(Some(base_url))),
            generations: Arc::new(Mutex::new(HashMap::new())),
            mcp: Arc::new(McpManager::default()),
            fleet: Arc::new(FleetManager::default()),
            connections: Arc::new(ConnectionManager::new(db.clone())),
            terminal: Arc::new(TerminalManager::default()),
            active_session: Arc::new(Mutex::new(None)),
            active_model: Arc::new(Mutex::new(None)),
            subagents: Arc::new(SubagentManager::restore(&db)),
            missions: Arc::new(MissionManager::restore(db.clone())),
            automation: Arc::new(AutomationManager::default()),
            background: Arc::new(BackgroundManager::default()),
            browser_url: Arc::new(std::sync::Mutex::new(String::new())),
            app_handle: Arc::new(Mutex::new(None)),
            approvals: Arc::new(Mutex::new(HashMap::new())),
            approval_session: Arc::new(Mutex::new(HashMap::new())),
            merges: Arc::new(Mutex::new(HashMap::new())),
            documents_lock: Arc::new(tokio::sync::Mutex::new(())),
            documents_reindex_generation: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            pending_subagent_reports: Arc::new(Mutex::new(HashMap::new())),
            voice: Arc::new(VoiceEngine::new(db.clone())),
            server: Arc::new(ServerManager::default()),
            injected_memories: Arc::new(Mutex::new(HashMap::new())),
            image_jobs: Arc::new(Mutex::new(HashMap::new())),
            model_pull: Arc::new(Mutex::new(None)),
            lock_failures: Arc::new(Mutex::new(0)),
            compare: Arc::new(CompareManager::default()),
            file_read_cache: Arc::new(Mutex::new(HashMap::new())),
            provider_cache: Arc::new(Mutex::new(HashMap::new())),
            static_prompt_cache: Arc::new(Mutex::new(HashMap::new())),
            tool_definitions_cache: Arc::new(Mutex::new(None)),
            tool_result_cache: Arc::new(Mutex::new(HashMap::new())),
            approval_workspace: Arc::new(Mutex::new(HashMap::new())),
            last_keyring_ms: Arc::new(AtomicU64::new(0)),
            cache_counters: Arc::new(CacheCounters::default()),
            recall_cache: Arc::new(Mutex::new(HashMap::new())),
            rag_cache: Arc::new(Mutex::new(HashMap::new())),
            prewarm_times: Arc::new(Mutex::new(HashMap::new())),
            model_cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Retire un provider du cache (modification, suppression, clé changée).
    pub fn invalidate_provider_cache(&self, provider_id: &str) {
        if let Ok(mut cache) = self.provider_cache.lock() {
            cache.remove(provider_id);
        }
        if let Ok(mut cache) = self.model_cache.lock() {
            cache.remove(provider_id);
        }
    }

    /// Invalide les résultats d'outils en cache après une opération mutante.
    pub fn invalidate_tool_result_cache(&self) {
        if let Ok(mut cache) = self.tool_result_cache.lock() {
            cache.clear();
        }
    }

    /// Mémorise les souvenirs injectés pour une session.
    pub fn store_injected_memories(&self, session_id: &str, memories: Vec<UserMemory>) {
        if let Ok(mut map) = self.injected_memories.lock() {
            if memories.is_empty() {
                map.remove(session_id);
            } else {
                map.insert(session_id.to_string(), memories);
            }
        }
    }

    /// Souvenirs injectés lors de la dernière génération de la session.
    pub fn injected_memories_for(&self, session_id: &str) -> Vec<UserMemory> {
        self.injected_memories
            .lock()
            .ok()
            .and_then(|map| map.get(session_id).cloned())
            .unwrap_or_default()
    }

    /// Met en file le rapport final d'un sous-agent pour la session parente.
    pub fn queue_subagent_report(&self, parent_session: &str, report: SubagentReport) {
        if parent_session.trim().is_empty() {
            return;
        }
        if let Ok(mut pending) = self.pending_subagent_reports.lock() {
            pending
                .entry(parent_session.to_string())
                .or_default()
                .push(report);
        }
    }

    /// Extrait les rapports en attente pour une session (drain unique).
    pub fn take_subagent_reports(&self, session_id: &str) -> Vec<SubagentReport> {
        if let Ok(mut pending) = self.pending_subagent_reports.lock() {
            return pending.remove(session_id).unwrap_or_default();
        }
        Vec::new()
    }
}
