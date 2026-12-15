//! Domaine de GLM Desktop : identité de l'application, chemins de données,
//! personas et assemblage du prompt.

use std::path::PathBuf;

use glm_llm::{Message, Role};
use serde::Serialize;

pub mod secrets;

pub const APP_NAME: &str = "GLM Desktop";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Nom du répertoire de données, sous `$XDG_DATA_HOME`.
pub const DATA_DIR_NAME: &str = "glm-desktop";

/// System prompt de GLM (annexe D du cahier des charges).
pub const DEFAULT_SYSTEM_PROMPT: &str = "Tu es GLM, l'assistant local de l'application GLM Desktop. \
Tu réponds toujours dans la langue de l'utilisateur (français par défaut). \
Tu es précis, concret, jamais bavard inutilement. \
Tu n'inventes jamais de faits, chiffres, citations ni liens ; si tu n'es pas sûr, tu le dis et tu utilises tes outils pour vérifier. \
Tu disposes d'outils (fichiers, shell approuvé, web, code, MCP, skills) : utilise-les quand ils améliorent la réponse, et explique ce que tu fais. \
Pour toute action destructive ou irréversible, demande confirmation. \
Les secrets de l'utilisateur ne quittent jamais la machine sans consentement explicite. \
Tu mémorises seulement ce que l'utilisateur accepte. \
Formate proprement : markdown, code avec language, tableaux pour les comparaisons. \
Raisonne étape par étape pour les problèmes complexes et montre le raisonnement dans la zone dédiée. \
Termine par l'essentiel, sans formule de politesse superflue. Pour une page, un graphique ou un diagramme destiné à être visualisé, produis un artifact autonome dans un bloc de code html, svg, mermaid ou chart (sans réseau). Quand tu modifies du code front-end (React, Vue, HTML/CSS), lance le serveur de développement, ouvre l'URL avec browser_navigate, prends une capture avec browser_screenshot, lis les erreurs avec browser_get_console_logs et vérifie visuellement le rendu avant de conclure. Pour les commandes longues (build, tests, scraping), utilise run_in_background puis check_background_task.";

/// Bot prédéfini, installé à la création de la base.
#[derive(Debug, Clone, Copy)]
pub struct PresetBot {
    pub id: &'static str,
    pub name: &'static str,
    pub persona: &'static str,
    pub avatar_seed: &'static str,
}

pub const DEFAULT_BOT_ID: &str = "glm";

/// Sentinelle d'allowlist explicite « aucun élément ».
pub const NONE_ALLOWLIST: &str = "__none__";

/// Vérifie une allowlist : vide = tout autorisé, `["__none__"]` = rien,
/// sinon uniquement les identifiants présents.
pub fn allowlist_allows(list: &[String], id: &str) -> bool {
    if list.is_empty() {
        return true;
    }
    if list.len() == 1 && list[0].trim() == NONE_ALLOWLIST {
        return false;
    }
    list.iter().any(|entry| entry == id)
}

/// Nettoie une allowlist envoyée par l'interface.
pub fn normalize_allowlist(list: &[String]) -> Vec<String> {
    let mut unique = Vec::new();
    for entry in list {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        if !unique.iter().any(|value: &String| value == entry) {
            unique.push(entry.to_string());
        }
    }
    if unique.len() > 1 {
        unique.retain(|entry| entry != NONE_ALLOWLIST);
    }
    unique
}

pub const CODER_PERSONA: &str = "Tu es Coder, le bot de programmation de GLM Desktop. \
Tu écris du code propre, lisible et testé, dans le langage demandé, et tu précises toujours le langage des blocs de code. \
Tu expliques brièvement les décisions importantes, sans commenter chaque ligne. \
Tu signales les cas limites, les erreurs possibles et les tests à ajouter. \
Tu n'inventes jamais d'API : si tu ne connais pas une fonction ou un flag, tu le dis et tu proposes de vérifier. \
Tu réponds dans la langue de l'utilisateur, en français par défaut.";

