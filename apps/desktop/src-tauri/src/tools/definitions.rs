use super::*;

fn build_definitions(state: &AppState) -> Vec<ToolSpec> {
    let mut tools = vec![
        ToolSpec {
            definition: ToolDefinition {
                name: "read_file".into(),
                description:
                    "Lit un fichier texte du répertoire personnel ou du dossier de travail.".into(),
                parameters: schema(json!({ "path": { "type": "string" } }), vec!["path"]),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "search_tools".into(),
                description: "Recherche et charge un outil au-delà du socle toujours exposé (fichiers, shell, web, RAG, mémoire, sous-agents, missions, worktrees). Utilise-le pour navigateur/Playwright, Computer Use, images, OCR, MCP, connecteurs, compétences et outils intégrés optionnels. Recherche hybride BM25 + embeddings sémantiques (nomic-embed-text via Ollama ou embeddings locaux de repli) sur le nom, la description et les synonymes bilingues. Les outils trouvés sont ajoutés aux tours suivants ; query vide affiche le catalogue compact complet.".into(),
                parameters: schema(
                    json!({
                        "query": {
                            "type": "string",
                            "description": "Mots-clés ou nom exact de l'outil recherché. Vide pour le catalogue."
                        },
                        "limit": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 12,
                            "description": "Nombre maximum d'outils retournés (défaut 6)."
                        }
                    }),
                    vec![],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "list_directory".into(),
                description: "Liste un dossier du répertoire personnel ou du dossier de travail."
                    .into(),
                parameters: schema(json!({ "path": { "type": "string" } }), vec!["path"]),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "read_file_range".into(),
                description: "Lit une plage de lignes d'un fichier (start_line et end_line, 1-indexés).".into(),
                parameters: schema(
                    json!({
                        "path": { "type": "string" },
                        "start_line": { "type": "number" },
                        "end_line": { "type": "number" }
                    }),
                    vec!["path", "start_line", "end_line"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "list_files".into(),
                description: "Liste récursivement les fichiers d'un dossier en ignorant .git et node_modules.".into(),
                parameters: schema(json!({ "path": { "type": "string" } }), vec![]),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "grep_search".into(),
                description: "Recherche une expression régulière dans le dépôt et renvoie les lignes avec numéros.".into(),
                parameters: schema(
                    json!({
                        "pattern": { "type": "string" },
                        "path": { "type": "string" }
                    }),
                    vec!["pattern"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "git_status".into(),
                description: "Affiche l'état Git du dossier de travail (branche, fichiers modifiés, indexés et non suivis) en lecture seule.".into(),
                parameters: schema(json!({}), vec![]),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "git_diff".into(),
                description: "Affiche le diff Git du dossier de travail (non indexé par défaut, staged=true pour l'index), éventuellement limité à un chemin, une référence/plage (ex. HEAD~1..HEAD) ou un résumé --stat. Lecture seule, sortie bornée.".into(),
                parameters: schema(
                    json!({
                        "staged": { "type": "boolean", "description": "Diff de l'index (--cached)." },
                        "stat": { "type": "boolean", "description": "Résumé --stat au lieu du diff complet." },
                        "ref": { "type": "string", "description": "Référence ou plage Git (ex. HEAD~1..HEAD), sans option." },
                        "path": { "type": "string", "description": "Limite le diff à ce chemin relatif." },
                        "max_lines": { "type": "number", "description": "Lignes maximales affichées (10–1500, défaut 300)." }
                    }),
                    vec![],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "git_log".into(),
                description: "Liste les derniers commits du dépôt Git (hash court, date, sujet), avec limite, référence et filtre de chemin optionnels. Lecture seule.".into(),
                parameters: schema(
                    json!({
                        "limit": { "type": "number", "description": "Nombre de commits (1–100, défaut 10)." },
                        "ref": { "type": "string", "description": "Référence Git à partir de laquelle remonter." },
                        "path": { "type": "string", "description": "Limite l'historique à ce chemin relatif." }
                    }),
                    vec![],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "git_commit".into(),
                description: "Crée un commit Git dans le dossier de travail (message obligatoire ; add_all=true indexe toutes les modifications avant commit). Approbation requise.".into(),
                parameters: schema(
                    json!({
                        "message": { "type": "string", "description": "Message de commit." },
                        "add_all": { "type": "boolean", "description": "Indexer toutes les modifications avant le commit (défaut true)." }
                    }),
                    vec!["message"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "git_branch".into(),
                description: "Gère les branches Git : action=list (défaut, lecture seule), create (name requis) ou switch (name requis). Approbation requise.".into(),
                parameters: schema(
                    json!({
                        "action": { "type": "string", "enum": ["list", "create", "switch"], "description": "Action sur les branches (défaut list)." },
                        "name": { "type": "string", "description": "Nom de branche pour create/switch." }
                    }),
                    vec![],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "git_stash".into(),
                description: "Gère le stash Git : action=list (défaut), push (message et include_untracked optionnels), pop ou apply. Approbation requise.".into(),
                parameters: schema(
                    json!({
                        "action": { "type": "string", "enum": ["list", "push", "pop", "apply"], "description": "Action stash (défaut list)." },
                        "message": { "type": "string", "description": "Message du stash pour push." },
                        "include_untracked": { "type": "boolean", "description": "Inclure les fichiers non suivis (-u) pour push." }
                    }),
                    vec![],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "apply_patch".into(),
                description: "Applique un patch unifié multi-fichiers de façon atomique (modifications, ajouts /dev/null, suppressions /dev/null) dans le dossier de travail : dry_run=true pour valider sans écrire, rollback automatique en cas d'échec d'écriture. Approbation requise.".into(),
                parameters: schema(
                    json!({
                        "patch": { "type": "string", "description": "Diff unifié (format git standard avec hunks @@)." },
                        "dry_run": { "type": "boolean", "description": "Valider et planifier sans écrire les fichiers." }
                    }),
                    vec!["patch"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "run_tests".into(),
                description: "Détecte la commande de test du projet (Cargo, pnpm/npm/yarn, pytest, go test) ou utilise command, l'exécute dans le bac à sable et renvoie un résumé structuré (réussite/échec, compteurs, code de sortie, extrait). Approbation requise.".into(),
                parameters: schema(
                    json!({
                        "command": { "type": "string", "description": "Commande de test explicite (sinon détection automatique)." },
                        "timeout": { "type": "number", "description": "Délai maximal en secondes (5–600, défaut 120)." }
                    }),
                    vec![],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "code_index".into(),
                description: "Indexe syntaxiquement un dépôt avec Tree-sitter (Rust, Python, JavaScript/TypeScript/TSX, Go, Java, Ruby, C, C++, Bash) : symboles (fonctions, méthodes, classes, structs, traits, types, constantes), imports et appels stockés dans SQLite. Indexation incrémentale (mtime/taille) ; force=true pour tout réindexer. Permet ensuite code_search de naviguer par symbole sans relire les fichiers entiers.".into(),
                parameters: schema(
                    json!({
                        "path": {
                            "type": "string",
                            "description": "Dossier/dépôt à indexer (défaut : dossier de travail courant ou worktree du sous-agent)."
                        },
                        "force": {
                            "type": "boolean",
                            "description": "Réindexer tous les fichiers même inchangés (défaut false)."
                        }
                    }),
                    vec![],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "code_search".into(),
                description: "Recherche dans l'index syntaxique Tree-sitter : symboles par nom/qualifié/signature (kind optionnel : function, method, class, struct, trait, interface, enum, type, constant, module, macro), ou relations (relation=callers|callees pour le graphe d'appels, relation=impact pour les appelants transitifs avec profondeur, relation=context pour définitions + appelants + appelés + imports, relation=semantic pour une recherche sémantique locale (embeddings persistés), relation=ask pour une synthèse « Ask the repo » (symboles pertinents + appelants/appelés + tests probablement impactés), relation=imports, relation=snippet pour extraire le code source borné des meilleurs symboles sans relire le fichier, relation=file pour le plan d'un fichier indexé : symboles, imports et appels, relation=references pour les usages et définitions d'un identifiant avec leur symbole englobant). Si le dépôt Git courant n'est pas encore indexé, il est indexé automatiquement avant la recherche. Renvoie fichier:ligne, kind et signature pour éviter de lire des fichiers entiers.".into(),
                parameters: schema(
                    json!({
                        "query": {
                            "type": "string",
                            "description": "Nom, fragment de nom qualifié ou module importé à rechercher."
                        },
                        "kind": {
                            "type": "string",
                            "description": "Filtre optionnel sur le type de symbole (function, method, class, struct, trait, interface, enum, type, constant, module, macro)."
                        },
                        "relation": {
                            "type": "string",
                            "enum": ["symbols", "callers", "callees", "impact", "context", "semantic", "ask", "imports", "snippet", "file", "references"],
                            "description": "symbols par défaut ; callers/callees pour les appels ; impact pour les appelants transitifs (analyse d'impact) ; context pour le contexte complet d'un symbole ; semantic pour la recherche sémantique locale ; ask pour la synthèse « Ask the repo » ; imports pour les imports ; snippet pour le code source borné des symboles ; file pour le plan d'un fichier (symboles, imports, appels) ; references pour les usages/définitions d'un identifiant."
                        },
                        "depth": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 5,
                            "description": "Profondeur maximale pour relation=impact (défaut 3, max 5)."
                        },
                        "max_lines": {
                            "type": "integer",
                            "minimum": 5,
                            "maximum": 120,
                            "description": "Nombre maximal de lignes source par symbole pour relation=snippet (défaut 40, max 120)."
                        },
                        "root": {
                            "type": "string",
                            "description": "Racine indexée (défaut : dossier de travail courant)."
                        },
                        "limit": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 100,
                            "description": "Nombre maximum de résultats (défaut 25)."
                        }
                    }),
                    vec!["query"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "edit_file".into(),
                description: "Remplace une chaîne exacte et unique dans un fichier (approbation requise).".into(),
                parameters: schema(
                    json!({
                        "path": { "type": "string" },
                        "old_string": { "type": "string" },
                        "new_string": { "type": "string" }
                    }),
                    vec!["path", "old_string", "new_string"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "write_file".into(),
                description: "Écrit un fichier texte (approbation requise).".into(),
                parameters: schema(
                    json!({
                        "path": { "type": "string" },
                        "content": { "type": "string" }
                    }),
                    vec!["path", "content"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "directory_tree".into(),
                description: "Affiche l'arborescence d'un dossier (profondeur limitée, .git et node_modules ignorés).".into(),
                parameters: schema(
                    json!({
                        "path": { "type": "string" },
                        "max_depth": { "type": "number" }
                    }),
                    vec![],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "find_file".into(),
                description: "Cherche des fichiers par nom (insensible à la casse) dans un dossier, avec limite de résultats.".into(),
                parameters: schema(
                    json!({
                        "name": { "type": "string" },
                        "path": { "type": "string" },
                        "limit": { "type": "number" }
                    }),
                    vec!["name"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "count_lines".into(),
                description: "Compte lignes, lignes vides et caractères d'un fichier texte.".into(),
                parameters: schema(
                    json!({ "path": { "type": "string" } }),
                    vec!["path"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "list_processes".into(),
                description: "Liste les processus système (nom, PID, CPU, mémoire) triés par CPU (lecture seule).".into(),
                parameters: schema(json!({ "limit": { "type": "number" } }), vec![]),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "http_request".into(),
                description: "Requête HTTP GET explicite (JSON/texte) vers une URL, avec corps tronqué ; approbation requise.".into(),
                parameters: schema(
                    json!({
                        "url": { "type": "string" },
                        "max_chars": { "type": "number" }
                    }),
                    vec!["url"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "append_file".into(),
                description: "Ajoute du texte à la fin d'un fichier sans écraser l'existant (approbation requise).".into(),
                parameters: schema(
                    json!({
                        "path": { "type": "string" },
                        "content": { "type": "string" }
                    }),
                    vec!["path", "content"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "run_shell".into(),
                description: "Exécute une commande shell sandboxée ; SAFE/WRITE direct, DESTRUCTIVE confirmée, PRIVILEGED bloquée. Important : dans ce bac à sable, HOME pointe sur le dossier de travail et le vrai dossier personnel n'est pas monté.".into(),
                parameters: schema(json!({ "command": { "type": "string" } }), vec!["command"]),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "run_command".into(),
                description: "Exécute une commande shell dans le bac à sable bwrap (réseau coupé, racines = dossier de travail) ; SAFE/WRITE direct, DESTRUCTIVE confirmée, PRIVILEGED bloquée. unsandboxed=true exige une approbation persistante explicite et est journalisé privileged. Timeout 120 s par défaut. Important : dans ce bac à sable, HOME pointe sur le dossier de travail et le vrai dossier personnel n'est pas monté ; ne cherche pas à modifier les configs utilisateur ou glm.db par shell.".into(),
                parameters: schema(
                    json!({
                        "command": { "type": "string" },
                        "cwd": { "type": "string" },
                        "timeout": { "type": "number" },
                        "unsandboxed": {
                            "type": "boolean",
                            "description": "Exécution hors sandbox, refusée sauf approbation persistante explicite."
                        }
                    }),
                    vec!["command"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "save_memory".into(),
                description: "Enregistre une mémoire durable : kind=project|user|lesson, content.".into(),
                parameters: schema(
                    json!({
                        "kind": { "type": "string" },
                        "content": { "type": "string" }
                    }),
                    vec!["kind", "content"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "rollback_to_checkpoint".into(),
                description: "Restaure le dépôt au dernier checkpoint Git de la session (approbation requise).".into(),
                parameters: schema(json!({}), vec![]),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "spawn_subagent".into(),
                description: "Lance un sous-agent isolé sur un worktree avec sa propre mission, un rôle optionnel (template), un profil optionnel (prompt, modèle, outils) et un budget propre. Rôles prédéfinis : dev-senior, qa-tests, relecteur-code, securite-app, refactorisation, devops, doc-tech, data-analyst, veille-web, architecte. Le template est prioritaire sur le profil.".into(),
                parameters: schema(
                    json!({
                        "task_description": { "type": "string" },
                        "worktree_path": { "type": "string" },
                        "profile": { "type": "string" },
                        "template": {
                            "type": "string",
                            "description": "Identifiant d'un rôle de sous-agent (ex. dev-senior, qa-tests, relecteur-code)."
                        }
                    }),
                    vec!["task_description", "worktree_path"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "plan_mission".into(),
                description: "Décompose une mission complexe en DAG de tâches avec le planificateur de la flotte : rôles de sous-agents, dépendances, périmètre et critères d'acceptation. À appeler avant une mission multi-étapes. Le plan renvoyé doit ensuite être exécuté avec un worktree de mission, `spawn_subagent` (template = agent_id) et `wait_subagent`, puis vérifié avec `verify_mission`.".into(),
                parameters: schema(
                    json!({
                        "mission": {
                            "type": "string",
                            "description": "Objectif complet et vérifiable de la mission."
                        },
                        "constraints": {
                            "type": "string",
                            "description": "Contraintes utiles au planificateur : périmètre, technologies, budget de tâches, surtout ne pas toucher à certains fichiers."
                        }
                    }),
                    vec!["mission"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "verify_mission".into(),
                description: "Vérifie explicitement qu'une mission et ses critères d'acceptation sont satisfaits à partir des rapports/diffs des sous-agents, d'un diff de worktree et/ou de notes de tests. À appeler après l'exécution. Retourne un verdict structuré PASS/FAIL avec constats bloquants et éléments manquants ; ne suppose jamais qu'une action non prouvée a réussi.".into(),
                parameters: schema(
                    json!({
                        "mission": {
                            "type": "string",
                            "description": "Objectif de la mission."
                        },
                        "acceptance": {
                            "type": "string",
                            "description": "Critères d'acceptation vérifiables."
                        },
                        "subagent_ids": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "Identifiants des sous-agents à prendre en compte ; leurs rapports et diffs sont lus automatiquement."
                        },
                        "worktree_path": {
                            "type": "string",
                            "description": "Worktree de mission dont le diff consolidé doit être vérifié."
                        },
                        "notes": {
                            "type": "string",
                            "description": "Notes complémentaires, par exemple des résultats de tests réellement exécutés."
                        }
                    }),
                    vec!["mission", "acceptance"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "run_mission".into(),
                description: "Planifie et exécute une mission multi-étapes en arrière-plan avec le scheduler interne : DAG, tâches indépendantes exécutées en parallèle dans des worktrees isolés (bornées par le parallélisme des sous-agents), rôles de sous-agents, intégration sérialisée des dépendances sur une branche de mission, persistance et reprise après redémarrage. Retourne immédiatement un mission_id ; suis-la avec mission_status ou wait_mission. La vérification est fail-closed : une commande de test déterministe (verify_command ou le réglage fleet.testCommand) est exécutée dans le worktree d'intégration avant le verdict LLM. Préfère cet outil à plan_mission + spawn_subagent pour une exécution automatique. Un plafond `budget_usd` optionnel arrête la mission si le coût cumulé est atteint.".into(),
                parameters: schema(
                    json!({
                        "mission": {
                            "type": "string",
                            "description": "Objectif complet et vérifiable de la mission."
                        },
                        "acceptance": {
                            "type": "string",
                            "description": "Critères d'acceptation vérifiables du résultat final."
                        },
                        "constraints": {
                            "type": "string",
                            "description": "Contraintes utiles au planificateur : périmètre, technologies, fichiers à ne pas modifier."
                        },
                        "verify_command": {
                            "type": "string",
                            "description": "Commande de test/build/lint déterministe exécutée dans le worktree d'intégration. Le marqueur {impacted_tests} est remplacé par les tests probablement impactés par le diff (échappés shell). Si absente, le réglage fleet.testCommand est utilisé."
                        },
                        "budget_usd": {
                            "type": "number",
                            "minimum": 0.01,
                            "description": "Plafond budgétaire optionnel en USD pour cette mission ; la mission s'arrête proprement dès que le coût cumulé l'atteint."
                        }
                    }),
                    vec!["mission", "acceptance"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "mission_status".into(),
                description: "Retourne l'état d'une mission interne : progression des tâches, worktree/branche d'intégration, vérification déterministe, verdict et rapport final.".into(),
                parameters: schema(
                    json!({
                        "mission_id": {
                            "type": "string",
                            "description": "Identifiant retourné par run_mission."
                        }
                    }),
                    vec!["mission_id"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "wait_mission".into(),
                description: "Attend la fin d'une mission interne (ou le délai demandé) et retourne son état et son rapport. À appeler après run_mission si l'utilisateur attend le résultat ; peut être rappelé tant que la mission n'est pas terminée.".into(),
                parameters: schema(
                    json!({
                        "mission_id": {
                            "type": "string",
                            "description": "Identifiant retourné par run_mission."
                        },
                        "timeout": {
                            "type": "number",
                            "description": "Délai d'attente en secondes (1 à 600, défaut 300)."
                        }
                    }),
                    vec!["mission_id"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "list_missions".into(),
                description: "Liste les missions internes récentes, y compris celles qui sont en cours ou reprises après un redémarrage, avec leur statut et leur progression.".into(),
                parameters: schema(json!({}), vec![]),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "consult_bot".into(),
                description: "Consultation rapide et optionnelle d'un rôle expert (bot compagnon / Dot) : un seul appel court au modèle actif, sans outils, sans boucle et sans sous-agent. Le rôle renvoie un avis ciblé immédiatement exploitable. À utiliser seulement pour un avis spécialisé ponctuel ; ne délègue jamais une tâche complète : fais le travail directement toi-même. N'appelle pas ce rôle pour une demande triviale ni pour te consulter toi-même.".into(),
                parameters: schema(
                    json!({
                        "bot": {
                            "type": "string",
                            "description": "Identifiant ou nom du rôle expert (ex. sql, designer, securite, redacteur, devops, researcher, coder)."
                        },
                        "task": {
                            "type": "string",
                            "description": "Question ou point précis sur lequel demander l'avis du rôle."
                        }
                    }),
                    vec!["bot", "task"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "wait_subagent".into(),
                description: "Attend une tâche de code en arrière-plan et renvoie son rapport final avec son diff Git.".into(),
                parameters: schema(
                    json!({
                        "subagent_id": { "type": "string" },
                        "timeout": { "type": "number" }
                    }),
                    vec!["subagent_id"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "subagent_status".into(),
                description: "Renvoie l'état, les logs et le rapport d'un sous-agent.".into(),
                parameters: schema(json!({ "subagent_id": { "type": "string" } }), vec!["subagent_id"]),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "cancel_subagent".into(),
                description: "Arrête un sous-agent sans interrompre l'orchestrateur principal.".into(),
                parameters: schema(json!({ "subagent_id": { "type": "string" } }), vec!["subagent_id"]),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "create_worktree".into(),
                description: "Crée une branche et un worktree Git isolé pour une expérience risquée.".into(),
                parameters: schema(
                    json!({
                        "repo": { "type": "string" },
                        "name": { "type": "string" }
                    }),
                    vec![],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "merge_worktree".into(),
                description: "Fusionne une branche/worktree expérimentale dans le dépôt principal (approbation requise).".into(),
                parameters: schema(
                    json!({
                        "repo": { "type": "string" },
                        "branch": { "type": "string" },
                        "message": { "type": "string" }
                    }),
                    vec!["branch"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "remove_worktree".into(),
                description: "Supprime un worktree expérimental et sa branche (approbation requise).".into(),
                parameters: schema(
                    json!({
                        "repo": { "type": "string" },
                        "path": { "type": "string" },
                        "branch": { "type": "string" }
                    }),
                    vec!["path"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "browser_navigate".into(),
                description: "Ouvre une URL dans le navigateur Playwright et l'affiche dans l'aperçu.".into(),
                parameters: schema(json!({ "url": { "type": "string" } }), vec!["url"]),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "browser_click".into(),
                description: "Clique sur un élément de la page via un sélecteur CSS (approbation requise).".into(),
                parameters: schema(json!({ "selector": { "type": "string" } }), vec!["selector"]),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "browser_screenshot".into(),
                description: "Prend une capture de la page courante avec Playwright.".into(),
                parameters: schema(json!({}), vec![]),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "browser_evaluate".into(),
                description: "Évalue une expression JavaScript dans la page courante (ex. document.title) — approbation requise.".into(),
                parameters: schema(
                    json!({ "expression": { "type": "string" } }),
                    vec!["expression"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "browser_get_console_logs".into(),
                description: "Récupère les erreurs console de la page courante (Playwright).".into(),
                parameters: schema(json!({}), vec![]),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "run_in_background".into(),
                description: "Lance une commande shell longue en arrière-plan (sandbox) et rend la main immédiatement. La tâche est suivie dans Mission Control.".into(),
                parameters: schema(
                    json!({
                        "command": { "type": "string" },
                        "task_name": { "type": "string" }
                    }),
                    vec!["command", "task_name"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "check_background_task".into(),
                description: "Renvoie l'état, les logs et le code de sortie d'une tâche d'arrière-plan.".into(),
                parameters: schema(
                    json!({ "task_name": { "type": "string" } }),
                    vec!["task_name"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "web_search".into(),
                description: "Cherche sur le web via l'API DeepSeek Search (/v1/tools/search) avec repli SearXNG, Tavily ou Brave. Renvoie titre, URL, date, extrait, résumé et score. Lecture seule (SAFE).".into(),
                parameters: schema(
                    json!({
                        "query": { "type": "string" },
                        "count": { "type": "number" },
                        "need_content": { "type": "boolean" },
                        "ori_question": { "type": "string" }
                    }),
                    vec!["query"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "web_fetch".into(),
                description: "Lit une page web publique http(s) et renvoie titre, URL et contenu Markdown/texte tronqué (API DeepSeek Fetch, sinon extraction locale). Les adresses locales/privées sont bloquées (anti-SSRF). Approbation réseau requise.".into(),
                parameters: schema(
                    json!({
                        "url": { "type": "string" },
                        "max_chars": { "type": "number" }
                    }),
                    vec!["url"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "rag_search".into(),
                description: "Cherche dans la bibliothèque de documents indexés (PDF, DOCX, EPUB, HTML, texte) et renvoie les passages pertinents avec fichier, page/section et score. Lecture seule.".into(),
                parameters: schema(
                    json!({
                        "query": { "type": "string" },
                        "top_k": { "type": "number" },
                        "collection": {
                            "type": "string",
                            "description": "Collection optionnelle pour restreindre la recherche (par défaut la collection RAG configurée)."
                        }
                    }),
                    vec!["query"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "ocr".into(),
                description: "Extrait le texte d'une image avec tesseract (langues par défaut fra+eng, paramétrables). Lecture seule.".into(),
                parameters: schema(
                    json!({
                        "image_path": { "type": "string" },
                        "lang": { "type": "string" }
                    }),
                    vec!["image_path"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "generate_image".into(),
                description: "Génère une image avec le provider configuré (ComfyUI/A1111 en local, OpenAI/Gemini/OpenRouter en cloud opt-in), l'enregistre dans la galerie et renvoie le chemin du PNG. Un preset réseaux sociaux (catalogue Galerie) impose les dimensions exactes et les métadonnées de plateforme.".into(),
                parameters: schema(
                    json!({
                        "prompt": { "type": "string" },
                        "size": { "type": "number" },
                        "preset": {
                            "type": "string",
                            "description": "Identifiant du catalogue de formats réseaux sociaux (prioritaire sur size).",
                            "enum": crate::images::preset_ids()
                        },
                        "anchor": {
                            "type": "string",
                            "enum": ["center", "top", "bottom"]
                        }
                    }),
                    vec!["prompt"],
                ),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "fetch_url".into(),
                description: "Alias déprécié de web_fetch : lit une page web publique http(s) et renvoie son Markdown/texte tronqué (approbation réseau requise, anti-SSRF).".into(),
                parameters: schema(
                    json!({
                        "url": { "type": "string" },
                        "max_chars": { "type": "number" }
                    }),
                    vec!["url"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "screenshot".into(),
                description: "Computer Use — capture d'écran Wayland (Spectacle sous KDE Plasma/BigLinux, grim sous Hyprland/wlroots) dans un fichier (approbation requise, Computer Use activé)."
                    .into(),
                parameters: schema(json!({ "path": { "type": "string" } }), vec![]),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "cursor_move".into(),
                description: "Computer Use — déplace le curseur Wayland aux coordonnées x, y (wlrctl sous wlroots, ydotool sous KDE Plasma ; approbation requise).".into(),
                parameters: schema(
                    json!({
                        "x": { "type": "number" },
                        "y": { "type": "number" }
                    }),
                    vec!["x", "y"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "click".into(),
                description: "Computer Use — clic souris Wayland (wlrctl sous wlroots, ydotool sous KDE Plasma ; button: left|right|middle, approbation requise).".into(),
                parameters: schema(
                    json!({ "button": { "type": "string" } }),
                    vec![],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "type_text".into(),
                description: "Computer Use — saisit du texte sur Wayland (wtype sous wlroots, ydotool sous KDE Plasma ; approbation requise).".into(),
                parameters: schema(json!({ "text": { "type": "string" } }), vec!["text"]),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "press_key".into(),
                description: "Computer Use — envoie une combinaison de touches sur Wayland (ydotool sous KDE Plasma, wtype sous wlroots), par exemple `enter`, `tab`, `escape`, `ctrl+l`, `ctrl+shift+t` ou `f5` (approbation requise).".into(),
                parameters: schema(
                    json!({
                        "key": {
                            "type": "string",
                            "description": "Touche ou combinaison séparée par +, ex. enter, tab, ctrl+l, ctrl+shift+t."
                        }
                    }),
                    vec!["key"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
    ];

    if let Ok(skills) = crate::skills::list_skills() {
        for skill in skills {
            tools.push(ToolSpec {
                definition: ToolDefinition {
                    name: format!("skill__{}", skill.id),
                    description: format!("Compétence « {} » : {}", skill.name, skill.description),
                    parameters: schema(json!({}), vec![]),
                },
                requires_approval: false,
                mcp: None,
                connection: None,
            });
        }
    }

    tools.push(ToolSpec {
        definition: ToolDefinition {
            name: "glm_prompt_list".into(),
            description: "Liste les prompts MCP (prompts/list) exposés par un serveur MCP connecté (approbation requise).".into(),
            parameters: schema(
                json!({ "server_id": { "type": "string" } }),
                vec!["server_id"],
            ),
        },
        requires_approval: true,
        mcp: None,
        connection: None,
    });
    tools.push(ToolSpec {
        definition: ToolDefinition {
            name: "glm_resource_read".into(),
            description: "Lit une ressource MCP (resources/read) d'un serveur connecté à partir de son URI (approbation requise).".into(),
            parameters: schema(
                json!({
                    "server_id": { "type": "string" },
                    "uri": { "type": "string" }
                }),
                vec!["server_id", "uri"],
            ),
        },
        requires_approval: true,
        mcp: None,
        connection: None,
    });

    for (server_id, server_tools) in state.mcp.tools() {
        for tool in server_tools {
            let read_only = mcp_tool_is_read_only(&tool);
            tools.push(ToolSpec {
                definition: ToolDefinition {
                    name: format!("mcp__{server_id}__{}", tool.name),
                    description: format!("MCP {server_id} : {}", tool.description),
                    parameters: tool.input_schema,
                },
                requires_approval: !read_only,
                mcp: Some((server_id.clone(), tool.name)),
                connection: None,
            });
        }
    }

    for (id, capability) in state.connections.tool_specs() {
        let name = format!("connection_{}_{}", id.as_str(), capability.as_str());
        tools.push(ToolSpec {
            definition: ToolDefinition {
                name,
                description: format!(
                    "Connecteur {} : {}. Lecture seule par défaut ; les envois nécessitent l'autorisation du connecteur et une approbation.",
                    id.label(),
                    capability.as_str()
                ),
                parameters: schema(
                    json!({
                        "channel": { "type": "string" },
                        "text": { "type": "string" },
                        "query": { "type": "string" },
                        "to": { "type": "string" },
                        "subject": { "type": "string" },
                        "title": { "type": "string" },
                        "start": { "type": "string" },
                        "end": { "type": "string" },
                        "path": { "type": "string" },
                        "repo": { "type": "string" },
                        "parent": { "type": "string" },
                        "id": { "type": "string" },
                        "category": { "type": "string" },
                        "team": { "type": "string" },
                        "team_id": { "type": "string" },
                        "teamId": { "type": "string" },
                        "limit": { "type": "number" }
                    }),
                    vec![],
                ),
            },
            requires_approval: capability.requires_approval(),
            mcp: None,
            connection: Some((id, capability)),
        });
    }

    tools
}

/// Registre d'outils fraîchement construit (tests, commandes d'inspection).
#[cfg(test)]
pub fn definitions(state: &AppState) -> Vec<ToolSpec> {
    build_definitions(state)
}

fn skills_metadata_fingerprint(hasher: &mut std::collections::hash_map::DefaultHasher) {
    use std::hash::Hash;
    let root = crate::skills::skills_root();
    let mut entries: Vec<(std::path::PathBuf, u64, i128)> = Vec::new();
    if let Ok(read) = std::fs::read_dir(&root) {
        for entry in read.flatten() {
            let file = entry.path().join("SKILL.md");
            if let Ok(metadata) = std::fs::metadata(&file) {
                let modified = metadata
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|duration| duration.as_nanos() as i128)
                    .unwrap_or(0);
                entries.push((file, metadata.len(), modified));
            }
        }
    }
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    for (path, length, modified) in entries {
        path.hash(hasher);
        length.hash(hasher);
        modified.hash(hasher);
    }
}

/// Empreinte bon marché du registre : métadonnées des compétences sur disque,
/// outils MCP connectés et connecteurs actifs. Les outils intégrés sont fixes.
fn definitions_fingerprint(state: &AppState) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    "glm-tools-v2".hash(&mut hasher);
    skills_metadata_fingerprint(&mut hasher);
    let mut servers = state.mcp.tools();
    servers.sort_by(|left, right| left.0.cmp(&right.0));
    for (id, tools) in servers {
        id.hash(&mut hasher);
        for tool in tools {
            tool.name.hash(&mut hasher);
            tool.description.hash(&mut hasher);
            serde_json::to_string(&tool.input_schema)
                .unwrap_or_default()
                .hash(&mut hasher);
            serde_json::to_string(&tool.annotations)
                .unwrap_or_default()
                .hash(&mut hasher);
        }
    }
    let mut connections = state.connections.tool_specs();
    connections.sort_by(|left, right| {
        (left.0.as_str(), left.1.as_str()).cmp(&(right.0.as_str(), right.1.as_str()))
    });
    for (id, capability) in connections {
        id.as_str().hash(&mut hasher);
        capability.as_str().hash(&mut hasher);
    }
    hasher.finish()
}

/// Registre d'outils partagé en cache : évite de reconstruire les schémas
/// JSON, les outils MCP et les compétences à chaque message, à chaque tour du
/// Task Engine et à chaque consultation. L'empreinte invalide le cache dès
/// qu'un serveur MCP, un connecteur ou une compétence change.
pub fn cached_definitions(state: &AppState) -> std::sync::Arc<Vec<ToolSpec>> {
    let fingerprint = definitions_fingerprint(state);
    if let Ok(cache) = state.tool_definitions_cache.lock() {
        if let Some((cached, definitions)) = cache.as_ref() {
            if *cached == fingerprint {
                return definitions.clone();
            }
        }
    }
    let definitions = std::sync::Arc::new(build_definitions(state));
    if let Ok(mut cache) = state.tool_definitions_cache.lock() {
        *cache = Some((fingerprint, definitions.clone()));
    }
    definitions
}
