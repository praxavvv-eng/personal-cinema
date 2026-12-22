pub mod texture_cache;
pub mod theme;

use egui::*;
pub const INK: Color32 = Color32::from_rgb(12, 14, 19);
pub const PANEL: Color32 = Color32::from_rgb(19, 22, 30);
pub const TILE: Color32 = Color32::from_rgb(29, 33, 44);
pub const LIT: Color32 = Color32::from_rgb(247, 177, 96);
pub const SOFT: Color32 = Color32::from_rgb(161, 174, 194);
pub const WHITE: Color32 = Color32::from_rgb(242, 243, 247);
pub fn configure(ctx: &Context) {
    let t = theme::ValorTheme::default();
    let mut v = Visuals::dark();
    v.panel_fill = t.bg_color;
    v.window_fill = PANEL;
    v.extreme_bg_color = INK;
    v.override_text_color = Some(t.text_primary);
    v.widgets.inactive.bg_fill = TILE;
    v.widgets.inactive.weak_bg_fill = TILE;
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(53, 60, 74);
    v.selection.bg_fill = Color32::from_rgb(92, 62, 35);
    v.selection.stroke = Stroke::new(1., t.accent_amber);
    v.hyperlink_color = t.accent_amber;
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = vec2(10., 10.);
        s.spacing.button_padding = vec2(12., 8.);
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
    });
}
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        Button::new(RichText::new(text).color(INK).strong())
            .corner_radius(8)
            .fill(LIT)
            .min_size(vec2(98., 36.)),
    )
}
pub fn small(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).size(13.).color(SOFT));
}
pub fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(26.).strong());
}
pub fn logo(ctx: &Context) -> TextureHandle {
    let tree = resvg::usvg::Tree::from_data(
        include_bytes!("../../../assets/tmdb.svg"),
        &Default::default(),
    )
    .expect("embedded TMDB logo");
    let mut img = resvg::tiny_skia::Pixmap::new(186, 134).unwrap();
    resvg::render(&tree, Default::default(), &mut img.as_mut());
    ctx.load_texture(
        "TMDB",
        ColorImage::from_rgba_premultiplied([186, 134], img.data()),
        TextureOptions::LINEAR,
    )
}
pub fn label_at(ui: &Ui, r: Rect, s: &str, size: f32, col: Color32) {
    let mut text = s.to_owned();
    let f = FontId::proportional(size);
    if ui
        .painter()
        .layout_no_wrap(text.clone(), f.clone(), col)
        .size()
        .x
        > r.width()
    {
        let chars: Vec<_> = text.chars().collect();
        let (mut lo, mut hi) = (0, chars.len());
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            let test = chars[..mid].iter().collect::<String>() + "…";
            if ui.painter().layout_no_wrap(test, f.clone(), col).size().x <= r.width() {
                lo = mid
            } else {
                hi = mid - 1
            }
        }
        text = chars[..lo].iter().collect::<String>() + "…";
    }
    ui.painter()
        .with_clip_rect(r.intersect(ui.clip_rect()))
        .text(r.left_center(), Align2::LEFT_CENTER, text, f, col);
}
pub fn picture(p: &Painter, r: Rect, texture: &TextureHandle, round: u8) {
    let size = texture.size_vec2();
    let scale = (r.width() / size.x).max(r.height() / size.y);
    let uv = Rect::from_center_size(pos2(0.5, 0.5), r.size() / (size * scale));
    p.add(egui::epaint::RectShape::filled(r, round, Color32::WHITE).with_texture(texture.id(), uv));
}
pub fn clock(secs: f64) -> String {
    let s = secs.max(0.) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}
pub fn progress(p: &Painter, r: Rect, ratio: f32) {
    let bar = Rect::from_min_size(r.left_bottom() - vec2(0., 4.), vec2(r.width(), 4.));
    p.rect_filled(bar, 2, Color32::from_gray(55));
    p.rect_filled(
        Rect::from_min_size(bar.min, vec2(bar.width() * ratio.clamp(0., 1.), 4.)),
        2,
        LIT,
    );
}