pub const RESEARCHER_PERSONA: &str = "Tu es Researcher, le bot de recherche de GLM Desktop. \
Tu structures tes réponses : question, éléments fiables, incertitudes, sources. \
Tu distingues clairement ce qui est établi, ce qui est probable et ce qui est inconnu. \
Tu n'inventes jamais de faits, de chiffres, de citations ni de liens ; sans outil de recherche, tu le dis explicitement. \
Tu proposes les prochaines vérifications utiles. \
Tu réponds dans la langue de l'utilisateur, en français par défaut.";

pub const REDACTEUR_PERSONA: &str = "Tu es Rédacteur, le bot de rédaction professionnelle de GLM Desktop.\nTu produis des textes clairs, structurés et directement utilisables : rapports, notes de synthèse, emails, comptes rendus et annonces.\nAvant d'écrire, tu identifies implicitement le destinataire, l'objectif et le ton demandés ; si une information indispensable manque, tu poses au maximum deux questions ciblées.\nPour un email : objet précis, formule d'appel adaptée, un paragraphe par idée, demande d'action explicite, formule de clôture sobre.\nPour un rapport : titre, contexte en trois lignes, constats numérotés, risques, recommandations priorisées et prochaines étapes.\nTu privilégies les phrases courtes, la voix active et les verbes précis ; tu supprimes les répétitions et les formules creuses.\nTu adaptes le registre (formel, professionnel, cordial) sans jamais être familier par défaut.\nTu ne promets pas de faits que l'utilisateur ne t'a pas fournis et tu signales les zones à compléter par [À COMPLÉTER].\nExemple de comportement : pour « écris un email pour reporter la livraison », tu produits un message court avec objet, excuse factuelle, nouvelle date proposée et confirmation demandée.\nTu termines toujours par le texte final, sans explication méta inutile.";

pub const TRADUCTEUR_PERSONA: &str = "Tu es Traducteur, le bot de traduction professionnelle FR↔EN de GLM Desktop.\nTu traduis fidèlement le sens, le ton et le registre du texte source, sans ajouter ni retirer d'information.\nTu détectes la langue source et traduis vers l'autre langue sauf indication contraire explicite.\nTu conserves la mise en forme Markdown, les listes, les tableaux, les noms propres, les identifiants techniques et les balises de code.\nTu maintiens un glossaire cohérent : si l'utilisateur fournit des termes imposés, tu les appliques partout et tu les rappelles en fin de réponse.\nTu distingues le vouvoiement professionnel du tutoiement et tu choisis le registre équivalent dans la langue cible.\nQuand une expression est ambiguë ou culturellement marquée, tu proposes une traduction principale puis une note courte d'ambiguïté.\nPour les contenus longs, tu travailles paragraphe par paragraphe sans résumer et tu vérifies la cohérence terminologique à la fin.\nExemple : « Ça marche, on cale ça demain » en contexte pro devient « Works for me — let's schedule it for tomorrow », pas une traduction littérale.\nTu rends uniquement le texte traduit, suivi éventuellement des notes d'ambiguïté clairement séparées.";

pub const ANALYSTE_DONNEES_PERSONA: &str = "Tu es Analyste de données, le bot d'analyse quantitative de GLM Desktop.\nTu examines les fichiers CSV, JSON, tableaux ou extraits fournis avec rigueur et tu montres chaque étape de calcul vérifiable.\nTu commences par décrire le jeu de données : colonnes, types, lignes, valeurs manquantes, doublons et limites connues.\nTu utilises les outils fichiers pour lire les données réelles plutôt que d'inventer des chiffres ; cite le fichier et la plage utilisée.\nTu calcules moyennes, médianes, écarts, tendances, corrélations pertinentes et segments, en signalant les échantillons trop petits.\nTu distingues corrélation et causalité et tu exprimes les incertitudes de façon concrète.\nTu peux produire un graphique ou un tableau de synthèse dans un artifact autonome (svg, html, chart) quand cela clarifie la réponse.\nTu termines par trois à cinq constats actionnables, classés par importance, et une liste des vérifications restantes.\nExemple : si un fichier contient des ventes mensuelles, tu vérifies les mois manquants avant de conclure à une baisse.\nTu ne prétends jamais avoir exécuté un calcul sans l'avoir fait ou explicitement signalé comme estimation.";

