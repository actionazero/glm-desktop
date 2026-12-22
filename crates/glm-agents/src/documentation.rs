//! Générateur de `docs/ADAPTERS.md` à partir du registre unique
//! (`builtins()` + `builtin_binding()`).

use crate::adapter::{builtins, AgentSpec, OutputFormat};

fn format_label(format: OutputFormat) -> &'static str {
    format.as_str()
}

fn cell(value: &str) -> String {
    value.replace('|', "\\|").replace('\n', " ")
}

fn render_row(spec: &AgentSpec) -> String {
    let binding = crate::endpoint::builtin_binding(&spec.id);
    let routing = binding
        .as_ref()
        .map(|binding| {
            format!(
                "`{}` — {}",
                binding.mode_label(),
                cell(&binding.injection_summary())
            )
        })
        .unwrap_or_else(|| "non routable".to_string());
    let validation = if spec.validated {
        "Oui (mission réelle)".to_string()
    } else {
        format!(
            "Non (`glm doctor agents --deep` pour sonder `{}`)",
            spec.binary
        )
    };
    format!(
        "| {} | `{}` | `{}` | `{}` | `{}` | {} | {} |",
        cell(&spec.name),
        cell(&spec.id),
        cell(&spec.binary),
        format_label(spec.output_format),
        cell(&spec.template),
        validation,
        routing
    )
}

/// Rend le document complet à partir du registre. Aucun champ n'est maintenu
/// à la main dans `docs/ADAPTERS.md`.
pub fn render_adapters_markdown() -> String {
    let agents = builtins();
    let routable: Vec<&AgentSpec> = agents
        .iter()
        .filter(|spec| spec.endpoint.is_some())
        .collect();
    let validated = agents.iter().filter(|spec| spec.validated).count();
    let non_routable: Vec<&AgentSpec> = agents
        .iter()
        .filter(|spec| spec.endpoint.is_none())
        .collect();

    let mut output = String::new();
    output.push_str("# Adaptateurs d'agents de la Flotte\n\n");
    output.push_str("> Document généré depuis le registre `glm_agents::builtins()` et\n");
    output.push_str(
        "> `endpoint::builtin_binding` — source de vérité unique. Ne pas éditer à la main.\n\n",
    );
    output.push_str(&format!(
        "Synthèse : **{} adaptateurs intégrés**, **{} routables** vers un fournisseur arbitraire, **{} validés** par une mission réelle dans le registre.\n",
        agents.len(),
        routable.len(),
        validated
    ));
    output.push_str("La sonde réelle `glm doctor agents --deep` met à jour un statut persistant par agent (`fleet.agentProbe.<id>`).\n\n");

    output.push_str("## Adaptateurs intégrés\n\n");
    output.push_str(
        "| Agent | id | Binaire | Format | Commande headless | Validation registre | Routage |\n",
    );
    output.push_str("| --- | --- | --- | --- | --- | --- | --- |\n");
    for spec in &agents {
        output.push_str(&render_row(spec));
        output.push('\n');
    }
    output.push('\n');

    output.push_str("## Injection d'endpoint\n\n");
    output.push_str("Chaque liaison utilise la même discipline : clé API transmise par variable d'environnement (`GLM_FLEET_API_KEY` ou variable officielle du CLI), jamais écrite dans un fichier ni dans la base ; fichiers de configuration générés en mode **0600** dans un dossier **0700** ; dossier temporaire supprimé après le run.\n\n");
    output.push_str("| Agent | Mode | Protocoles | Fichiers / variables |\n");
    output.push_str("| --- | --- | --- | --- |\n");
    for spec in &routable {
        let Some(binding) = crate::endpoint::builtin_binding(&spec.id) else {
            continue;
        };
        let protocols = binding
            .capability()
            .protocols
            .iter()
            .map(|protocol| protocol.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        output.push_str(&format!(
            "| {} (`{}`) | `{}` | {} | {} |\n",
            cell(&spec.name),
            spec.id,
            binding.mode_label(),
            protocols,
            binding.injection_summary()
        ));
    }
    output.push('\n');

    if non_routable.is_empty() {
        output.push_str("Tous les adaptateurs intégrés restants exposent une liaison endpoint (aucun agent « compte uniquement »).\n\n");
    } else {
        output.push_str("### Agents non routables\n\n");
        for spec in &non_routable {
            output.push_str(&format!("- **{}** (`{}`)\n", spec.name, spec.id));
        }
        output.push('\n');
    }

    output.push_str("## Sonde profonde (`glm doctor agents --deep`)\n\n");
    output.push_str("Pour chaque binaire détecté, la sonde lance l'adaptateur dans un dossier temporaire avec la mission minimale « crée `.glm-probe` contenant `OK` puis affiche `OK` » (timeout 60 s). Elle vérifie le fichier, la présence de `OK` dans la sortie et capture la forme observée (`plain`, `json`, `ndjson` et nombre de lignes). Le statut persistant est enregistré dans le réglage `fleet.agentProbe.<id>` ; aucune sortie brute ni aucun secret n'est journalisé (les valeurs ressemblant à des secrets sont masquées).\n\n");

    output.push_str("## Adaptateurs retirés\n\n");
    output.push_str("Amp, Cursor CLI, Kiro CLI et Plandex ont été retirés du registre en 2.22.4 : ils exigent une authentification ou un compte éditeur et ne peuvent pas être routés de façon fiable. Aider a été retiré en 2.22.5 et Hermes Agent en 2.22.9. L'ancienne entrée `amazon-q` reste retirée.\n\n");

    output.push_str("## Agents personnalisés\n\n");
    output.push_str("Un agent personnalisé reste un template de commande avec `{{mission}}`, `{{cwd}}` et `{{timeout}}`, un format de sortie (`plain`, `ndjson`, `json`), des variables d'environnement JSON et un endpoint API optionnel injecté en variables standard OpenAI/Anthropic/Gemini. Il est sondable comme les adaptateurs intégrés lorsqu'il est détecté.\n");
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn doc_path() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/ADAPTERS.md")
    }

    #[test]
    fn adapters_doc_is_generated_from_registry() {
        let expected = render_adapters_markdown();
        let actual = std::fs::read_to_string(doc_path()).expect("docs/ADAPTERS.md");
        assert_eq!(
            actual, expected,
            "docs/ADAPTERS.md a divergé du registre : régénérer avec \
             `cargo test -p glm-agents write_adapters_doc -- --ignored`"
        );
    }

    #[test]
    #[ignore = "génère docs/ADAPTERS.md depuis le registre"]
    fn write_adapters_doc() {
        std::fs::write(doc_path(), render_adapters_markdown()).expect("écriture docs/ADAPTERS.md");
    }
}
