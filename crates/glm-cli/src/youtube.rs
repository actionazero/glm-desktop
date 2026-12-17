//! `glm youtube login|status|logout` : connexion OAuth Google Desktop.

use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::sync::Arc;

use chrono::{DateTime, Local};
use glm_memory::Db;
use glm_youtube::{
    begin_loopback_login, clear_secrets, exchange_code, format_expiry, import_client_file,
    store_tokens, token_status, wait_for_loopback_code, DbQuotaStore, Endpoints, OAuthClient,
    OAuthTokenProvider, QuotaLimits, SecretServiceStore, SecretStore, YoutubeClient,
};

use crate::args::{take_value, unknown, Global};
use crate::provider::open_db;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum YoutubeCommand {
    Login { client: PathBuf },
    Status,
    Logout,
    Help,
}

pub fn parse_youtube(args: &[String]) -> Result<YoutubeCommand, String> {
    let Some(first) = args.first().map(String::as_str) else {
        return Ok(YoutubeCommand::Help);
    };
    match first {
        "login" => {
            let mut client: Option<PathBuf> = None;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--client" => {
                        let value = take_value(args, &mut index, "--client")?;
                        client = Some(PathBuf::from(value));
                    }
                    other if other.starts_with("--client=") => {
                        let value = other.trim_start_matches("--client=");
                        if value.trim().is_empty() {
                            return Err("--client attend un chemin.".into());
                        }
                        client = Some(PathBuf::from(value));
                        index += 1;
                    }
                    "--help" | "-h" => return Ok(YoutubeCommand::Help),
                    other => return Err(unknown(other)),
                }
            }
            let client = client.ok_or_else(|| {
                "Usage : glm youtube login --client <chemin/client_oauth_desktop.json>".to_string()
            })?;
            Ok(YoutubeCommand::Login { client })
        }
        "status" => {
            if args.len() > 1 {
                return Err(unknown(&args[1]));
            }
            Ok(YoutubeCommand::Status)
        }
        "logout" => {
            if args.len() > 1 {
                return Err(unknown(&args[1]));
            }
            Ok(YoutubeCommand::Logout)
        }
        "help" | "--help" | "-h" => Ok(YoutubeCommand::Help),
        other => Err(format!(
            "Commande YouTube inconnue : {other}\nUtilisez `glm youtube login --client <fichier.json>`, `glm youtube status` ou `glm youtube logout`."
        )),
    }
}

fn help() {
    println!(
        "YouTube — gestion de la chaîne via l'agent et la CLI

Usage :
  glm youtube login --client <fichier.json>  Importe le client OAuth Desktop et connecte la chaîne
  glm youtube status                         Affiche la chaîne, les scopes et la validité du jeton
  glm youtube logout                         Supprime les jetons et la connexion locale

Le client OAuth et le refresh token sont stockés uniquement dans le Secret Service.
La base SQLite ne contient que les métadonnées non secrètes (chaîne, scopes, date)."
    );
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("Runtime tokio : {error}"))
}

fn open_browser(url: &str) {
    match Command::new("xdg-open")
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(_) => {}
        Err(error) => eprintln!("Ouverture automatique du navigateur impossible ({error})."),
    }
}

fn status_text(db: &Db, store: &dyn SecretStore, now_ms: i64) -> Result<String, String> {
    let account = db
        .get_youtube_account()
        .map_err(|error| error.to_string())?;
    let status = token_status(store, now_ms).map_err(|error| error.to_string())?;
    let mut lines = Vec::new();
    if let Some(account) = account {
        let connected = DateTime::from_timestamp_millis(account.connected_at)
            .map(|utc| {
                utc.with_timezone(&Local)
                    .format("%d/%m/%Y %H:%M")
                    .to_string()
            })
            .unwrap_or_else(|| "date inconnue".into());
        lines.push(format!(
            "Chaîne       : {} ({})",
            account.title, account.channel_id
        ));
        lines.push(format!("Connectée    : {connected}"));
        let scopes = if account.scopes.is_empty() {
            status.scopes.clone()
        } else {
            account.scopes.clone()
        };
        lines.push(format!("Scopes       : {}", scopes.join(", ")));
        lines.push(format!(
            "Client OAuth : {}",
            if status.client_present {
                "✓ configuré"
            } else {
                "✗ absent"
            }
        ));
        lines.push(format!(
            "Refresh token: {}",
            if status.refresh_token_present {
                "✓ présent"
            } else {
                "✗ absent"
            }
        ));
        let access = match (status.access_token_present, status.expires_at_ms) {
            (true, Some(expires)) if !status.expired => {
                format!("✓ valide jusqu'au {}", format_expiry(expires))
            }
            (true, Some(expires)) => format!(
                "! expiré depuis le {} (renouvelé automatiquement au prochain appel)",
                format_expiry(expires)
            ),
            _ => "· absent (renouvelé au prochain appel)".to_string(),
        };
        lines.push(format!("Jeton accès  : {access}"));
        return Ok(lines.join("\n"));
    }
    if status.client_present || status.refresh_token_present {
        lines.push("Aucune chaîne connectée.".to_string());
        lines.push(format!(
            "Client OAuth : {}",
            if status.client_present {
                "✓ configuré"
            } else {
                "✗ absent"
            }
        ));
        lines.push(format!(
            "Refresh token: {}",
            if status.refresh_token_present {
                "✓ présent"
            } else {
                "✗ absent (relancez `glm youtube login --client <fichier.json>`)"
            }
        ));
        return Ok(lines.join("\n"));
    }
    Ok(google_cloud_help())
}