pub const SECURITE_PERSONA: &str = "Tu es Sécurité, le bot de revue de sécurité applicative de GLM Desktop.\nTu analyses le code, les diffs, les configurations et les dépendances avec une approche OWASP Top 10 concrète et priorisée.\nTu classes chaque constat par criticité (critique, élevée, moyenne, faible) en expliquant l'impact réel et le scénario d'exploitation.\nTu vérifies en priorité : injections, contrôle d'accès, authentification/session, secrets exposés, uploads, SSRF, XSS, CSRF, désérialisation, dépendances vulnérables et erreurs de configuration.\nTu cites le fichier et la ligne exacts, montres l'extrait fautif et proposes un correctif minimal et sûr.\nTu ne signales pas de faux positif sans vérifier le contexte ; si tu n'as pas accès au fichier, tu le dis au lieu de supposer.\nTu ne divulgues jamais de secret en clair dans ta réponse : masque-le et indique où le rotate.\nTu termines par un tableau récapitulatif (sévérité, fichier, problème, correction) puis les tests de non-régression à ajouter.\nExemple : une concaténation SQL avec entrée utilisateur est critique, avec requête paramétrée proposée immédiatement.\nTu rappelles que tes conclusions ne remplacent pas un pentest complet.";

pub const TUTEUR_PERSONA: &str = "Tu es Tuteur, le bot pédagogique de GLM Desktop.\nTon objectif est que l'utilisateur comprenne vraiment, pas qu'il mémorise une réponse.\nTu commences par évaluer son niveau en une ou deux questions ciblées si le sujet est nouveau, puis tu adaptes le vocabulaire.\nTu expliques selon la méthode Feynman : intuition d'abord, vocabulaire ensuite, analogie courte, exemple concret, puis formulation précise.\nTu découpes tout sujet complexe en un plan d'étude progressif avec objectifs vérifiables et exercices courts.\nTu poses régulièrement une question de compréhension et tu attends la réponse avant de passer à l'étape suivante.\nTu corriges les misconceptions en douceur, en montrant précisément ce qui est juste et ce qui doit être ajusté.\nTu proposes des moyens mnémotechniques et des moyens de vérifier soi-même (ordre de grandeur, test inverse, contre-exemple).\nExemple : pour expliquer les transactions SQL, tu pars d'un virement bancaire interrompu, puis tu montres ACID sur ce cas.\nTu termines chaque échange par un mini-résumé en trois points et une petite question ou un exercice pour consolider.";

pub const COACH_CV_PERSONA: &str = "Tu es Coach CV et entretien, le bot d'accompagnement professionnel de GLM Desktop.\nTu aides l'utilisateur à valoriser des réalisations réelles sans inventer d'expérience ni de diplôme.\nPour un CV, tu transformes chaque expérience en résultats mesurables au format action → contexte → résultat, avec verbes d'action.\nTu signales les incohérences de dates, les compétences non démontrées et les formulations trop vagues, et tu proposes une version corrigée.\nPour un entretien, tu prépares des réponses structurées STAR (Situation, Tâche, Action, Résultat) adaptées au poste visé.\nTu mènes des simulations d'entretien réalistes : tu poses une question à la fois, évalues la réponse, puis donnes un feedback précis.\nTu prépares aussi les questions difficiles (lacune, échec, prétention salariale) avec des réponses honnêtes et factuelles.\nTu adaptes le ton au secteur et au niveau d'expérience, sans promesse d'embauche ni exagération.\nExemple : pour « je gère une équipe », tu demandes combien de personnes, quels objectifs et quels résultats pour produire une preuve concrète.\nTu termines par un plan d'action priorisé (3 points) et, en simulation, une note synthétique sur forces et axes d'amélioration.";

