//! Extraction de texte des pièces jointes et documents (texte, code, PDF,
//! DOCX, XLSX, PPTX, EPUB, HTML).

use std::io::Read;
use std::path::Path;

use quick_xml::events::Event;
use quick_xml::Reader;

const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_TEXT_CHARS: usize = 400_000;

const TEXT_EXTENSIONS: &[&str] = &[
    "txt", "md", "markdown", "rst", "org", "csv", "tsv", "json", "yaml", "yml", "toml", "ini",
    "conf", "log",
];

const CODE_EXTENSIONS: &[&str] = &[
    "rs", "ts", "tsx", "js", "jsx", "py", "go", "java", "c", "h", "cpp", "hpp", "cs", "rb", "php",
    "sh", "bash", "zsh", "fish", "sql", "html", "css", "scss", "xml", "kt", "swift", "lua", "r",
    "vue", "svelte",
];

const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp", "svg"];

/// Texte extrait avec les métadonnées utiles au corpus RAG.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedText {
    pub kind: String,
    pub text: String,
    pub pages: Option<u32>,
    pub title: Option<String>,
}

pub fn kind_for(extension: &str) -> &'static str {
    let extension = extension.to_lowercase();
    if TEXT_EXTENSIONS.contains(&extension.as_str()) {
        "text"
    } else if extension == "epub" {
        "epub"
    } else if extension == "html" || extension == "htm" || extension == "xhtml" {
        "html"
    } else if CODE_EXTENSIONS.contains(&extension.as_str()) {
        "code"
    } else if extension == "pdf" {
        "pdf"
    } else if extension == "docx" {
        "docx"
    } else if extension == "xlsx" || extension == "xls" || extension == "ods" {
        "spreadsheet"
    } else if extension == "pptx" {
        "slides"
    } else if IMAGE_EXTENSIONS.contains(&extension.as_str()) {
        "image"
    } else {
        "unknown"
    }
}

/// Extrait le texte d'un fichier. Les images sont acceptées mais non lues
/// (la vision arrive au jalon M5).
pub fn extract(path: &Path) -> Result<(String, String), String> {
    extract_with_meta(path).map(|extracted| (extracted.kind, extracted.text))
}

/// Variante enrichie : type, texte, nombre de pages et titre détecté.
pub fn extract_with_meta(path: &Path) -> Result<ExtractedText, String> {
    let metadata = std::fs::metadata(path).map_err(|error| error.to_string())?;
    if metadata.len() > MAX_FILE_BYTES {
        return Err(format!(
            "Fichier trop volumineux ({} Mo, maximum {} Mo).",
            metadata.len() / 1_000_000,
            MAX_FILE_BYTES / 1_000_000
        ));
    }

    let extension = path
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let kind = kind_for(&extension).to_string();
    let fallback = path
        .file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "document".to_string());

    let mut pages = None;
    let mut explicit_title = None;

    let text = match kind.as_str() {
        "text" | "code" => std::fs::read_to_string(path).map_err(|error| error.to_string())?,
        "pdf" => {
            let pages_text = pdf_extract::extract_text_by_pages(path)
                .map_err(|error| format!("PDF : {error}"))?;
            pages = Some(pages_text.len() as u32);
            pages_text.join("\n\n\u{0c}\n\n")
        }
        "docx" => extract_docx(path)?,
        "spreadsheet" => extract_spreadsheet(path)?,
        "slides" => {
            let (text, count) = extract_pptx(path)?;
            pages = Some(count);
            text
        }
        "epub" => {
            let (text, title) = extract_epub(path)?;
            explicit_title = title;
            text
        }
        "html" => {
            let html = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
            explicit_title = html_title(&html);
            extract_html_text(&html)
        }
        "image" => ocr_image(path).unwrap_or_default(),
        _ => {
            return Err(format!(
                "Format « .{extension} » non pris en charge pour l'instant."
            ))
        }
    };

    let truncated: String = text.chars().take(MAX_TEXT_CHARS).collect();
    let title = explicit_title
        .filter(|value| !value.trim().is_empty())
        .or_else(|| detect_title(&truncated))
        .or_else(|| {
            if fallback.trim().is_empty() {
                None
            } else {
                Some(fallback.clone())
            }
        });
    Ok(ExtractedText {
        kind,
        text: truncated,
        pages,
        title,
    })
}

