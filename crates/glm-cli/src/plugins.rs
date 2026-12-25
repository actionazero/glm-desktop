//! `glm plugins list|check|install|remove` : plugins de capacité déclaratifs.

use std::path::PathBuf;
use std::process::ExitCode;

use glm_plugins::{
    default_examples_dir, install_plugin, load_plugin_dir, load_plugins, remove_plugin,
    scaffold_plugin, update_plugin, PluginError, PluginSource,
};

use crate::args::{unknown, Global};
use crate::provider::open_db;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginsCommand {
    List,
    Check(PathBuf),
    Install(PathBuf),
    Update(PathBuf),
    New(String),
    Remove(String),
    Help,
}

pub fn parse_plugins(args: &[String]) -> Result<PluginsCommand, String> {
    let Some(first) = args.first().map(String::as_str) else {
        return Ok(PluginsCommand::Help);
    };
    match first {
        "list" => {
            if args.len() > 1 {
                return Err(unknown(&args[1]));
            }
            Ok(PluginsCommand::List)
        }
        "check" => {
            let path = args
                .get(1)
                .ok_or_else(|| "Usage : glm plugins check <dossier-plugin>".to_string())?;
            if args.len() > 2 {
                return Err(unknown(&args[2]));
            }
            Ok(PluginsCommand::Check(PathBuf::from(path)))
        }
        "install" => {
            let path = args
                .get(1)
                .ok_or_else(|| "Usage : glm plugins install <dossier-plugin>".to_string())?;
            if args.len() > 2 {
                return Err(unknown(&args[2]));
            }
            Ok(PluginsCommand::Install(PathBuf::from(path)))
        }
        "update" => {
            let path = args
                .get(1)
                .ok_or_else(|| "Usage : glm plugins update <dossier-plugin>".to_string())?;
            if args.len() > 2 {
                return Err(unknown(&args[2]));
            }
            Ok(PluginsCommand::Update(PathBuf::from(path)))
        }
        "new" | "scaffold" => {
            let name = args
                .get(1)
                .ok_or_else(|| "Usage : glm plugins new <nom-plugin>".to_string())?;
            if args.len() > 2 {
                return Err(unknown(&args[2]));
            }
            Ok(PluginsCommand::New(name.clone()))
        }
        "remove" => {
            let name = args
                .get(1)
                .ok_or_else(|| "Usage : glm plugins remove <nom>".to_string())?;
            if args.len() > 2 {
                return Err(unknown(&args[2]));
            }
            Ok(PluginsCommand::Remove(name.clone()))
        }
        "help" | "--help" | "-h" => Ok(PluginsCommand::Help),
        other => Err(format!(
            "Commande plugins inconnue : {other}\nUtilisez `glm plugins list|check|install|update|new|remove`."
        )),
    }
}

fn help() {
    println!(
        "Plugins de capacité (déclaratifs, zéro UI)

Usage :
  glm plugins list                 Liste les plugins utilisateur et exemples
  glm plugins check <dossier>      Valide un manifeste plugin.json et ses fichiers
  glm plugins install <dossier>    Installe et enregistre skills + serveurs MCP
  glm plugins update <dossier>     Met à jour un plugin installé (sauvegarde roulante)
  glm plugins new <nom>            Crée un squelette de plugin dans ./<nom>
  glm plugins remove <nom>         Désinstalle un plugin et nettoie skills/MCP

Répertoires scannés : ~/.local/share/glm-desktop/plugins/ et examples/ du dépôt.
Aucun code n'est exécuté au chargement ; voir docs/PLUGIN_GUIDE.md."
    );
}

