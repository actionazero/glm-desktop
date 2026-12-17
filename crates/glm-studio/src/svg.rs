//! Slides SVG sobres et professionnels (1920×1080) et rendu PNG via
//! `rsvg-convert`.

use std::path::{Path, PathBuf};
use std::process::Command;

use base64::Engine as _;

use crate::error::StudioError;
use crate::storyboard::{Layout, Palette, Scene, Storyboard};

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;
const FONT: &str = "DejaVu Sans, Liberation Sans, Cantarell, sans-serif";

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let max_chars = max_chars.max(4);
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let word_len = word.chars().count();
        let current_len = current.chars().count();
        if !current.is_empty() && current_len + 1 + word_len > max_chars {
            lines.push(std::mem::take(&mut current));
        }
        if word_len > max_chars && current.is_empty() {
            let mut chunk = String::new();
            for character in word.chars() {
                chunk.push(character);
                if chunk.chars().count() >= max_chars {
                    lines.push(std::mem::take(&mut chunk));
                }
            }
            if !chunk.is_empty() {
                current = chunk;
            }
            continue;
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn text_lines(
    lines: &[String],
    x: i32,
    y: i32,
    size: u32,
    line_height: i32,
    fill: &str,
    weight: &str,
) -> String {
    let mut svg = format!(
        r#"<text x="{x}" y="{y}" font-family="{FONT}" font-size="{size}" font-weight="{weight}" fill="{fill}">"#
    );
    for (index, line) in lines.iter().enumerate() {
        let dy = if index == 0 { 0 } else { line_height };
        svg.push_str(&format!(
            r#"<tspan x="{x}" dy="{dy}">{}</tspan>"#,
            xml_escape(line)
        ));
    }
    svg.push_str("</text>");
    svg
}

fn image_data_uri(path: &str) -> Result<String, StudioError> {
    let file_path = Path::new(path);
    let bytes = std::fs::read(file_path).map_err(|error| {
        StudioError::InvalidInput(format!("image de fond illisible ({path}) : {error}"))
    })?;
    if bytes.is_empty() {
        return Err(StudioError::InvalidInput(format!(
            "image de fond vide : {path}"
        )));
    }
    let mime = match file_path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase())
        .as_deref()
    {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "image/png",
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(format!("data:{mime};base64,{encoded}"))
}

fn footer(storyboard: &Storyboard, scene_index: usize, palette: &Palette) -> String {
    let title: String = storyboard.title.chars().take(64).collect();
    let layout = storyboard
        .scenes
        .get(scene_index)
        .map(|scene| scene.layout.as_str())
        .unwrap_or("");
    format!(
        r#"<text x="120" y="1022" font-family="{FONT}" font-size="22" fill="{muted}" opacity="0.85">GLM Studio · {}</text>
<text x="1800" y="1022" text-anchor="end" font-family="{FONT}" font-size="22" fill="{muted}" opacity="0.85">{}/{}  ·  {}</text>"#,
        xml_escape(&title),
        scene_index + 1,
        storyboard.scenes.len(),
        xml_escape(layout),
        muted = palette.muted
    )
}

fn scene_svg(
    storyboard: &Storyboard,
    scene_index: usize,
    scene: &Scene,
) -> Result<String, StudioError> {
    let palette = storyboard.palette();
    let background = scene
        .background_color
        .as_deref()
        .unwrap_or(&palette.background);
    let mut body = String::new();
    let content = match scene.layout {
        Layout::Title => {
            let title = scene.title.as_deref().unwrap_or(&storyboard.title);
            let lines = wrap_text(title, 24);
            let start_y = if scene.bullets.is_some() { 430 } else { 500 };
            let mut markup = format!(
                r#"<rect x="140" y="{}" width="140" height="10" rx="5" fill="{}"/>"#,
                start_y - 130,
                palette.accent
            );
            markup.push_str(&text_lines(
                &lines,
                140,
                start_y,
                92,
                110,
                &palette.text,
                "700",
            ));
            if let Some(bullets) = &scene.bullets {
                let text = bullets.join(" · ");
                let wrapped = wrap_text(&text, 62);
                markup.push_str(&text_lines(
                    &wrapped,
                    140,
                    start_y + lines.len() as i32 * 110 + 60,
                    38,
                    50,
                    &palette.muted,
                    "400",
                ));
            }
            markup
        }
        Layout::Bullets => {
            let title = scene.title.as_deref().unwrap_or(&storyboard.title);
            let title_lines = wrap_text(title, 42);
            let mut markup = text_lines(&title_lines, 140, 220, 64, 76, &palette.text, "700");
            markup.push_str(&format!(
                r#"<rect x="140" y="{}" width="96" height="8" rx="4" fill="{}"/>"#,
                250 + (title_lines.len().saturating_sub(1)) as i32 * 76,
                palette.accent
            ));
            let bullets = scene.bullets.clone().unwrap_or_default();
            let bullet_size = if bullets.len() > 5 { 36 } else { 42 };
            let line_height = (bullet_size as i32) + 14;
            let wrap_chars = if bullet_size >= 42 { 66 } else { 76 };
            let mut y = 360 + (title_lines.len().saturating_sub(1)) as i32 * 40;
            for bullet in bullets {
                markup.push_str(&format!(
                    r#"<circle cx="152" cy="{}" r="8" fill="{}"/>"#,
                    y - 14,
                    palette.accent
                ));
                let lines = wrap_text(&bullet, wrap_chars);
                markup.push_str(&text_lines(
                    &lines,
                    196,
                    y,
                    bullet_size,
                    line_height,
                    &palette.text,
                    "400",
                ));
                y += lines.len() as i32 * line_height + 30;
            }
            markup
        }
        Layout::Quote => {
            let quote = scene.title.as_deref().unwrap_or(&storyboard.title);
            let lines = wrap_text(&format!("« {quote} »"), 34);
            let mut markup = format!(
                r#"<text x="128" y="360" font-family="{FONT}" font-size="220" font-weight="700" fill="{}" opacity="0.45">“</text>"#,
                palette.accent
            );
            markup.push_str(&text_lines(&lines, 140, 500, 62, 86, &palette.text, "600"));
            if let Some(bullets) = &scene.bullets {
                let text = bullets.join(" — ");
                let wrapped = wrap_text(&text, 60);
                markup.push_str(&text_lines(
                    &wrapped,
                    140,
                    500 + lines.len() as i32 * 86 + 80,
                    34,
                    46,
                    &palette.muted,
                    "400",
                ));
            }
            markup
        }
        Layout::Image => {
            let image_path = scene.background_image_path.as_deref().ok_or_else(|| {
                StudioError::InvalidInput("layout image sans background_image_path".into())
            })?;
            let uri = image_data_uri(image_path)?;
            let mut markup = format!(
                r#"<image href="{uri}" x="0" y="0" width="{WIDTH}" height="{HEIGHT}" preserveAspectRatio="xMidYMid slice"/>
<rect x="0" y="0" width="{WIDTH}" height="{HEIGHT}" fill="{background}" opacity="0.48"/>"#
            );
            if let Some(title) = scene
                .title
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                let lines = wrap_text(title, 40);
                markup.push_str(r##"<rect x="0" y="760" width="1920" height="260" fill="#020617" opacity="0.55"/>"##);
                markup.push_str(&text_lines(&lines, 140, 860, 56, 70, &palette.text, "700"));
            }
            markup
        }
        Layout::Split => {
            let image_path = scene.background_image_path.as_deref().ok_or_else(|| {
                StudioError::InvalidInput("layout split sans background_image_path".into())
            })?;
            let uri = image_data_uri(image_path)?;
            let mut markup = format!(
                r#"<rect x="0" y="0" width="920" height="{HEIGHT}" fill="{surface}"/>
<image href="{uri}" x="920" y="0" width="1000" height="{HEIGHT}" preserveAspectRatio="xMidYMid slice"/>
<rect x="920" y="0" width="4" height="{HEIGHT}" fill="{accent}"/>"#,
                surface = palette.surface,
                accent = palette.accent
            );
            let mut y = 280;
            if let Some(title) = scene
                .title
                .as_deref()
                .filter(|value| !value.trim().is_empty())
            {
                let lines = wrap_text(title, 26);
                markup.push_str(&text_lines(&lines, 90, y, 58, 74, &palette.text, "700"));
                y += lines.len() as i32 * 74 + 60;
            }
            for bullet in scene.bullets.clone().unwrap_or_default() {
                let lines = wrap_text(&bullet, 32);
                markup.push_str(&format!(
                    r#"<circle cx="100" cy="{}" r="7" fill="{}"/>"#,
                    y - 12,
                    palette.accent
                ));
                markup.push_str(&text_lines(
                    &lines,
                    136,
                    y,
                    34,
                    lane_height(),
                    &palette.text,
                    "400",
                ));
                y += lines.len() as i32 * lane_height() + 26;
            }
            markup
        }
    };
    body.push_str(&content);
    Ok(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" viewBox="0 0 {WIDTH} {HEIGHT}">
<rect x="0" y="0" width="{WIDTH}" height="{HEIGHT}" fill="{background}"/>
<rect x="0" y="0" width="{WIDTH}" height="10" fill="{accent}"/>
{body}
{footer}
</svg>"#,
        accent = palette.accent,
        footer = footer(storyboard, scene_index, &palette)
    ))
}

