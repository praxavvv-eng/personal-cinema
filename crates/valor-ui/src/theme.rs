use egui::*;
pub const INK: Color32 = Color32::from_rgb(0, 0, 0);
pub const PANEL: Color32 = Color32::from_rgb(24, 24, 26);
pub const TILE: Color32 = Color32::from_rgb(36, 36, 39);
pub const LIT: Color32 = Color32::from_rgb(148, 102, 214);
pub const SOFT: Color32 = Color32::from_rgb(161, 161, 168);
pub const WHITE: Color32 = Color32::from_rgb(245, 245, 247);
pub const HAIR: Color32 = Color32::from_rgba_premultiplied(30, 30, 30, 30);
pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Medium".into()))
}
pub fn semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Semi".into()))
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Bold".into()))
}
pub fn icons(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Glyph".into()))
}
pub mod icon {
    pub const HOUSE: &str = "";
    pub const ROTATE_CCW: &str = "\u{e14b}";
    pub const ROTATE_CW: &str = "\u{e14c}";
    pub const SEARCH: &str = "";
    pub const CLAPPERBOARD: &str = "";
    pub const TV: &str = "";
    pub const HEART: &str = "";
    pub const SPARKLES: &str = "";
    pub const SETTINGS: &str = "";
    pub const PLAY: &str = "";
    pub const PAUSE: &str = "";
    pub const INFO: &str = "";
    pub const CHEVRON_LEFT: &str = "";
    pub const CHEVRON_RIGHT: &str = "";
    pub const ARROW_LEFT: &str = "";
    pub const ARROW_RIGHT: &str = "";
    pub const CHECK: &str = "";
    pub const PLUS: &str = "";
    pub const FOLDER_OPEN: &str = "";
    pub const REFRESH_CW: &str = "";
    pub const MAXIMIZE: &str = "";
    pub const MINIMIZE: &str = "";
    pub const VOLUME_2: &str = "";
    pub const VOLUME_X: &str = "";
    pub const CAPTIONS: &str = "";
    pub const AUDIO_LINES: &str = "";
    pub const GAUGE: &str = "";
    pub const SKIP_FORWARD: &str = "";
    pub const SKIP_BACK: &str = "";
    pub const REWIND: &str = "";
    pub const FAST_FORWARD: &str = "";
    pub const EXPAND: &str = "";
    pub const X: &str = "";
    pub const ELLIPSIS: &str = "";
    pub const STAR: &str = "";
    pub const FILM: &str = "";
    pub const CIRCLE_PLAY: &str = "";
    pub const MONITOR: &str = "";
    pub const MUSIC: &str = "";
    pub const LANGUAGES: &str = "";
    pub const RATIO: &str = "";
}