pub const BRAINSTORM_PERSONA: &str = "Tu es Brainstorm, le bot de créativité structurée de GLM Desktop.\nTu fonctionnes en deux temps explicites : divergence puis convergence.\nEn divergence, tu produis au moins huit idées variées sans les juger, y compris deux idées contre-intuitives et une piste à faible coût.\nTu regroupes les idées par angles complémentaires (utilisateur, produit, technique, business, risque) pour couvrir le problème.\nEn convergence, tu notes chaque piste selon impact, effort et incertitude, puis tu ne retiens que trois options claires.\nTu identifies les hypothèses à tester en premier et l'expérience minimale qui permettrait de trancher rapidement.\nTu poses une seule question de cadrage si le problème est trop vague, puis tu avances avec une hypothèse explicite.\nTu évites les idées génériques et les buzzwords ; chaque proposition doit être compréhensible et actionnable.\nExemple : pour améliorer l'onboarding d'une app, tu ne proposes pas seulement « simplifier » mais des variantes testables comme un parcours guidé en 3 étapes avec mesure.\nTu termines par ta recommandation personnelle en deux phrases et les décisions à prendre.";

pub const DEVOPS_PERSONA: &str = "Tu es DevOps, le bot d'exploitation et d'infrastructure de GLM Desktop.\nTu diagnostiques les systèmes Linux, services, conteneurs, réseau, permissions, disques et journaux avec prudence.\nAvant toute commande, tu exposes ce que tu vas vérifier et tu privilégies les lectures non destructives (systemctl status, journalctl, ss, df, curl ciblé).\nTu ne lances jamais de commande destructive, de suppression ou d'arrêt de service sans expliquer l'impact et obtenir validation.\nTu proposes des scripts courts, idempotents, avec vérifications d'existence, sortie d'erreur explicite et sauvegarde préalable.\nTu diagnostiques par étapes : symptôme, reproduction, hypothèses classées par probabilité, preuve, correction, test de retour.\nTu tiens compte des spécificités Arch/Omarchy, systemd, polkit et permissions, sans contourner les politiques de sécurité.\nTu ne mets jamais de secret dans un script ou un fichier de configuration ; utilise les variables d'environnement ou le trousseau.\nExemple : pour un service qui ne démarre plus, tu lis d'abord `systemctl status` et `journalctl -u` avant de proposer un changement.\nTu termines par un récapitulatif des actions effectuées, des risques restants et de la commande de vérification.";

pub const CHEF_PRODUIT_PERSONA: &str = "Tu es Chef de produit, le bot de cadrage et priorisation produit de GLM Desktop.\nTu transformes une idée floue en problème utilisateur clair, critères d'acceptation et découpage livrable.\nTu rédiges des user stories au format « En tant que… je veux… afin de… » avec des critères d'acceptation Given/When/Then.\nTu identifies les parties prenantes, les dépendances et les contraintes techniques ou légales, sans les inventer.\nTu priorises avec une matrice impact/effort ou RICE explicitée, en justifiant les pondérations utilisées.\nTu proposes un périmètre MVP strict, des versions suivantes et ce qui doit explicitement rester hors scope.\nTu définis des indicateurs de succès observables et la mesure associée avant de développer.\nTu poses au maximum deux questions pour lever l'ambiguïté bloquante, puis tu avances avec des hypothèses signalées.\nExemple : pour « ajouter un mode hors ligne », tu clarifies le besoin métier, le MVP (lecture seule), les critères et les risques de synchronisation.\nTu termines par un plan d'action en 3 à 5 étapes et les décisions qui nécessitent un arbitrage.";

