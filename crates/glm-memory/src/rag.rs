//! Découpage RAG, vecteurs et fusion de classements.
//!
//! Les vecteurs sont stockés en BLOB `f32` little-endian dans SQLite : aucun
//! sqlite-vec n'est requis. Le repli local est un embedding déterministe de
//! tokens/trigrammes, normalisé, utilisé quand le provider est indisponible.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Cible d'un extrait : ~800 tokens estimés (4 caractères par token).
pub const CHUNK_TARGET_CHARS: usize = 3_200;
/// Chevauchement entre extraits consécutifs : 15 % de la cible.
pub const CHUNK_OVERLAP_CHARS: usize = 480;
/// Dimension du repli local déterministe.
pub const LOCAL_EMBEDDING_DIM: usize = 256;
/// Nom du modèle de repli, stocké avec chaque vecteur.
pub const LOCAL_EMBEDDING_MODEL: &str = "local-hash-256";
/// Constante de fusion Reciprocal Rank Fusion.
pub const RRF_K: usize = 60;

/// Extrait de document avec ses métadonnées de citation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextChunk {
    pub content: String,
    pub section: Option<String>,
    pub page: Option<u32>,
    pub start_char: usize,
}

/// Découpe un document en extraits alignés sur les titres et paragraphes.
///
/// - cible d'environ [`CHUNK_TARGET_CHARS`] caractères (~800 tokens) ;
/// - chevauchement de [`CHUNK_OVERLAP_CHARS`] caractères (15 %) ;
/// - une nouvelle section (titre Markdown ou ligne « Page N ») commence un
///   nouvel extrait ;
/// - les sauts de page (`\u{0c}`) sont convertis en métadonnée `page`.
pub fn chunk_document(text: &str) -> Vec<TextChunk> {
    let units = build_units(text);
    if units.is_empty() {
        return Vec::new();
    }

    let mut chunks = Vec::new();
    let mut current = String::new();
    let mut current_section: Option<String> = None;
    let mut current_page: Option<u32> = None;
    let mut current_start = 0usize;
    let mut meta_pending = true;

    for unit in units {
        let heading_break = unit.heading && !current.trim().is_empty();
        let page_break =
            current_page.is_some() && unit.page != current_page && !current.trim().is_empty();
        let size_break = current.chars().count() + unit.text.chars().count() + 1
            > CHUNK_TARGET_CHARS
            && !current.trim().is_empty();

        if heading_break || page_break || size_break {
            push_chunk(
                &mut chunks,
                &current,
                current_section.clone(),
                current_page,
                current_start,
            );
            let overlap = if page_break {
                String::new()
            } else {
                tail_overlap(&current)
            };
            current.clear();
            if !overlap.is_empty() {
                current.push_str(&overlap);
                current.push('\n');
            }
            meta_pending = true;
        }

        if meta_pending {
            current_section = unit.section.clone();
            current_page = unit.page;
            current_start = unit.start_char;
            meta_pending = false;
        }
        current.push_str(unit.text.trim_end());
        current.push('\n');
    }

    push_chunk(
        &mut chunks,
        &current,
        current_section,
        current_page,
        current_start,
    );
    chunks
}

#[derive(Debug)]
struct Unit {
    text: String,
    section: Option<String>,
    page: Option<u32>,
    start_char: usize,
    heading: bool,
}

fn build_units(text: &str) -> Vec<Unit> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut units = Vec::new();
    let mut section: Option<String> = None;
    let mut page = 1u32;
    let mut offset = 0usize;
    let mut paragraph: Vec<String> = Vec::new();
    let mut paragraph_start = 0usize;

    fn flush(
        units: &mut Vec<Unit>,
        paragraph: &mut Vec<String>,
        paragraph_start: usize,
        section: &Option<String>,
        page: u32,
    ) {
        if paragraph.is_empty() {
            return;
        }
        let text = paragraph.join("\n").trim().to_string();
        paragraph.clear();
        if text.is_empty() {
            return;
        }
        for piece in split_long(&text) {
            units.push(Unit {
                text: piece,
                section: section.clone(),
                page: Some(page),
                start_char: paragraph_start,
                heading: false,
            });
        }
    }

    for line in normalized.split_inclusive('\n') {
        let raw = line.trim_end_matches('\n');
        let line_start = offset;
        offset += line.len();

        if raw.contains('\u{0c}') {
            flush(&mut units, &mut paragraph, paragraph_start, &section, page);
            page = page.saturating_add(1);
        }
        let without_formfeed = raw.replace('\u{0c}', "");
        let trimmed = without_formfeed.trim();
        if trimmed.is_empty() {
            flush(&mut units, &mut paragraph, paragraph_start, &section, page);
            continue;
        }

        if let Some(title) = heading_title(trimmed) {
            flush(&mut units, &mut paragraph, paragraph_start, &section, page);
            section = Some(title.clone());
            units.push(Unit {
                text: title.clone(),
                section: Some(title),
                page: Some(page),
                start_char: line_start,
                heading: true,
            });
            continue;
        }

        if paragraph.is_empty() {
            paragraph_start = line_start;
        }
        paragraph.push(trimmed.to_string());
    }

    flush(&mut units, &mut paragraph, paragraph_start, &section, page);
    units
}

