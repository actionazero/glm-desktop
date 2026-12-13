//! Analyse des arguments de la CLI `glm`.

use std::path::PathBuf;

/// Options globales acceptées par toutes les commandes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Global {
    /// Base SQLite alternative (tests, dépannage). Par défaut, celle de l'app.
    pub db: Option<PathBuf>,
}

/// Extrait `--db <chemin>` (ou `--db=<chemin>`) de la liste d'arguments.
pub fn split_global(args: &[String]) -> Result<(Global, Vec<String>), String> {
    let mut global = Global::default();
    let mut rest = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if arg == "--db" {
            let value = args
                .get(index + 1)
                .ok_or_else(|| "--db attend un chemin.".to_string())?;
            global.db = Some(PathBuf::from(value));
            index += 2;
        } else if let Some(value) = arg.strip_prefix("--db=") {
            if value.trim().is_empty() {
                return Err("--db attend un chemin.".into());
            }
            global.db = Some(PathBuf::from(value));
            index += 1;
        } else {
            rest.push(arg.clone());
            index += 1;
        }
    }
    Ok((global, rest))
}

/// Lit la valeur d'une option et avance l'index.
pub fn take_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, String> {
    let value = args
        .get(*index + 1)
        .ok_or_else(|| format!("{flag} attend une valeur."))?;
    *index += 2;
    Ok(value.clone())
}

/// Refuse une option inconnue avec un message cohérent.
pub fn unknown(option: &str) -> String {
    format!("Option inconnue : {option}\nUtilisez `glm help` pour l'aide.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn extracts_the_database_path_anywhere() {
        let (global, rest) = split_global(&args(&[
            "chat",
            "bonjour",
            "--db",
            "/tmp/test.db",
            "--json",
        ]))
        .expect("analyse");
        assert_eq!(global.db, Some(PathBuf::from("/tmp/test.db")));
        assert_eq!(rest, args(&["chat", "bonjour", "--json"]));

        let (global, rest) =
            split_global(&args(&["models", "--db=/tmp/autre.db"])).expect("analyse");
        assert_eq!(global.db, Some(PathBuf::from("/tmp/autre.db")));
        assert_eq!(rest, args(&["models"]));
    }

    #[test]
    fn rejects_a_missing_database_path() {
        assert!(split_global(&args(&["models", "--db"])).is_err());
        assert!(split_global(&args(&["models", "--db="])).is_err());
    }

    #[test]
    fn takes_option_values() {
        let values = args(&["--port", "9000"]);
        let mut index = 0;
        assert_eq!(
            take_value(&values, &mut index, "--port").expect("valeur"),
            "9000"
        );
        assert_eq!(index, 2);
        assert!(take_value(&values, &mut index, "--port").is_err());
    }
}