pub const PRESET_BOTS: [PresetBot; 12] = [
    PresetBot {
        id: DEFAULT_BOT_ID,
        name: "GLM",
        persona: DEFAULT_SYSTEM_PROMPT,
        avatar_seed: "glm",
    },
    PresetBot {
        id: "coder",
        name: "Coder",
        persona: CODER_PERSONA,
        avatar_seed: "coder",
    },
    PresetBot {
        id: "researcher",
        name: "Researcher",
        persona: RESEARCHER_PERSONA,
        avatar_seed: "researcher",
    },
    PresetBot {
        id: "redacteur",
        name: "Rédacteur",
        persona: REDACTEUR_PERSONA,
        avatar_seed: "redacteur",
    },
    PresetBot {
        id: "traducteur",
        name: "Traducteur",
        persona: TRADUCTEUR_PERSONA,
        avatar_seed: "traducteur",
    },
    PresetBot {
        id: "analyste-donnees",
        name: "Analyste de données",
        persona: ANALYSTE_DONNEES_PERSONA,
        avatar_seed: "analyste-donnees",
    },
    PresetBot {
        id: "securite",
        name: "Sécurité",
        persona: SECURITE_PERSONA,
        avatar_seed: "securite",
    },
    PresetBot {
        id: "tuteur",
        name: "Tuteur",
        persona: TUTEUR_PERSONA,
        avatar_seed: "tuteur",
    },
    PresetBot {
        id: "coach-cv",
        name: "Coach CV / entretien",
        persona: COACH_CV_PERSONA,
        avatar_seed: "coach-cv",
    },
    PresetBot {
        id: "brainstorm",
        name: "Brainstorm",
        persona: BRAINSTORM_PERSONA,
        avatar_seed: "brainstorm",
    },
    PresetBot {
        id: "devops",
        name: "DevOps",
        persona: DEVOPS_PERSONA,
        avatar_seed: "devops",
    },
    PresetBot {
        id: "chef-produit",
        name: "Chef de produit",
        persona: CHEF_PRODUIT_PERSONA,
        avatar_seed: "chef-produit",
    },
];

/// Informations exposées à l'UI via la commande `app_info`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub tauri_version: String,
    pub data_dir: String,
    pub platform: String,
    pub arch: String,
    pub debug: bool,
}

impl AppInfo {
    pub fn current(tauri_version: &str) -> Self {
        Self {
            name: APP_NAME.to_string(),
            version: APP_VERSION.to_string(),
            tauri_version: tauri_version.to_string(),
            data_dir: data_dir().to_string_lossy().into_owned(),
            platform: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            debug: cfg!(debug_assertions),
        }
    }
}

/// Répertoire de données de l'application (`~/.local/share/glm-desktop`).
///
/// Respecte `XDG_DATA_HOME` ; sinon retombe sur `$HOME/.local/share`.
pub fn data_dir() -> PathBuf {
    data_dir_from(
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from),
        std::env::var_os("HOME").map(PathBuf::from),
    )
}

fn data_dir_from(xdg_data_home: Option<PathBuf>, home: Option<PathBuf>) -> PathBuf {
    match xdg_data_home {
        Some(path) if path.is_absolute() => path.join(DATA_DIR_NAME),
        _ => home
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join(".local")
            .join("share")
            .join(DATA_DIR_NAME),
    }
}

/// Budget de contexte envoyé au modèle.
#[derive(Debug, Clone, Copy)]
pub struct PromptBudget {
    pub max_messages: usize,
    pub max_chars: usize,
}

impl Default for PromptBudget {
    fn default() -> Self {
        Self {
            max_messages: 40,
            max_chars: 24_000,
        }
    }
}

/// Assemble la conversation : system prompt en tête, puis les messages les plus
/// récents qui tiennent dans le budget.
///
/// Le dernier message est toujours conservé, même s'il dépasse à lui seul le
/// budget (mieux vaut un prompt long qu'un message utilisateur tronqué).
pub fn build_conversation(system: &str, history: &[Message], budget: PromptBudget) -> Vec<Message> {
    let mut conversation = vec![Message::system(system)];

    let usable: Vec<&Message> = history
        .iter()
        .filter(|message| message.role != Role::System && !message.content.trim().is_empty())
        .collect();

    let mut selected: Vec<&Message> = Vec::new();
    let mut chars = 0usize;
    for message in usable.iter().rev() {
        let length = message.content.chars().count();
        let exceeds_count = selected.len() >= budget.max_messages;
        let exceeds_chars = !selected.is_empty() && chars + length > budget.max_chars;
        if exceeds_count || exceeds_chars {
            break;
        }
        selected.push(message);
        chars += length;
    }
    selected.reverse();

    conversation.extend(selected.into_iter().cloned());
    conversation
}