fn lane_height() -> i32 {
    46
}

/// SVG d'une scène du storyboard.
pub fn slide_svg(storyboard: &Storyboard, scene_index: usize) -> Result<String, StudioError> {
    let scene = storyboard
        .scenes
        .get(scene_index)
        .ok_or_else(|| StudioError::InvalidInput(format!("scène {scene_index} inexistante")))?;
    scene_svg(storyboard, scene_index, scene)
}

/// SVG de la miniature (déclinaison de la scène titre, même ratio 16:9).
pub fn thumbnail_svg(storyboard: &Storyboard) -> Result<String, StudioError> {
    let synthetic = Scene {
        id: "thumbnail".into(),
        layout: Layout::Title,
        title: Some(storyboard.title.clone()),
        bullets: storyboard
            .scenes
            .first()
            .and_then(|scene| scene.title.clone())
            .filter(|title| {
                let candidate = title.trim().to_lowercase();
                let full = storyboard.title.trim().to_lowercase();
                !candidate.is_empty() && !full.contains(&candidate) && !candidate.contains(&full)
            })
            .map(|title| vec![title]),
        narration: String::new(),
        background_color: storyboard
            .scenes
            .first()
            .and_then(|scene| scene.background_color.clone()),
        background_image_path: None,
        duration_hint_s: None,
    };
    let mut clone = storyboard.clone();
    clone.scenes = vec![synthetic.clone()];
    scene_svg(&clone, 0, &synthetic)
}