fn render_plugin(plugin: &glm_plugins::LoadedPlugin) -> String {
    let mut lines = vec![format!(
        "{} {} [{}] — {}",
        plugin.manifest.name,
        plugin.manifest.version,
        plugin.source.as_str(),
        plugin.manifest.description
    )];
    if !plugin.skills.is_empty() {
        lines.push(format!(
            "  skills      : {}",
            plugin
                .skills
                .iter()
                .map(|skill| skill.id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !plugin.manifest.mcp_servers.is_empty() {
        lines.push(format!(
            "  MCP         : {}",
            plugin
                .manifest
                .mcp_servers
                .iter()
                .map(|server| format!("{} ({})", server.id, server.command))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if let Some(ui) = &plugin.manifest.ui {
        lines.push(format!(
            "  UI          : {}",
            ui.views
                .iter()
                .map(|view| view.id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    lines.push(format!(
        "  permissions : {} -> scopes {}",
        if plugin.manifest.permissions.is_empty() {
            "aucune".to_string()
        } else {
            plugin.manifest.permissions.join(", ")
        },
        if plugin.approval_scopes.is_empty() {
            "aucun".to_string()
        } else {
            plugin.approval_scopes.join(", ")
        }
    ));
    lines.join("\n")
}

pub fn run(global: &Global, args: &[String]) -> ExitCode {
    let command = match parse_plugins(args) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    match command {
        PluginsCommand::Help => {
            help();
            ExitCode::SUCCESS
        }
        PluginsCommand::List => {
            let data_dir = glm_core::data_dir();
            let examples = default_examples_dir();
            match load_plugins(&data_dir, examples.as_deref()) {
                Ok(plugins) if plugins.is_empty() => {
                    println!("Aucun plugin trouvé.");
                    ExitCode::SUCCESS
                }
                Ok(plugins) => {
                    for plugin in &plugins {
                        println!("{}", render_plugin(plugin));
                    }
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("Plugins : {error}");
                    ExitCode::FAILURE
                }
            }
        }
        PluginsCommand::Check(path) => match load_plugin_dir(&path, PluginSource::User) {
            Ok(plugin) => {
                println!("{}", render_plugin(&plugin));
                println!("Manifeste valide.");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("Plugin invalide : {error}");
                ExitCode::FAILURE
            }
        },
        PluginsCommand::Install(path) => {
            let db = match open_db(global) {
                Ok(db) => db,
                Err(error) => {
                    eprintln!("{error}");
                    return ExitCode::FAILURE;
                }
            };
            let data_dir = glm_core::data_dir();
            match install_plugin(&path, &data_dir, &db) {
                Ok(plugin) => {
                    println!("{}", render_plugin(&plugin));
                    println!(
                        "Plugin installé et enregistré. Redémarrez GLM Desktop pour connecter ses serveurs MCP."
                    );
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("Installation plugin impossible : {error}");
                    ExitCode::FAILURE
                }
            }
        }
        PluginsCommand::Update(path) => {
            let db = match open_db(global) {
                Ok(db) => db,
                Err(error) => {
                    eprintln!("{error}");
                    return ExitCode::FAILURE;
                }
            };
            let data_dir = glm_core::data_dir();
            match update_plugin(&path, &data_dir, &db) {
                Ok(plugin) => {
                    println!("{}", render_plugin(&plugin));
                    println!(
                        "Plugin mis à jour. Redémarrez GLM Desktop pour recharger ses composants."
                    );
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("Mise à jour plugin impossible : {error}");
                    ExitCode::FAILURE
                }
            }
        }
        PluginsCommand::New(name) => {
            match scaffold_plugin(std::path::Path::new("."), &name) {
                Ok(path) => {
                    println!("Squelette créé : {}", path.display());
                    println!("Complétez plugin.json et SKILL.md, puis validez avec `glm plugins check {}`.", path.display());
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("Création du plugin impossible : {error}");
                    ExitCode::FAILURE
                }
            }
        }
        PluginsCommand::Remove(name) => {
            let db = match open_db(global) {
                Ok(db) => db,
                Err(error) => {
                    eprintln!("{error}");
                    return ExitCode::FAILURE;
                }
            };
            let data_dir = glm_core::data_dir();
            match remove_plugin(&name, &data_dir, &db) {
                Ok(()) => {
                    println!("Plugin « {name} » désinstallé (skills et serveurs MCP nettoyés).");
                    ExitCode::SUCCESS
                }
                Err(PluginError::NotFound(_)) => {
                    eprintln!("Plugin utilisateur introuvable : {name}");
                    ExitCode::FAILURE
                }
                Err(error) => {
                    eprintln!("Désinstallation plugin impossible : {error}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plugin_commands_and_rejects_unknown() {
        assert_eq!(
            parse_plugins(&["list".into()]).expect("list"),
            PluginsCommand::List
        );
        assert_eq!(
            parse_plugins(&["check".into(), "/tmp/p".into()]).expect("check"),
            PluginsCommand::Check(PathBuf::from("/tmp/p"))
        );
        assert_eq!(
            parse_plugins(&["install".into(), "/tmp/p".into()]).expect("install"),
            PluginsCommand::Install(PathBuf::from("/tmp/p"))
        );
        assert_eq!(
            parse_plugins(&["remove".into(), "plugin-hello".into()]).expect("remove"),
            PluginsCommand::Remove("plugin-hello".into())
        );
        assert_eq!(
            parse_plugins(&["update".into(), "/tmp/p".into()]).expect("update"),
            PluginsCommand::Update(PathBuf::from("/tmp/p"))
        );
        assert_eq!(
            parse_plugins(&["new".into(), "mon-plugin".into()]).expect("new"),
            PluginsCommand::New("mon-plugin".into())
        );
        assert!(parse_plugins(&["check".into()]).is_err());
        assert!(parse_plugins(&["remove".into()]).is_err());
        assert!(parse_plugins(&["inconnu".into()]).is_err());
    }
}