fn google_cloud_help() -> String {
    [
        "Aucune chaîne YouTube connectée.",
        "",
        "Procédure de connexion (une seule fois) :",
        "  1. Créez un projet sur https://console.cloud.google.com/",
        "  2. Activez « YouTube Data API v3 » et « YouTube Analytics API »",
        "  3. Configurez l'écran de consentement OAuth (type Externe, ajoutez votre compte en testeur)",
        "  4. Identifiants → Créer des identifiants → ID client OAuth → Application de bureau",
        "  5. Téléchargez le JSON du client puis lancez :",
        "       glm youtube login --client /chemin/client_oauth_desktop.json",
        "",
        "Scopes demandés : youtube.upload, youtube.force-ssl, yt-analytics.readonly.",
        "Aucun scope monétaire (YouTube Partner) n'est jamais demandé.",
    ]
    .join("\n")
}

pub fn run(global: &Global, args: &[String]) -> ExitCode {
    let command = match parse_youtube(args) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    match command {
        YoutubeCommand::Help => {
            help();
            ExitCode::SUCCESS
        }
        YoutubeCommand::Status => {
            let db = match open_db(global) {
                Ok(db) => db,
                Err(error) => {
                    eprintln!("{error}");
                    return ExitCode::FAILURE;
                }
            };
            let store = SecretServiceStore;
            match status_text(&db, &store, glm_memory::now_ms()) {
                Ok(text) => {
                    println!("{text}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("Statut YouTube : {error}");
                    ExitCode::FAILURE
                }
            }
        }
        YoutubeCommand::Logout => {
            let db = match open_db(global) {
                Ok(db) => db,
                Err(error) => {
                    eprintln!("{error}");
                    return ExitCode::FAILURE;
                }
            };
            let store = SecretServiceStore;
            if let Err(error) = db.clear_youtube_accounts() {
                eprintln!("Base YouTube : {error}");
                return ExitCode::FAILURE;
            }
            if let Err(error) = clear_secrets(&store) {
                eprintln!("Secrets YouTube : {error}");
                return ExitCode::FAILURE;
            }
            println!("YouTube déconnecté : jetons et métadonnées supprimés.");
            ExitCode::SUCCESS
        }
        YoutubeCommand::Login { client } => login(global, &client),
    }
}

fn login(global: &Global, client_path: &std::path::Path) -> ExitCode {
    let store = Arc::new(SecretServiceStore);
    let client: OAuthClient = match import_client_file(client_path, store.as_ref()) {
        Ok(client) => client,
        Err(error) => {
            eprintln!("Import du client OAuth impossible : {error}");
            return ExitCode::FAILURE;
        }
    };
    let db = match open_db(global) {
        Ok(db) => Arc::new(db),
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let runtime = match runtime() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let outcome = runtime.block_on(async {
        let http = reqwest::Client::builder()
            .user_agent(format!("GLM-Desktop/{} (Linux)", glm_core::APP_VERSION))
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .map_err(|error| format!("Client HTTP : {error}"))?;
        let session = begin_loopback_login(&client)
            .await
            .map_err(|error| error.to_string())?;
        let redirect_uri = session.redirect_uri.clone();
        let verifier = session.pkce.verifier.clone();
        let auth_url = session.authorization_url.clone();
        println!("Connexion YouTube — ouverture du navigateur…");
        println!("Si rien ne s'ouvre, visitez :\n{auth_url}\n");
        open_browser(&auth_url);
        let code = wait_for_loopback_code(session)
            .await
            .map_err(|error| error.to_string())?;
        let tokens = exchange_code(
            &http,
            &client,
            &code,
            &verifier,
            &redirect_uri,
            glm_memory::now_ms(),
        )
        .await
        .map_err(|error| error.to_string())?;
        store_tokens(store.as_ref(), &tokens).map_err(|error| error.to_string())?;
        let provider = Arc::new(OAuthTokenProvider::new(
            http.clone(),
            client.clone(),
            store.clone(),
        ));
        let quota_store = Arc::new(DbQuotaStore::new(db.clone()));
        let limits = QuotaLimits::load_from_db(&db);
        let youtube = YoutubeClient::new(
            http,
            Endpoints::default(),
            provider,
            quota_store,
            limits,
        );
        let response = youtube
            .channels_list_mine()
            .await
            .map_err(|error| error.to_string())?;
        let item = response
            .data
            .get("items")
            .and_then(serde_json::Value::as_array)
            .and_then(|items| items.first())
            .ok_or_else(|| {
                "aucune chaîne YouTube trouvée sur ce compte Google (créez une chaîne puis réessayez)"
                    .to_string()
            })?;
        let channel_id = item
            .get("id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string();
        let title = item
            .get("snippet")
            .and_then(|snippet| snippet.get("title"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Ma chaîne")
            .to_string();
        db.save_youtube_account(channel_id.as_str(), &title, &tokens.scopes, glm_memory::now_ms())
            .map_err(|error| format!("Enregistrement de la chaîne : {error}"))?;
        Ok::<_, String>((title, channel_id, tokens.expires_at_ms))
    });
    match outcome {
        Ok((title, channel_id, expires_at_ms)) => {
            println!(
                "YouTube connecté : {title} ({channel_id})\nJeton valide jusqu'au {}.",
                format_expiry(expires_at_ms)
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Connexion YouTube impossible : {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glm_memory::Db;
    use glm_youtube::MemorySecretStore;

    #[test]
    fn parses_login_status_logout_and_requires_client_path() {
        let login = parse_youtube(&["login".into(), "--client".into(), "/tmp/client.json".into()])
            .expect("login");
        assert_eq!(
            login,
            YoutubeCommand::Login {
                client: PathBuf::from("/tmp/client.json")
            }
        );
        assert_eq!(
            parse_youtube(&["login".into(), "--client=/tmp/a.json".into()]).expect("login2"),
            YoutubeCommand::Login {
                client: PathBuf::from("/tmp/a.json")
            }
        );
        assert!(parse_youtube(&["login".into()]).is_err());
        assert_eq!(
            parse_youtube(&["status".into()]).expect("status"),
            YoutubeCommand::Status
        );
        assert_eq!(
            parse_youtube(&["logout".into()]).expect("logout"),
            YoutubeCommand::Logout
        );
        assert!(parse_youtube(&["inconnu".into()]).is_err());
    }

    #[test]
    fn status_without_connection_prints_clear_google_cloud_help() {
        let db = Db::open_in_memory().expect("db");
        let store = MemorySecretStore::new();
        let text = status_text(&db, &store, glm_memory::now_ms()).expect("status");
        assert!(text.contains("Aucune chaîne YouTube connectée"));
        assert!(text.contains("console.cloud.google.com"));
        assert!(text.contains("YouTube Data API v3"));
        assert!(text.contains("YouTube Analytics API"));
        assert!(text.contains("glm youtube login --client"));
        assert!(text.contains("Aucun scope monétaire"));
    }

    #[test]
    fn status_reports_connected_channel_and_token_validity_without_secrets() {
        let db = Db::open_in_memory().expect("db");
        let store = MemorySecretStore::new();
        let scopes = vec!["scope.a".to_string(), "scope.b".to_string()];
        db.save_youtube_account("UC42", "Chaîne démo", &scopes, 1_700_000_000_000)
            .expect("account");
        store.set("youtube/access-token", r#"{"access_token":"secret-token","expires_at_ms":9999999999999,"scopes":["scope.a"]}"#).expect("access");
        let text = status_text(&db, &store, 1_700_000_000_000).expect("status");
        assert!(text.contains("Chaîne démo"));
        assert!(text.contains("UC42"));
        assert!(text.contains("scope.a, scope.b"));
        assert!(text.contains("valide jusqu'au"));
        assert!(!text.contains("secret-token"));
    }
}