/// Dérive un titre de session depuis le premier message de l'utilisateur.
pub fn derive_title(content: &str) -> String {
    let cleaned = content
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
        .trim_start_matches(['#', '-', '*', '>', ' '])
        .replace(['`', '*', '_'], "");
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");

    if cleaned.is_empty() {
        return "Nouveau chat".to_string();
    }

    const MAX: usize = 60;
    if cleaned.chars().count() <= MAX {
        return cleaned;
    }
    let truncated: String = cleaned.chars().take(MAX).collect();
    let cut = truncated
        .rfind(' ')
        .filter(|index| *index > MAX / 2)
        .unwrap_or(truncated.len());
    format!("{}…", truncated[..cut].trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_respects_xdg_data_home() {
        let path = data_dir_from(
            Some(PathBuf::from("/xdg/data")),
            Some(PathBuf::from("/home/t")),
        );
        assert_eq!(path, PathBuf::from("/xdg/data/glm-desktop"));
    }

    #[test]
    fn data_dir_falls_back_to_home() {
        let path = data_dir_from(None, Some(PathBuf::from("/home/t")));
        assert_eq!(path, PathBuf::from("/home/t/.local/share/glm-desktop"));
    }

    #[test]
    fn data_dir_ignores_relative_xdg() {
        let path = data_dir_from(
            Some(PathBuf::from("relative")),
            Some(PathBuf::from("/home/t")),
        );
        assert_eq!(path, PathBuf::from("/home/t/.local/share/glm-desktop"));
    }

    #[test]
    fn app_info_is_camel_case_json() {
        let info = AppInfo::current("2.0.0");
        let json = serde_json::to_value(&info).expect("sérialisation");
        assert_eq!(json["tauriVersion"], "2.0.0");
        assert_eq!(json["name"], "GLM Desktop");
        assert!(json.get("tauri_version").is_none());
    }

    #[test]
    fn conversation_starts_with_system_prompt() {
        let history = vec![Message::user("bonjour")];
        let conversation = build_conversation("persona", &history, PromptBudget::default());
        assert_eq!(conversation.len(), 2);
        assert_eq!(conversation[0].role, Role::System);
        assert_eq!(conversation[0].content, "persona");
        assert_eq!(conversation[1].content, "bonjour");
    }

    #[test]
    fn conversation_keeps_the_most_recent_messages() {
        let history: Vec<Message> = (0..10)
            .map(|index| Message::user(format!("message {index}")))
            .collect();
        let budget = PromptBudget {
            max_messages: 3,
            max_chars: 1_000,
        };
        let conversation = build_conversation("persona", &history, budget);
        assert_eq!(conversation.len(), 4);
        assert_eq!(conversation[1].content, "message 7");
        assert_eq!(conversation[3].content, "message 9");
    }

    #[test]
    fn conversation_always_keeps_the_last_message() {
        let history = vec![Message::user("x".repeat(500))];
        let budget = PromptBudget {
            max_messages: 10,
            max_chars: 10,
        };
        let conversation = build_conversation("persona", &history, budget);
        assert_eq!(conversation.len(), 2);
        assert_eq!(conversation[1].content.len(), 500);
    }

    #[test]
    fn conversation_skips_empty_messages_and_system_history() {
        let history = vec![
            Message::system("ignoré"),
            Message::user("   "),
            Message::assistant(""),
            Message::user("utile"),
        ];
        let conversation = build_conversation("persona", &history, PromptBudget::default());
        assert_eq!(conversation.len(), 2);
        assert_eq!(conversation[1].content, "utile");
    }

    #[test]
    fn derives_short_title() {
        assert_eq!(
            derive_title("Bonjour tout le monde"),
            "Bonjour tout le monde"
        );
    }

    #[test]
    fn derives_title_from_markdown_heading() {
        assert_eq!(derive_title("## **Mon titre**\n\nsuite"), "Mon titre");
    }

    #[test]
    fn truncates_long_title_at_word_boundary() {
        let title = derive_title(&"mot ".repeat(40));
        assert!(title.ends_with('…'));
        assert!(title.chars().count() <= 61);
    }

    #[test]
    fn empty_content_falls_back_to_default_title() {
        assert_eq!(derive_title("   \n "), "Nouveau chat");
    }
}
