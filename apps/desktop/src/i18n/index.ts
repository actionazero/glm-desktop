import type { Locale } from "@glm/shared";

/**
 * Chaînes de l'interface. Le français est la langue par défaut (§4).
 * Les clés sont en anglais, les valeurs traduites.
 */
const fr = {
  "app.name": "GLM Desktop",
  "app.tagline": "Assistant local, privé par défaut",
  "nav.newChat": "Nouveau chat",
  "nav.search": "Rechercher",
  "nav.bots": "Botothèque",
  "nav.settings": "Réglages",
  "nav.doctor": "Doctor",
  "nav.collapse": "Replier la barre latérale",
  "nav.expand": "Déplier la barre latérale",
  "sidebar.today": "Aujourd'hui",
  "sidebar.yesterday": "Hier",
  "sidebar.previous": "Plus tôt",
  "sidebar.empty": "Aucune conversation pour le moment.",
  "topbar.model": "Modèle",
  "topbar.theme": "Thème",
  "topbar.theme.dark": "Sombre",
  "topbar.theme.light": "Clair",
  "topbar.theme.oled": "OLED",
  "topbar.panel": "Panneau latéral",
  "topbar.local": "Local",
  "topbar.cloud": "Cloud",
  "empty.title": "Bonjour, je suis GLM.",
  "empty.subtitle":
    "Votre assistant tourne en local sur cette machine. Rien ne quitte votre ordinateur sans votre accord.",
  "empty.cta.chat": "Commencer une conversation",
  "empty.cta.bots": "Découvrir les Dots",
  "empty.cta.fleet": "Lancer la flotte d'agents",
  "empty.hint": "Jalon M0 — socle de l'interface",
  "composer.placeholder": "Écrivez un message…",
  "composer.placeholderM1":
    "Le chat local arrive au jalon M1 — l'interface est prête.",
  "composer.send": "Envoyer",
  "composer.attach": "Joindre un fichier",
  "composer.stop": "Arrêter",
  "composer.hint": "Entrée pour envoyer · Maj+Entrée pour une nouvelle ligne",
  "composer.m1Notice":
    "Le streaming local sera branché au jalon M1. Votre message n'a pas été envoyé.",
  "panel.title": "Panneau",
  "panel.artifacts": "Artifacts",
  "panel.fleet": "Flotte",
  "panel.empty": "Rien à afficher pour l'instant.",
  "panel.close": "Fermer le panneau",
  "doctor.title": "Diagnostic de la machine",
  "doctor.close": "Fermer",
  "doctor.loading": "Lecture des informations…",
  "doctor.version": "Version",
  "doctor.tauri": "Tauri",
  "doctor.dataDir": "Données",
  "doctor.platform": "Plateforme",
  "doctor.arch": "Architecture",
  "doctor.mode": "Mode",
  "doctor.debug": "Développement",
  "doctor.release": "Production",
  "doctor.note":
    "Le diagnostic complet (GPU, VRAM, Ollama, agents, benchmark) arrive au jalon M6.",
  "status.placeholder": "Interface prête — backend connecté",
  "status.browser": "Aperçu navigateur",
  "dot.state.idle": "au repos",
  "dot.state.thinking": "réfléchit",
  "dot.state.speaking": "parle",
  "dot.state.happy": "content",
  "dot.state.error": "erreur",
  "lang.toggle": "Changer de langue",
} as const;

export type MessageKey = keyof typeof fr;

const en: Record<MessageKey, string> = {
  "app.name": "GLM Desktop",
  "app.tagline": "Local assistant, private by default",
  "nav.newChat": "New chat",
  "nav.search": "Search",
  "nav.bots": "Bot library",
  "nav.settings": "Settings",
  "nav.doctor": "Doctor",
  "nav.collapse": "Collapse sidebar",
  "nav.expand": "Expand sidebar",
  "sidebar.today": "Today",
  "sidebar.yesterday": "Yesterday",
  "sidebar.previous": "Earlier",
  "sidebar.empty": "No conversations yet.",
  "topbar.model": "Model",
  "topbar.theme": "Theme",
  "topbar.theme.dark": "Dark",
  "topbar.theme.light": "Light",
  "topbar.theme.oled": "OLED",
  "topbar.panel": "Side panel",
  "topbar.local": "Local",
  "topbar.cloud": "Cloud",
  "empty.title": "Hello, I'm GLM.",
  "empty.subtitle":
    "Your assistant runs locally on this machine. Nothing leaves your computer without your consent.",
  "empty.cta.chat": "Start a conversation",
  "empty.cta.bots": "Discover the Dots",
  "empty.cta.fleet": "Start the agent fleet",
  "empty.hint": "Milestone M0 — interface foundation",
  "composer.placeholder": "Write a message…",
  "composer.placeholderM1": "Local chat arrives in milestone M1 — the UI is ready.",
  "composer.send": "Send",
  "composer.attach": "Attach a file",
  "composer.stop": "Stop",
  "composer.hint": "Enter to send · Shift+Enter for a new line",
  "composer.m1Notice":
    "Local streaming will be wired in milestone M1. Your message was not sent.",
  "panel.title": "Panel",
  "panel.artifacts": "Artifacts",
  "panel.fleet": "Fleet",
  "panel.empty": "Nothing to show yet.",
  "panel.close": "Close panel",
  "doctor.title": "Machine diagnostic",
  "doctor.close": "Close",
  "doctor.loading": "Reading information…",
  "doctor.version": "Version",
  "doctor.tauri": "Tauri",
  "doctor.dataDir": "Data",
  "doctor.platform": "Platform",
  "doctor.arch": "Architecture",
  "doctor.mode": "Mode",
  "doctor.debug": "Development",
  "doctor.release": "Production",
  "doctor.note":
    "The full diagnostic (GPU, VRAM, Ollama, agents, benchmark) arrives in milestone M6.",
  "status.placeholder": "Interface ready — backend connected",
  "status.browser": "Browser preview — backend not connected",
  "dot.state.idle": "idle",
  "dot.state.thinking": "thinking",
  "dot.state.speaking": "speaking",
  "dot.state.happy": "happy",
  "dot.state.error": "error",
  "lang.toggle": "Switch language",
};

export const dictionaries: Record<Locale, Record<MessageKey, string>> = {
  fr,
  en,
};

export function translate(
  locale: Locale,
  key: MessageKey,
  vars?: Record<string, string | number>,
): string {
  let value = dictionaries[locale][key] ?? dictionaries.fr[key] ?? key;
  if (vars) {
    for (const [name, replacement] of Object.entries(vars)) {
      value = value.replaceAll(`{${name}}`, String(replacement));
    }
  }
  return value;
}