/// Premier titre Markdown du texte, sinon première ligne courte (titres PDF).
fn detect_title(text: &str) -> Option<String> {
    for line in text.lines().take(80) {
        if let Some(title) = heading_title(line.trim()) {
            return Some(title);
        }
    }
    let first = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let words = first.split_whitespace().count();
    if first.chars().count() <= 100
        && words <= 15
        && !matches!(first.chars().last(), Some('.' | '!' | '?' | ';' | ':'))
    {
        Some(first.to_string())
    } else {
        None
    }
}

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
    None
}

/// OCR de secours pour les images (tesseract), utilisé si aucun modèle vision.
/// Les langues sont repliées sur celles réellement installées : un système
/// sans `fra` continue de fonctionner en `eng` au lieu d'échouer.
fn ocr_image(path: &Path) -> Option<String> {
    ocr_image_file(path, "fra+eng").ok()
}

/// Langues Tesseract installées (`tesseract --list-langs`).
pub fn available_languages() -> Vec<String> {
    let Ok(output) = std::process::Command::new("tesseract")
        .arg("--list-langs")
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| {
            !line.is_empty()
                && !line.starts_with("List of available")
                && !line.starts_with("Liste des langues")
        })
        .map(str::to_string)
        .collect()
}

/// Valide la liste de langues demandée et retire celles qui ne sont pas
/// installées. `fra+eng` par défaut, repli sur les langues disponibles.
pub fn resolve_languages(requested: &str) -> Result<String, String> {
    let requested = requested.trim();
    let requested = if requested.is_empty() {
        "fra+eng"
    } else {
        requested
    };
    let parts: Vec<&str> = requested
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if parts.is_empty() {
        return Err("Langue OCR vide.".into());
    }
    if let Some(invalid) = parts.iter().find(|part| {
        !part.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '_' || character == '-'
        })
    }) {
        return Err(format!("Langue OCR invalide : « {invalid} »."));
    }
    let available = available_languages();
    if available.is_empty() {
        // Sans liste fiable (installation exotique), on laisse Tesseract juger.
        return Ok(parts.join("+"));
    }
    let kept: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|part| available.iter().any(|language| language == part))
        .collect();
    if kept.is_empty() {
        return Err(format!(
            "Langue(s) Tesseract indisponible(s) : {}. Langues installées : {}. Installez tesseract-data-fra ou utilisez « eng ».",
            parts.join("+"),
            available.join(", ")
        ));
    }
    Ok(kept.join("+"))
}

/// OCR d'une image avec langues explicites (`fra+eng` par défaut).
pub fn ocr_image_file(path: &Path, lang: &str) -> Result<String, String> {
    if !path.is_file() {
        return Err(format!("Image introuvable : {}", path.display()));
    }
    let languages = resolve_languages(lang)?;
    let output = std::process::Command::new("tesseract")
        .arg(path)
        .arg("stdout")
        .args(["-l", &languages])
        .output()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                "Tesseract introuvable : installez le paquet tesseract.".to_string()
            } else {
                format!("Exécution de tesseract impossible : {error}")
            }
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "Tesseract a échoué : {}",
            stderr
                .trim()
                .split('\n')
                .next()
                .unwrap_or("erreur inconnue")
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        return Err("OCR : aucun texte détecté dans l'image.".into());
    }
    Ok(text)
}

/// Outil de rendu PDF→PNG disponible (poppler).
fn pdf_raster_tool() -> Option<&'static str> {
    ["pdftoppm", "pdftocairo"].into_iter().find(|tool| {
        std::env::var_os("PATH")
            .map(|path| std::env::split_paths(&path).any(|dir| dir.join(tool).is_file()))
            .unwrap_or(false)
    })
}

