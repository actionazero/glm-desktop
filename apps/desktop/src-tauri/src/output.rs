//! Utilitaires de troncature des sorties d'agents.
//!
//! Les boucles de lecture de sortie (`fleet`, `subagents`, `background`,
//! `automations`) tronquent le tampon à chaque ligne ou jeton reçu. Compter les
//! caractères avec `chars().count()` à chaque fois parcourt tout le tampon : sur
//! une sortie de 150 000 caractères alimentée par petits morceaux, le coût
//! devient quadratique et sature le worker qui lit le flux.
//!
//! [`trim_tail`] est la voie chaude : elle raisonne en octets (un octet majore
//! un caractère, donc la borne mémoire reste garantie) et ne parcourt jamais le
//! tampon en entier. [`keep_last`] garde un comptage exact en caractères pour
//! les résumés, hors boucle de lecture.

/// Ne conserve que les `max_chars / 2` derniers *octets* d'un tampon qui
/// dépasse `max_chars` octets, en coupant sur une frontière de caractère.
///
/// Le test d'entrée est une comparaison de longueur, sans parcours : dans le
/// cas courant (pas de troncature) le tampon n'est pas touché. Chaque
/// troncature ne survient qu'après un ajout d'au moins `max_chars / 2` octets,
/// ce qui rend le coût amorti constant par octet écrit.
pub fn trim_tail(output: &mut String, max_chars: usize) {
    let keep = max_chars / 2;
    if output.len() <= max_chars || keep == 0 {
        return;
    }
    let mut cut = output.len() - keep;
    while cut < output.len() && !output.is_char_boundary(cut) {
        cut += 1;
    }
    output.drain(..cut);
}

/// Renvoie une copie de `text` limitée à ses `keep` derniers caractères.
///
/// Comptage exact en caractères : à réserver aux textes courts (résumés),
/// jamais aux sorties de processus.
pub fn keep_last(text: &str, keep: usize) -> String {
    let count = text.chars().count();
    if count <= keep {
        return text.to_string();
    }
    text.chars().skip(count - keep).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn laisse_intact_un_tampon_court() {
        let mut output = String::from("bonjour");
        trim_tail(&mut output, 40_000);
        assert_eq!(output, "bonjour");
    }

    #[test]
    fn coupe_a_la_moitie_de_la_borne() {
        let mut output = "a".repeat(150_000);
        trim_tail(&mut output, 150_000);
        assert_eq!(output.chars().count(), 150_000);

        let mut output = "a".repeat(150_001);
        trim_tail(&mut output, 150_000);
        assert_eq!(output.chars().count(), 75_000);
    }

    #[test]
    fn respecte_les_frontieres_utf8() {
        let original = "é😀".repeat(60_000); // 2 + 4 octets par motif
        let mut output = original.clone();
        trim_tail(&mut output, 40_000);
        assert!(output.len() <= 40_000);
        assert!(output.chars().all(|c| c == 'é' || c == '😀'));
        assert!(original.ends_with(&output), "le suffixe doit être conservé");
        assert!(output.chars().count() <= 20_000);
    }

    #[test]
    fn conserve_bien_la_fin_du_tampon() {
        let mut output = String::from("debut-");
        output.push_str(&"x".repeat(50_000));
        output.push_str("-fin");
        trim_tail(&mut output, 100);
        assert_eq!(output.chars().count(), 50);
        assert!(output.ends_with("-fin"));
    }

    #[test]
    fn la_troncature_reste_bornee_en_taille() {
        // Simule une sortie alimentée par petits morceaux : la taille finale ne
        // doit jamais dépasser la borne, quel que soit le nombre d'ajouts.
        let mut output = String::new();
        for index in 0..50_000 {
            output.push_str(&format!("ligne {index}\n"));
            trim_tail(&mut output, 4_000);
            assert!(output.len() <= 4_000);
        }
    }

    #[test]
    fn keep_last_est_non_destructif() {
        let text = "z".repeat(1_000);
        let out = keep_last(&text, 100);
        assert_eq!(out.chars().count(), 100);
        assert_eq!(text.chars().count(), 1_000);
        assert_eq!(keep_last("court", 100), "court");
    }
}
