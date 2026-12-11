# Adaptateurs d'agents

> Statut : implémenté (M4). Vérifié de bout en bout avec **OpenCode 2.5.1** ; les autres adaptateurs restent à valider sur une machine où ils sont installés.
> ⚠️ Les flags des CLIs évoluent vite : **chaque flag ci-dessous doit être
> revérifié dans la documentation du CLI au moment du build** (§17.3). Rien ici
> n'est une promesse d'API stable.

## Objectif

Faire tourner une flotte d'agents de code **avec les abonnements déjà installés**
sur la machine — aucune nouvelle clé API — chacun dans un worktree git isolé,
supervisé par GLM.

## Interface commune (`glm-agents`)

```rust
pub trait AgentAdapter {
    /// Détecte le binaire, sa version et l'état d'authentification.
    fn detect(&self) -> AgentStatus;
    /// Capacités déclarées (streaming JSON, tools, fichiers, coût…).
    fn capabilities(&self) -> Capabilities;
    /// Lance une tâche dans un répertoire de travail isolé.
    fn spawn(&self, task: AgentTask, cwd: &Path) -> Result<AgentRun>;
    /// Flux d'événements normalisés (token, tool_use, file_change, cost, status).
    fn events(&self) -> EventStream;
    fn interrupt(&self, run: &AgentRun) -> Result<()>;
    fn cleanup(&self, run: AgentRun) -> Result<()>;
}
```

Événements normalisés, identiques quel que soit le CLI :

```
Token { text }
ToolUse { name, input }
FileChange { path, added, removed }
Cost { tokens_in, tokens_out, usd }
Status { state }
```

## Priorités v1

| Agent | Transport à privilégier | À vérifier au build |
|---|---|---|
| Claude Code | `claude -p <prompt> --output-format stream-json --verbose` | flags et schéma d'événements |
| OpenCode | `opencode run --format json --auto --archived <prompt>` | ✅ vérifié (2.5.1) |
| Codex CLI | `codex exec --json --full-auto <prompt>` | options d'auto-approbation |
| Gemini CLI | `gemini -p <prompt> --output-format json --yolo` | flags actuels |

En l'absence de mode JSON stable : PTY via `portable-pty`, parsing best-effort,
et repli documenté dans `docs/DECISIONS.md`.

## Authentification

On **réutilise** l'authentification des CLIs déjà installés. GLM ne stocke jamais
d'identifiants de login, ne les copie pas et ne les transmet pas.

## Flotte (mode Orca-like)

1. GLM décompose la tâche en sous-tâches.
2. Dispatch parallèle vers k agents, **chacun dans `git worktree add`** — jamais
   deux agents dans le même checkout.
3. Kanban : une carte par agent (Dot, statut, tokens, coût, diff `+n/−n`) avec
   voir diff / arrêter / approuver.
4. Collecte des diffs → tests → proposition de merge avec résumé.
5. Nettoyage des worktrees et des processus à la fin (succès ou interruption).

## Connexion Orca ADE

Si une API publique est disponible, importer sessions/fleet ; sinon exécuter les
CLIs en parallèle et présenter les diffs dans le kanban. Aucune dépendance à Orca
n'est requise pour que GLM fonctionne.