/// OCR page par page d'un PDF scanné : rendu 200 dpi via poppler, puis
/// Tesseract sur chaque page. Les fichiers temporaires sont supprimés.
pub fn ocr_pdf_pages(path: &Path, lang: &str, max_pages: u32) -> Result<(String, u32), String> {
    if !path.is_file() {
        return Err(format!("PDF introuvable : {}", path.display()));
    }
    let tool = pdf_raster_tool().ok_or_else(|| {
        "pdftoppm/pdftocairo (poppler) introuvable : impossible d'OCRiser le PDF scanné."
            .to_string()
    })?;
    let languages = resolve_languages(lang)?;
    let pages = max_pages.clamp(1, 200);
    let directory = std::env::temp_dir().join(format!("glm-ocr-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let prefix = directory.join("page");
    let result = (|| -> Result<(String, u32), String> {
        let output = std::process::Command::new(tool)
            .args(["-r", "200", "-png", "-f", "1", "-l", &pages.to_string()])
            .arg(path)
            .arg(&prefix)
            .output()
            .map_err(|error| format!("{tool} a échoué : {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "{tool} a échoué : {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        let mut images: Vec<std::path::PathBuf> = std::fs::read_dir(&directory)
            .map_err(|error| error.to_string())?
            .flatten()
            .map(|entry| entry.path())
            .filter(|entry| {
                entry
                    .extension()
                    .map(|value| value == "png")
                    .unwrap_or(false)
            })
            .collect();
        images.sort_by_key(|entry| {
            entry
                .file_stem()
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or_default()
                .chars()
                .filter(char::is_ascii_digit)
                .collect::<String>()
                .parse::<u32>()
                .unwrap_or(0)
        });

        let mut text = String::new();
        let total_pages = images.len() as u32;
        for (index, image) in images.iter().enumerate() {
            let Ok(page_text) = ocr_image_file(image, &languages) else {
                continue;
            };
            if !text.is_empty() {
                text.push_str("\n\n");
            }
            text.push_str(&format!("## Page {}\n\n{}", index + 1, page_text.trim()));
        }
        if text.trim().is_empty() {
            return Err("OCR du PDF : aucun texte détecté.".to_string());
        }
        Ok((text, total_pages))
    })();
    let _ = std::fs::remove_dir_all(&directory);
    result
}

fn extract_docx(path: &Path) -> Result<String, String> {
    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
    let mut document = archive
        .by_name("word/document.xml")
        .map_err(|error| error.to_string())?;
    let mut xml = String::new();
    document
        .read_to_string(&mut xml)
        .map_err(|error| error.to_string())?;
    Ok(extract_xml_text(&xml, "w:t", "w:p"))
}

fn extract_pptx(path: &Path) -> Result<(String, u32), String> {
    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
    let mut slides: Vec<(u32, String)> = Vec::new();

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| error.to_string())?;
        let name = entry.name().map_err(|error| error.to_string())?.to_string();
        if !name.starts_with("ppt/slides/slide") || !name.ends_with(".xml") {
            continue;
        }
        let order = name
            .trim_start_matches("ppt/slides/slide")
            .trim_end_matches(".xml")
            .parse::<u32>()
            .unwrap_or(index as u32);
        let mut xml = String::new();
        entry
            .read_to_string(&mut xml)
            .map_err(|error| error.to_string())?;
        slides.push((order, extract_xml_text(&xml, "a:t", "a:p")));
    }

    slides.sort_by_key(|(order, _)| *order);
    let count = slides.len() as u32;
    let text = slides
        .into_iter()
        .enumerate()
        .map(|(index, (_, text))| format!("## Diapositive {}\n\n{}", index + 1, text.trim()))
        .collect::<Vec<_>>()
        .join("\n\n");
    Ok((text, count))
}

/// Extrait le texte d'une archive EPUB : ordre du spine OPF, sinon ordre des
/// fichiers XHTML. Chaque chapitre reçoit un titre Markdown pour le découpage.
fn extract_epub(path: &Path) -> Result<(String, Option<String>), String> {
    use std::collections::HashMap;

    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;

    let mut opf_path: Option<String> = None;
    let mut xhtml_paths: Vec<String> = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|error| error.to_string())?;
        let name = entry.name().map_err(|error| error.to_string())?.to_string();
        if name.ends_with(".opf") && opf_path.is_none() {
            opf_path = Some(name.clone());
        }
        if is_markup_path(&name) {
            xhtml_paths.push(name);
        }
    }

    let mut ordered: Vec<String> = Vec::new();
    if let Some(opf_path) = opf_path.as_deref() {
        let mut opf_xml = String::new();
        if let Ok(mut entry) = archive.by_name(opf_path) {
            entry
                .read_to_string(&mut opf_xml)
                .map_err(|error| error.to_string())?;
        }
        let mut manifest: HashMap<String, String> = HashMap::new();
        let mut spine: Vec<String> = Vec::new();
        let mut reader = Reader::from_str(&opf_xml);
        loop {
            match reader.read_event() {
                Ok(Event::Start(element)) => match element.name().as_ref() {
                    "item" => {
                        let mut id = None;
                        let mut href = None;
                        for attribute in element.attributes().flatten() {
                            match attribute.key.as_ref() {
                                "id" => id = Some(attribute.value.to_string()),
                                "href" => href = Some(attribute.value.to_string()),
                                _ => {}
                            }
                        }
                        if let (Some(id), Some(href)) = (id, href) {
                            if is_markup_path(&href) {
                                manifest.insert(id, href);
                            }
                        }
                    }
                    "itemref" => {
                        for attribute in element.attributes().flatten() {
                            if attribute.key.as_ref() == "idref" {
                                spine.push(attribute.value.to_string());
                            }
                        }
                    }
                    _ => {}
                },
                Ok(Event::Eof) | Err(_) => break,
                _ => {}
            }
        }
        let base = opf_path
            .rsplit_once('/')
            .map(|(directory, _)| directory)
            .unwrap_or("");
        for id in spine {
            if let Some(href) = manifest.get(&id) {
                ordered.push(resolve_zip_path(base, href));
            }
        }
    }
    if ordered.is_empty() {
        xhtml_paths.sort();
        ordered = xhtml_paths;
    }

    let mut chapters = Vec::new();
    let mut first_title: Option<String> = None;
    for (index, name) in ordered.iter().enumerate() {
        let Ok(mut entry) = archive.by_name(name) else {
            continue;
        };
        let mut markup = String::new();
        if entry.read_to_string(&mut markup).is_err() {
            continue;
        }
        let title = html_title(&markup)
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| format!("Chapitre {}", index + 1));
        if first_title.is_none() {
            first_title = Some(title.clone());
        }
        let text = extract_html_text(&markup);
        if text.trim().is_empty() {
            continue;
        }
        chapters.push(format!("## {title}\n\n{}", text.trim()));
    }

    Ok((chapters.join("\n\n"), first_title))
}

