//! Extraction de texte des pièces jointes (texte, code, PDF, DOCX, XLSX, PPTX).

use std::io::Read;
use std::path::Path;

use quick_xml::events::Event;
use quick_xml::Reader;

const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_TEXT_CHARS: usize = 200_000;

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

pub fn kind_for(extension: &str) -> &'static str {
    let extension = extension.to_lowercase();
    if TEXT_EXTENSIONS.contains(&extension.as_str()) {
        "text"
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

    let text = match kind.as_str() {
        "text" | "code" => std::fs::read_to_string(path).map_err(|error| error.to_string())?,
        "pdf" => pdf_extract::extract_text(path).map_err(|error| format!("PDF : {error}"))?,
        "docx" => extract_docx(path)?,
        "spreadsheet" => extract_spreadsheet(path)?,
        "slides" => extract_pptx(path)?,
        "image" => ocr_image(path).unwrap_or_default(),
        _ => {
            return Err(format!(
                "Format « .{extension} » non pris en charge pour l'instant."
            ))
        }
    };

    let truncated: String = text.chars().take(MAX_TEXT_CHARS).collect();
    Ok((kind, truncated))
}

/// OCR de secours pour les images (tesseract), utilisé si aucun modèle vision.
fn ocr_image(path: &Path) -> Option<String> {
    let output = std::process::Command::new("tesseract")
        .arg(path)
        .arg("stdout")
        .args(["-l", "fra+eng"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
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

fn extract_pptx(path: &Path) -> Result<String, String> {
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
    Ok(slides
        .into_iter()
        .enumerate()
        .map(|(index, (_, text))| format!("## Diapositive {}\n\n{}", index + 1, text.trim()))
        .collect::<Vec<_>>()
        .join("\n\n"))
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
}