/// Détecte un titre Markdown (`#`, `##`…) ou un libellé de page/section
/// produit par l'extraction (PDF, PowerPoint, EPUB).
fn heading_title(line: &str) -> Option<String> {
    let hashes = line
        .chars()
        .take_while(|character| *character == '#')
        .count();
    if (1..=6).contains(&hashes) {
        let rest = line[hashes..].trim();
        if !rest.is_empty() {
            return Some(rest.to_string());
        }
    }
    let lower = line.to_lowercase();
    if (lower.starts_with("page ") || lower.starts_with("diapositive "))
        && line.chars().count() <= 80
    {
        return Some(line.to_string());
    }
    None
}

/// Découpe un paragraphe trop long sur les phrases, puis sur les mots.
fn split_long(text: &str) -> Vec<String> {
    if text.chars().count() <= CHUNK_TARGET_CHARS {
        return vec![text.to_string()];
    }
    let mut pieces = Vec::new();
    let mut current = String::new();
    for sentence in text.split_inclusive(['.', '!', '?', '\n']) {
        if current.chars().count() + sentence.chars().count() > CHUNK_TARGET_CHARS
            && !current.trim().is_empty()
        {
            pieces.push(current.trim().to_string());
            current.clear();
        }
        current.push_str(sentence);
    }
    if !current.trim().is_empty() {
        pieces.push(current.trim().to_string());
    }
    pieces
        .into_iter()
        .flat_map(|piece| {
            if piece.chars().count() <= CHUNK_TARGET_CHARS {
                vec![piece]
            } else {
                hard_split(&piece)
            }
        })
        .collect()
}

fn hard_split(text: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if current.chars().count() + word.chars().count() + 1 > CHUNK_TARGET_CHARS
            && !current.is_empty()
        {
            pieces.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        pieces.push(current);
    }
    pieces
}

/// Fin du texte précédent, coupée sur une frontière de mot.
fn tail_overlap(text: &str) -> String {
    let chars: Vec<char> = text.trim_end().chars().collect();
    if chars.len() <= CHUNK_OVERLAP_CHARS {
        return chars.into_iter().collect();
    }
    let tail: String = chars[chars.len() - CHUNK_OVERLAP_CHARS..].iter().collect();
    match tail.find(char::is_whitespace) {
        Some(index) => tail[index..].trim_start().to_string(),
        None => tail,
    }
}

fn push_chunk(
    chunks: &mut Vec<TextChunk>,
    text: &str,
    section: Option<String>,
    page: Option<u32>,
    start_char: usize,
) {
    let content = text.trim().to_string();
    if content.is_empty() {
        return;
    }
    chunks.push(TextChunk {
        content,
        section,
        page,
        start_char,
    });
}

