//! Crate `glm-studio` : storyboard strict, slides SVG, voix off, sous-titres,
//! pipeline ffmpeg et jobs vidéo persistés.

pub mod error;
pub mod mcp;
pub mod render;
pub mod service;
pub mod storyboard;
pub mod subtitles;
pub mod svg;
pub mod tts;

pub use error::StudioError;
pub use mcp::{handle_request, serve_stdio, tool_definitions};
pub use render::{
    binary_available, measure_audio_duration, output_video_path, probe_video, render_storyboard,
    PipelineOptions, PipelineResult, RenderedAsset, VideoProbe, TRANSITION_S,
};
pub use service::StudioService;
pub use storyboard::{
    load_storyboard, parse_storyboard, slugify_title, Layout, Palette, Scene, Storyboard,
    STORYBOARD_VERSION,
};
pub use subtitles::{
    build_subtitle_entries, compute_timeline, format_srt, xfade_offsets, SubtitleEntry, Timeline,
};
pub use svg::{
    render_slide_png, render_svg_png, render_thumbnail_png, slide_svg, thumbnail_svg,
    write_slide_svg, write_thumbnail_svg,
};
pub use tts::{detect_tts, write_silence_wav, DetectedTts, MockTts, TtsBackend, TtsKind};