/// Écrit le SVG d'une scène sur disque.
pub fn write_slide_svg(
    storyboard: &Storyboard,
    scene_index: usize,
    svg_path: &Path,
) -> Result<(), StudioError> {
    if let Some(parent) = svg_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(svg_path, slide_svg(storyboard, scene_index)?)?;
    Ok(())
}

/// Écrit le SVG de miniature sur disque.
pub fn write_thumbnail_svg(storyboard: &Storyboard, svg_path: &Path) -> Result<(), StudioError> {
    if let Some(parent) = svg_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(svg_path, thumbnail_svg(storyboard)?)?;
    Ok(())
}

/// Rend un SVG en PNG de dimensions imposées via `rsvg-convert`.
pub fn render_svg_png(
    svg_path: &Path,
    png_path: &Path,
    width: u32,
    height: u32,
) -> Result<(), StudioError> {
    if let Some(parent) = png_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let output = Command::new("rsvg-convert")
        .arg("-w")
        .arg(width.to_string())
        .arg("-h")
        .arg(height.to_string())
        .arg("-o")
        .arg(png_path)
        .arg(svg_path)
        .output()
        .map_err(|error| {
            StudioError::Process(format!("rsvg-convert introuvable ou échec : {error}"))
        })?;
    if !output.status.success() {
        return Err(StudioError::Process(format!(
            "rsvg-convert a échoué : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let size = std::fs::metadata(png_path)
        .map(|meta| meta.len())
        .unwrap_or(0);
    if size < 64 {
        return Err(StudioError::Process(
            "rsvg-convert n'a produit aucun PNG".into(),
        ));
    }
    Ok(())
}

/// Génère SVG + PNG 1920×1080 pour une scène.
pub fn render_slide_png(
    storyboard: &Storyboard,
    scene_index: usize,
    svg_path: &Path,
    png_path: &Path,
) -> Result<(), StudioError> {
    write_slide_svg(storyboard, scene_index, svg_path)?;
    render_svg_png(svg_path, png_path, WIDTH, HEIGHT)
}

/// Génère la miniature PNG 1280×720.
pub fn render_thumbnail_png(
    storyboard: &Storyboard,
    svg_path: &Path,
    png_path: &Path,
) -> Result<(), StudioError> {
    write_thumbnail_svg(storyboard, svg_path)?;
    render_svg_png(svg_path, png_path, 1280, 720)
}

/// Chemin de PNG de miniature par défaut dans un dossier de travail.
pub fn thumbnail_path(work_dir: &Path) -> PathBuf {
    work_dir.join("thumbnail.png")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storyboard::{parse_storyboard, Scene};

    fn storyboard(image: Option<String>) -> Storyboard {
        let mut scenes = vec![
            serde_json::from_value::<Scene>(serde_json::json!({
                "id": "titre",
                "layout": "title",
                "title": "L'IA <locale> & rapide",
                "narration": "Bonjour."
            }))
            .expect("scene"),
            serde_json::from_value::<Scene>(serde_json::json!({
                "id": "puces",
                "layout": "bullets",
                "title": "Trois points",
                "bullets": ["Sécurité", "Vitesse", "Confidentialité"],
                "narration": "Trois points."
            }))
            .expect("scene"),
        ];
        if let Some(path) = image {
            scenes.push(
                serde_json::from_value::<Scene>(serde_json::json!({
                    "id": "photo",
                    "layout": "split",
                    "title": "Démo",
                    "bullets": ["Image fournie"],
                    "background_image_path": path,
                    "narration": "Démo."
                }))
                .expect("scene"),
            );
        }
        let raw = serde_json::json!({
            "version": 1,
            "title": "Présentation",
            "language": "fr",
            "fps": 30,
            "scenes": scenes,
            "palette": {
                "background": "#101010", "surface": "#202020", "accent": "#FF0055",
                "text": "#FFFFFF", "muted": "#AAAAAA"
            }
        });
        parse_storyboard(&raw.to_string()).expect("storyboard")
    }

    #[test]
    fn svg_contains_layout_content_escaping_and_palette() {
        let board = storyboard(None);
        let title = slide_svg(&board, 0).expect("svg");
        assert!(title.contains("L&apos;IA &lt;locale&gt; &amp; rapide"));
        assert!(title.contains("#FF0055"));
        assert!(title.contains("1/2"));
        assert!(title.contains("GLM Studio"));
        let bullets = slide_svg(&board, 1).expect("svg");
        assert!(bullets.contains("Sécurité"));
        assert!(bullets.contains("Trois points"));
        assert!(bullets.contains("2/2"));
        let thumb = thumbnail_svg(&board).expect("thumb");
        assert!(thumb.contains("Présentation"));
    }

    #[test]
    fn split_layout_embeds_the_user_image() {
        let directory = tempfile::tempdir().expect("tempdir");
        let image = directory.path().join("bg.png");
        std::fs::write(&image, b"\x89PNG\r\n\x1a\nfake").expect("image");
        let board = storyboard(Some(image.to_string_lossy().into_owned()));
        let svg = slide_svg(&board, 2).expect("svg split");
        assert!(svg.contains("data:image/png;base64,"));
        assert!(svg.contains("Image fournie"));
    }

    #[test]
    fn thumbnail_renders_real_png_when_rsvg_available() {
        if !std::env::var_os("PATH")
            .map(|path| {
                std::env::split_paths(&path)
                    .any(|directory| directory.join("rsvg-convert").is_file())
            })
            .unwrap_or(false)
        {
            eprintln!("rsvg-convert absent : test de rendu miniature ignoré");
            return;
        }
        let directory = tempfile::tempdir().expect("tempdir");
        let board = storyboard(None);
        let svg = directory.path().join("thumb.svg");
        let png = directory.path().join("thumb.png");
        render_thumbnail_png(&board, &svg, &png).expect("thumbnail");
        let bytes = std::fs::read(&png).expect("png");
        assert_eq!(&bytes[0..8], b"\x89PNG\r\n\x1a\n");
    }
}
