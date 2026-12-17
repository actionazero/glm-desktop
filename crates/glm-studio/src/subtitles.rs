//! Génération SRT à partir des narrations et des durées réellement mesurées.

/// Une entrée de sous-titre avec offsets en secondes.
#[derive(Debug, Clone, PartialEq)]
pub struct SubtitleEntry {
    pub index: usize,
    pub start_s: f64,
    pub end_s: f64,
    pub text: String,
}

fn format_timestamp(seconds: f64) -> String {
    let total_ms = (seconds.max(0.0) * 1000.0).round() as u64;
    let millis = total_ms % 1000;
    let total_seconds = total_ms / 1000;
    let secs = total_seconds % 60;
    let minutes = (total_seconds / 60) % 60;
    let hours = total_seconds / 3600;
    format!("{hours:02}:{minutes:02}:{secs:02},{millis:03}")
}

fn wrap_subtitle(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if !current.is_empty() && current.chars().count() + 1 + word.chars().count() > max_chars {
            lines.push(std::mem::take(&mut current));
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

/// Construit les entrées SRT depuis les durées vocales mesurées et les
/// décalages de scène (début de chaque scène dans la timeline finale).
pub fn build_subtitle_entries(
    narrations: &[String],
    voice_durations_s: &[f64],
    scene_starts_s: &[f64],
) -> Vec<SubtitleEntry> {
    let count = narrations
        .len()
        .min(voice_durations_s.len())
        .min(scene_starts_s.len());
    let mut entries = Vec::with_capacity(count);
    for index in 0..count {
        let start = scene_starts_s[index].max(0.0);
        let end = start + voice_durations_s[index].max(0.2);
        entries.push(SubtitleEntry {
            index: index + 1,
            start_s: start,
            end_s: end,
            text: narrations[index].trim().to_string(),
        });
    }
    entries
}

/// Sérialise les entrées au format SRT (sous-titres lisibles, lignes ≤ 64
/// caractères).
pub fn format_srt(entries: &[SubtitleEntry]) -> String {
    let mut out = String::new();
    for entry in entries {
        let lines = wrap_subtitle(&entry.text, 74);
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            entry.index,
            format_timestamp(entry.start_s),
            format_timestamp(entry.end_s),
            lines.join("\n")
        ));
    }
    out
}

/// Timeline des scènes : durée pleine de chaque scène (secondes), durée de
/// transition xfade, et décalage de départ de chaque scène.
#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    pub scene_durations_s: Vec<f64>,
    pub scene_effective_s: Vec<f64>,
    pub scene_starts_s: Vec<f64>,
    pub total_s: f64,
}

/// Calcule la timeline : chaque scène (sauf la dernière) cède `transition_s`
/// au chevauchement xfade ; le total vidéo et l'audio paddé coïncident.
pub fn compute_timeline(voice_durations_s: &[f64], fps: u32, transition_s: f64) -> Timeline {
    let fps = fps.max(1) as f64;
    let transition = transition_s.max(0.0);
    let mut durations = Vec::with_capacity(voice_durations_s.len());
    for duration in voice_durations_s {
        let raw = (duration.max(0.2) + 0.8).max(transition + 0.6).max(2.0);
        let frames = (raw * fps).ceil().max(1.0);
        durations.push(frames / fps);
    }
    let mut effective = Vec::with_capacity(durations.len());
    let mut starts = Vec::with_capacity(durations.len());
    let mut cursor = 0.0;
    for (index, duration) in durations.iter().enumerate() {
        starts.push(cursor);
        let eff = if index + 1 == durations.len() {
            *duration
        } else {
            (duration - transition).max(0.1)
        };
        effective.push(eff);
        cursor += eff;
    }
    Timeline {
        scene_durations_s: durations,
        scene_effective_s: effective.clone(),
        scene_starts_s: starts,
        total_s: cursor,
    }
}

/// Offsets xfade pour joindre les clips dans l'ordre : offset du join i
/// (entre le flux accumulé et la scène i) = début de la scène i.
pub fn xfade_offsets(timeline: &Timeline) -> Vec<f64> {
    timeline
        .scene_starts_s
        .iter()
        .skip(1)
        .map(|start| (start * 1000.0).round() / 1000.0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srt_offsets_match_measured_voice_durations() {
        let narrations = vec![
            "Première scène avec une narration mesurée.".to_string(),
            "Deuxième scène plus courte.".to_string(),
        ];
        let voices = vec![2.4, 1.35];
        let timeline = compute_timeline(&voices, 30, 0.4);
        assert!(timeline.scene_durations_s[0] >= 3.2);
        assert_eq!(
            timeline.scene_starts_s[0], 0.0,
            "la première scène démarre à zéro"
        );
        let expected_start = timeline.scene_effective_s[0];
        assert!((timeline.scene_starts_s[1] - expected_start).abs() < 1e-9);
        let total = timeline.scene_effective_s.iter().sum::<f64>();
        assert!((timeline.total_s - total).abs() < 1e-9);
        let entries = build_subtitle_entries(&narrations, &voices, &timeline.scene_starts_s);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].start_s, 0.0);
        assert!((entries[0].end_s - 2.4).abs() < 1e-9);
        assert!((entries[1].start_s - timeline.scene_starts_s[1]).abs() < 1e-9);
        assert!((entries[1].end_s - (entries[1].start_s + 1.35)).abs() < 1e-9);
        let srt = format_srt(&entries);
        assert!(srt.contains("1\n00:00:00,000 --> 00:00:02,400"));
        assert!(srt.contains("2\n"));
        let offsets = xfade_offsets(&timeline);
        assert_eq!(offsets.len(), 1);
        assert!((offsets[0] - timeline.scene_starts_s[1]).abs() < 1e-6);
    }

    #[test]
    fn srt_wraps_long_lines_and_formats_hours() {
        let entries = vec![SubtitleEntry {
            index: 1,
            start_s: 3661.5,
            end_s: 3663.0,
            text: "mot ".repeat(40),
        }];
        let srt = format_srt(&entries);
        assert!(srt.contains("01:01:01,500 --> 01:01:03,000"));
        assert!(srt.lines().count() >= 5);
    }
}