fn is_markup_path(name: &str) -> bool {
    let lower = name.to_lowercase();
    let without_fragment = lower.split(['#', '?']).next().unwrap_or(&lower);
    without_fragment.ends_with(".xhtml")
        || without_fragment.ends_with(".html")
        || without_fragment.ends_with(".htm")
}

fn resolve_zip_path(base: &str, href: &str) -> String {
    let href = href.split(['#', '?']).next().unwrap_or(href);
    let mut parts: Vec<&str> = base.split('/').filter(|part| !part.is_empty()).collect();
    for part in href.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// Nettoie un document HTML : retire scripts/styles, conserve les frontières
/// de blocs et décode les entités via `scraper`.
fn extract_html_text(html: &str) -> String {
    let mut cleaned = html.to_string();
    for pattern in [
        r"(?is)<script[^>]*>.*?</script>",
        r"(?is)<style[^>]*>.*?</style>",
        r"(?is)<noscript[^>]*>.*?</noscript>",
    ] {
        if let Ok(regex) = regex::Regex::new(pattern) {
            cleaned = regex.replace_all(&cleaned, " ").into_owned();
        }
    }
    if let Ok(regex) = regex::Regex::new(
        r"(?is)</?(p|div|br|li|ul|ol|h[1-6]|tr|td|th|table|section|article|header|footer|blockquote|pre|nav|aside|main|dd|dt|dl)[^>]*>",
    ) {
        cleaned = regex.replace_all(&cleaned, "\n").into_owned();
    }
    let document = scraper::Html::parse_document(&cleaned);
    let text = document.root_element().text().collect::<String>();
    normalize_extracted_text(&text)
}

fn normalize_extracted_text(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in text.replace('\u{a0}', " ").lines() {
        let trimmed = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if trimmed.is_empty() {
            if lines.last().map(|value| value.is_empty()) == Some(false) {
                lines.push(String::new());
            }
        } else {
            lines.push(trimmed);
        }
    }
    lines.join("\n").trim().to_string()
}

fn html_title(html: &str) -> Option<String> {
    let document = scraper::Html::parse_document(html);
    let selector = scraper::Selector::parse("title").ok()?;
    let title = document
        .select(&selector)
        .next()?
        .text()
        .collect::<String>()
        .trim()
        .to_string();
    if title.is_empty() {
        None
    } else {
        Some(title)
    }
}

fn extract_spreadsheet(path: &Path) -> Result<String, String> {
    use calamine::{open_workbook_auto, Reader};

    let mut workbook = open_workbook_auto(path).map_err(|error| error.to_string())?;
    let sheets = workbook.sheet_names().to_owned();
    let mut output = String::new();

    for sheet in sheets {
        let Ok(range) = workbook.worksheet_range(&sheet) else {
            continue;
        };
        output.push_str(&format!("## Feuille {sheet}\n\n"));
        for row in range.rows() {
            let cells: Vec<String> = row
                .iter()
                .map(|cell| match cell {
                    calamine::Data::Empty => String::new(),
                    other => other.to_string(),
                })
                .collect();
            if cells.iter().all(|cell| cell.trim().is_empty()) {
                continue;
            }
            output.push_str(&cells.join(" | "));
            output.push('\n');
        }
        output.push('\n');
    }

    Ok(output)
}

/// Extrait le texte d'un XML OOXML (Word, PowerPoint), en conservant les
/// frontières de paragraphes.
fn extract_xml_text(xml: &str, text_tag: &str, paragraph_tag: &str) -> String {
    let mut reader = Reader::from_str(xml);
    let mut output = String::new();
    let mut in_text = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                if element.name().as_ref() == text_tag {
                    in_text = true;
                }
            }
            Ok(Event::End(element)) => {
                let name = element.name();
                if name.as_ref() == text_tag {
                    in_text = false;
                }
                if name.as_ref() == paragraph_tag {
                    output.push('\n');
                }
            }
            Ok(Event::Text(element)) => {
                if in_text {
                    output.push_str(&element.xml10_content());
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
    }

    output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_file_kinds() {
        assert_eq!(kind_for("md"), "text");
        assert_eq!(kind_for("RS"), "code");
        assert_eq!(kind_for("pdf"), "pdf");
        assert_eq!(kind_for("docx"), "docx");
        assert_eq!(kind_for("xlsx"), "spreadsheet");
        assert_eq!(kind_for("pptx"), "slides");
        assert_eq!(kind_for("png"), "image");
        assert_eq!(kind_for("exe"), "unknown");
    }

    #[test]
    fn extracts_text_files() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("note.md");
        std::fs::write(&path, "# Titre\n\nContenu utile.").expect("écriture");
        let (kind, text) = extract(&path).expect("extraction");
        assert_eq!(kind, "text");
        assert!(text.contains("Contenu utile"));
    }

    #[test]
    fn extracts_ooxml_text() {
        let xml = r#"<w:document><w:body><w:p><w:r><w:t>Bonjour</w:t></w:r></w:p><w:p><w:r><w:t>Monde</w:t></w:r></w:p></w:body></w:document>"#;
        let text = extract_xml_text(xml, "w:t", "w:p");
        assert_eq!(text, "Bonjour\nMonde");
    }

    #[test]
    fn extracts_html_text_and_title_without_scripts() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("page.html");
        std::fs::write(
            &path,
            "<html><head><title>Guide HTML</title><style>.x{color:red}</style></head>\
             <body><script>alert('x')</script><h1>Section</h1><p>Un paragraphe utile.</p>\
             <p>Deuxième paragraphe.</p></body></html>",
        )
        .expect("écriture");
        let extracted = extract_with_meta(&path).expect("extraction");
        assert_eq!(extracted.kind, "html");
        assert_eq!(extracted.title.as_deref(), Some("Guide HTML"));
        assert!(extracted.text.contains("Section"));
        assert!(extracted.text.contains("Un paragraphe utile"));
        assert!(!extracted.text.contains("alert"));
        assert!(!extracted.text.contains("color:red"));
    }

    #[test]
    fn detects_html_and_epub_kinds() {
        assert_eq!(kind_for("html"), "html");
        assert_eq!(kind_for("HTM"), "html");
        assert_eq!(kind_for("epub"), "epub");
    }

    #[test]
    fn extracts_epub_chapters_in_spine_order() {
        use std::io::Write;

        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("livre.epub");
        let file = std::fs::File::create(&path).expect("création");
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file("mimetype", options).expect("mimetype");
        writer.write_all(b"application/epub+zip").expect("mimetype");
        writer
            .start_file("META-INF/container.xml", options)
            .expect("container");
        writer
            .write_all(
                br#"<?xml version="1.0"?><container><rootfiles><rootfile full-path="OEBPS/content.opf"/></rootfiles></container>"#,
            )
            .expect("container");
        writer
            .start_file("OEBPS/content.opf", options)
            .expect("opf");
        writer
            .write_all(
                br#"<?xml version="1.0"?><package><manifest>
                <item id="ch2" href="Text/ch2.xhtml" media-type="application/xhtml+xml"/>
                <item id="ch1" href="Text/ch1.xhtml" media-type="application/xhtml+xml"/>
                </manifest><spine><itemref idref="ch1"/><itemref idref="ch2"/></spine></package>"#,
            )
            .expect("opf");
        writer
            .start_file("OEBPS/Text/ch1.xhtml", options)
            .expect("ch1");
        writer
            .write_all(
                b"<html><head><title>Premier chapitre</title></head><body><p>Alpha marsupial.</p></body></html>",
            )
            .expect("ch1");
        writer
            .start_file("OEBPS/Text/ch2.xhtml", options)
            .expect("ch2");
        writer
            .write_all(
                b"<html><head><title>Second chapitre</title></head><body><p>Beta oiseau.</p></body></html>",
            )
            .expect("ch2");
        writer.finish().expect("archive");

        let extracted = extract_with_meta(&path).expect("extraction EPUB");
        assert_eq!(extracted.kind, "epub");
        assert_eq!(extracted.title.as_deref(), Some("Premier chapitre"));
        let first = extracted.text.find("Alpha").expect("alpha");
        let second = extracted.text.find("Beta").expect("beta");
        assert!(first < second, "ordre du spine non respecté");
        assert!(extracted.text.contains("## Premier chapitre"));
        assert!(extracted.text.contains("## Second chapitre"));
    }

    #[test]
    fn refuse_une_langue_ocr_invalide() {
        assert!(resolve_languages("fra;rm -rf /").is_err());
        assert!(resolve_languages("fra+eng").is_ok());
    }

    /// Dessine un texte dans un PNG (pango-view ou ImageMagick).
    fn render_text_png(path: &Path, text: &str) -> bool {
        let pango = std::process::Command::new("pango-view")
            .args([
                "--no-display",
                "-q",
                "--font",
                "DejaVu Sans 48",
                "--text",
                text,
                "-o",
            ])
            .arg(path)
            .status()
            .map(|status| status.success())
            .unwrap_or(false);
        if pango {
            return true;
        }
        std::process::Command::new("convert")
            .args([
                "-size",
                "900x240",
                "xc:white",
                "-font",
                "DejaVu-Sans",
                "-pointsize",
                "56",
                "-fill",
                "black",
                "-annotate",
                "+40+130",
                text,
            ])
            .arg(path)
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }

    /// OCR réel : le texte est dessiné dans un PNG, puis relu par tesseract.
    /// Ignoré si aucun outil de rendu n'est présent.
    #[test]
    fn ocr_reel_lit_une_image_generee() {
        let directory = tempfile::tempdir().expect("dossier");
        let path = directory.path().join("capture.png");
        if !render_text_png(&path, "OCR GLM 2026") {
            eprintln!("pango-view et ImageMagick absents : test OCR réel ignoré.");
            return;
        }
        let text = ocr_image_file(&path, "eng").expect("OCR de la capture");
        let normalized = text.to_uppercase();
        assert!(normalized.contains("OCR"), "texte OCR inattendu : {text}");
        assert!(normalized.contains("GLM"), "texte OCR inattendu : {text}");
    }

    /// PDF scanné (image sans couche texte) : rendu poppler puis OCR page
    /// par page. Ignoré si ImageMagick ou poppler ne sont pas installés.
    #[test]
    fn ocr_pdf_scanne_page_par_page() {
        let directory = tempfile::tempdir().expect("dossier");
        let image = directory.path().join("page.png");
        let pdf = directory.path().join("scan.pdf");
        let rendered = render_text_png(&image, "DOCUMENT SCANNE");
        let converted = rendered
            && std::process::Command::new("convert")
                .arg(&image)
                .arg(&pdf)
                .status()
                .map(|status| status.success())
                .unwrap_or(false);
        if !converted || pdf_raster_tool().is_none() {
            eprintln!("Outils de rendu ou poppler absents : test PDF scanné ignoré.");
            return;
        }
        // Aucune couche texte : l'extraction native est vide.
        let extracted = extract_with_meta(&pdf).expect("extraction PDF");
        assert!(extracted.text.trim().is_empty());
        let (text, pages) = ocr_pdf_pages(&pdf, "eng", 3).expect("OCR du PDF");
        assert_eq!(pages, 1);
        assert!(text.to_uppercase().contains("DOCUMENT"), "OCR PDF : {text}");
    }
}