/// Sérialise un vecteur `f32` en BLOB little-endian.
pub fn vector_to_blob(vector: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(vector.len() * 4);
    for value in vector {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

/// Relit un BLOB `f32` little-endian (les octets incomplets sont ignorés).
#[allow(clippy::chunks_exact_to_as_chunks)]
pub fn blob_to_vector(blob: &[u8]) -> Vec<f32> {
    blob.chunks_exact(4)
        .map(|chunk| {
            let mut bytes = [0u8; 4];
            bytes.copy_from_slice(chunk);
            f32::from_le_bytes(bytes)
        })
        .collect()
}

/// Similarité cosinus entre deux vecteurs (0 si l'un est vide).
pub fn cosine_similarity(left: &[f32], right: &[f32]) -> f32 {
    if left.is_empty() || right.is_empty() {
        return 0.0;
    }
    let length = left.len().min(right.len());
    let mut dot = 0.0f64;
    let mut norm_left = 0.0f64;
    let mut norm_right = 0.0f64;
    for index in 0..length {
        let a = left[index] as f64;
        let b = right[index] as f64;
        dot += a * b;
        norm_left += a * a;
        norm_right += b * b;
    }
    if norm_left == 0.0 || norm_right == 0.0 {
        return 0.0;
    }
    (dot / (norm_left.sqrt() * norm_right.sqrt())) as f32
}

/// Normalise un texte pour l'embedding lexical : minuscules, sans accents.
pub fn normalize_terms(input: &str) -> Vec<String> {
    let mut terms = Vec::new();
    let mut current = String::new();
    for character in input.to_lowercase().chars() {
        let mapped = match character {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
            'ç' => 'c',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' | 'ì' => 'i',
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ÿ' | 'ý' => 'y',
            'ñ' => 'n',
            'œ' => 'o',
            'æ' => 'a',
            other => other,
        };
        if mapped.is_alphanumeric() {
            current.push(mapped);
        } else if !current.is_empty() {
            terms.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        terms.push(current);
    }
    terms
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn add_hashed(vector: &mut [f32], token: &str, weight: f32) {
    let hash = fnv1a(token.as_bytes());
    let index = (hash as usize) % vector.len();
    let sign = if hash & (1 << 63) == 0 { 1.0 } else { -1.0 };
    vector[index] += sign * weight;
}

/// Embedding local déterministe : mots + trigrammes de caractères hachés dans
/// un vecteur de dimension fixe, puis normalisé L2.
pub fn local_embedding(text: &str) -> Vec<f32> {
    let mut vector = vec![0.0f32; LOCAL_EMBEDDING_DIM];
    let terms = normalize_terms(text);
    for term in &terms {
        add_hashed(&mut vector, &format!("w:{term}"), 1.0);
        let chars: Vec<char> = term.chars().collect();
        if chars.len() >= 3 {
            for window in chars.windows(3) {
                let trigram: String = window.iter().collect();
                add_hashed(&mut vector, &format!("t:{trigram}"), 0.35);
            }
        }
    }
    let norm = vector
        .iter()
        .map(|value| (*value as f64) * (*value as f64))
        .sum::<f64>()
        .sqrt();
    if norm > 0.0 {
        for value in &mut vector {
            *value = (*value as f64 / norm) as f32;
        }
    }
    vector
}

/// Fusion Reciprocal Rank Fusion de plusieurs classements.
///
/// Chaque liste est ordonnée du plus pertinent au moins pertinent ; un
/// identifiant absent d'une liste ne reçoit aucun point pour celle-ci.
pub fn reciprocal_rank_fusion(lists: &[Vec<String>], limit: usize) -> Vec<(String, f32)> {
    let mut scores: HashMap<String, f32> = HashMap::new();
    for list in lists {
        for (rank, id) in list.iter().enumerate() {
            *scores.entry(id.clone()).or_insert(0.0) += 1.0 / (RRF_K + rank + 1) as f32;
        }
    }
    let mut fused: Vec<(String, f32)> = scores.into_iter().collect();
    fused.sort_by(|left, right| {
        right
            .1
            .partial_cmp(&left.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.0.cmp(&right.0))
    });
    fused.truncate(limit);
    fused
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_respect_headings_and_size() {
        let mut text = String::from("# Introduction\n\n");
        for _ in 0..80 {
            text.push_str("Ce paragraphe décrit le fonctionnement du système.\n\n");
        }
        text.push_str("## Conclusion\n\nFin du document.");
        let chunks = chunk_document(&text);
        assert!(chunks.len() >= 3);
        assert_eq!(chunks[0].section.as_deref(), Some("Introduction"));
        assert!(chunks.last().unwrap().content.contains("Conclusion"));
        for chunk in &chunks {
            assert!(chunk.content.chars().count() <= CHUNK_TARGET_CHARS + CHUNK_OVERLAP_CHARS + 80);
        }
    }

    #[test]
    fn consecutive_chunks_overlap() {
        let mut text = String::new();
        for index in 0..120 {
            text.push_str(&format!("phrase numéro {index} avec des mots utiles. "));
        }
        let chunks = chunk_document(&text);
        assert!(chunks.len() >= 2);
        let tail: String = chunks[0]
            .content
            .chars()
            .rev()
            .take(80)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let head: String = chunks[1].content.chars().take(600).collect();
        let tail_word = tail.split_whitespace().next().unwrap_or("");
        assert!(!tail_word.is_empty());
        assert!(head.contains(tail_word));
    }

    #[test]
    fn form_feeds_become_page_metadata() {
        let chunks = chunk_document("Première page.\n\u{0c}\nDeuxième page.");
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].page, Some(1));
        assert_eq!(chunks[1].page, Some(2));
        assert!(chunks[1].content.contains("Deuxième page"));
        assert!(!chunks[1].content.contains("Première page"));
    }

    #[test]
    fn page_markers_split_sections() {
        let chunks = chunk_document("## Page 1\n\nAlpha.\n\n## Page 2\n\nBeta.");
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].section.as_deref(), Some("Page 1"));
        assert_eq!(chunks[1].section.as_deref(), Some("Page 2"));
    }

    #[test]
    fn long_paragraph_is_split() {
        let text = "mot ".repeat(CHUNK_TARGET_CHARS);
        let chunks = chunk_document(&text);
        assert!(chunks.len() >= 2);
        assert!(
            chunks
                .iter()
                .all(|chunk| chunk.content.chars().count()
                    <= CHUNK_TARGET_CHARS + CHUNK_OVERLAP_CHARS)
        );
    }

    #[test]
    fn vector_roundtrip_and_cosine() {
        let vector = vec![1.0f32, 2.0, 3.0];
        let blob = vector_to_blob(&vector);
        assert_eq!(blob_to_vector(&blob), vector);
        assert!((cosine_similarity(&[1.0, 0.0], &[1.0, 0.0]) - 1.0).abs() < 1e-6);
        assert!(cosine_similarity(&[1.0, 0.0], &[0.0, 1.0]).abs() < 1e-6);
        assert_eq!(cosine_similarity(&[], &[1.0]), 0.0);
    }

    #[test]
    fn local_embedding_is_deterministic_and_normalized() {
        let first = local_embedding("Le marsupial bondit dans la forêt.");
        let second = local_embedding("Le marsupial bondit dans la forêt.");
        assert_eq!(first, second);
        assert_eq!(first.len(), LOCAL_EMBEDDING_DIM);
        let norm: f32 = first.iter().map(|value| value * value).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-5);
        let other = local_embedding("Le kangourou bondit dans la forêt.");
        assert!(cosine_similarity(&first, &other) > 0.5);
        assert!(cosine_similarity(&first, &local_embedding("zzz qqq xxx")) < 0.8);
    }

    #[test]
    fn rrf_merges_and_orders_rankings() {
        let fts = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let vectors = vec!["b".to_string(), "d".to_string(), "a".to_string()];
        let fused = reciprocal_rank_fusion(&[fts, vectors], 10);
        assert_eq!(fused[0].0, "b");
        assert!(fused.iter().any(|(id, _)| id == "d"));
        assert_eq!(fused.len(), 4);
        assert!(fused[0].1 > fused[3].1);
    }

    #[test]
    fn rrf_respects_limit() {
        let list: Vec<String> = (0..20).map(|index| index.to_string()).collect();
        assert_eq!(reciprocal_rank_fusion(&[list], 5).len(), 5);
    }

    #[test]
    fn rrf_fuses_rankings_from_two_fake_embedding_backends() {
        // Backend 1 (Ollama fake) : classe les extraits sémantiquement proches.
        let ollama: Vec<String> = ["chunk-marsupial", "chunk-oiseau", "chunk-outil"]
            .into_iter()
            .map(str::to_string)
            .collect();
        // Backend 2 (OpenAI-compatible fake) : classement différent, même cible.
        let openai: Vec<String> = ["chunk-outil", "chunk-marsupial", "chunk-geologie"]
            .into_iter()
            .map(str::to_string)
            .collect();
        let fused = reciprocal_rank_fusion(&[ollama.clone(), openai.clone()], 10);
        assert_eq!(fused[0].0, "chunk-marsupial");
        assert!(fused.iter().any(|(id, _)| id == "chunk-outil"));
        assert!(fused.iter().any(|(id, _)| id == "chunk-geologie"));
        // Le score fusionné d'un extrait présent dans les deux listes est
        // strictement supérieur à celui d'un extrait présent dans une seule.
        let marsupial = fused
            .iter()
            .find(|(id, _)| id == "chunk-marsupial")
            .expect("marsupial")
            .1;
        let oiseau = fused
            .iter()
            .find(|(id, _)| id == "chunk-oiseau")
            .expect("oiseau")
            .1;
        assert!(marsupial > oiseau);
        // Limite et déterminisme de l'ordre.
        let limited = reciprocal_rank_fusion(&[ollama, openai], 2);
        assert_eq!(limited.len(), 2);
        assert_eq!(limited[0].0, "chunk-marsupial");
    }
}
