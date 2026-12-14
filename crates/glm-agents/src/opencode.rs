//! Pont MCP vers OpenCode : génère `OPENCODE_CONFIG_CONTENT` pour exposer les
//! outils web de GLM Desktop (`web_search`, `web_fetch`) via le serveur MCP
//! intégré `glm-desktop --mcp`, sans écrire dans le dépôt de l'utilisateur.

use std::path::Path;

use serde_json::{json, Value};

/// Nom du serveur MCP déclaré dans la configuration OpenCode.
pub const OPENCODE_MCP_SERVER: &str = "glm-desktop";
/// Variable d'environnement lue par OpenCode pour sa configuration inline.
pub const OPENCODE_CONFIG_ENV: &str = "OPENCODE_CONFIG_CONTENT";

/// Construit le contenu JSON de configuration OpenCode en fusionnant
/// éventuellement un contenu existant. Le serveur `glm-desktop` est ajouté ou
/// remplacé, avec le protocole MCP historique (2024-11-05) et les outils
/// exposés directement (sans Code Mode).
pub fn opencode_config_content(executable: &Path, existing: Option<&str>) -> String {
    let mut root = existing
        .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    if !root.get("mcp").map(Value::is_object).unwrap_or(false) {
        root["mcp"] = json!({});
    }
    if !root["mcp"]
        .get("servers")
        .map(Value::is_object)
        .unwrap_or(false)
    {
        root["mcp"]["servers"] = json!({});
    }
    root["mcp"]["servers"][OPENCODE_MCP_SERVER] = json!({
        "type": "local",
        "command": [executable.to_string_lossy(), "--mcp"],
        "protocol": "legacy",
        "codemode": false,
    });
    serde_json::to_string(&root).unwrap_or_else(|_| "{}".into())
}

/// Paire `(clé, valeur)` à injecter dans l'environnement du processus OpenCode.
pub fn opencode_bridge_env(executable: &Path, existing: Option<&str>) -> (String, String) {
    (
        OPENCODE_CONFIG_ENV.to_string(),
        opencode_config_content(executable, existing),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declares_the_glm_desktop_mcp_server() {
        let content = opencode_config_content(Path::new("/usr/bin/glm-desktop"), None);
        let value: Value = serde_json::from_str(&content).expect("JSON valide");
        let server = &value["mcp"]["servers"][OPENCODE_MCP_SERVER];
        assert_eq!(server["type"], "local");
        assert_eq!(server["command"], json!(["/usr/bin/glm-desktop", "--mcp"]));
        assert_eq!(server["protocol"], "legacy");
        assert_eq!(server["codemode"], false);
    }

    #[test]
    fn preserves_existing_content_and_other_servers() {
        let existing = r#"{"model":"openai/gpt-5","mcp":{"servers":{"other":{"type":"local","command":["x"]}}}}"#;
        let content = opencode_config_content(Path::new("/opt/glm"), Some(existing));
        let value: Value = serde_json::from_str(&content).expect("JSON valide");
        assert_eq!(value["model"], "openai/gpt-5");
        assert_eq!(value["mcp"]["servers"]["other"]["command"], json!(["x"]));
        assert_eq!(
            value["mcp"]["servers"][OPENCODE_MCP_SERVER]["command"],
            json!(["/opt/glm", "--mcp"])
        );
    }

    #[test]
    fn recovers_from_invalid_existing_content() {
        let content = opencode_config_content(Path::new("/opt/glm"), Some("pas du json"));
        let value: Value = serde_json::from_str(&content).expect("JSON valide");
        assert_eq!(
            value["mcp"]["servers"][OPENCODE_MCP_SERVER]["command"],
            json!(["/opt/glm", "--mcp"])
        );
    }

    #[test]
    fn bridge_env_uses_the_opencode_content_variable() {
        let (key, value) = opencode_bridge_env(Path::new("/opt/glm"), None);
        assert_eq!(key, OPENCODE_CONFIG_ENV);
        assert!(value.contains("glm-desktop"));
    }
}
