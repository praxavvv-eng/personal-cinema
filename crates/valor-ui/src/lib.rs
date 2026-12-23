pub mod texture_cache;
pub mod theme;
use egui::*;
pub use theme::*;

pub fn configure(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        (
            "Book",
            include_bytes!("../../../assets/fonts/BeVietnamPro-Regular.ttf").as_slice(),
        ),
        (
            "Medium",
            include_bytes!("../../../assets/fonts/BeVietnamPro-Medium.ttf").as_slice(),
        ),
        (
            "Bold",
            include_bytes!("../../../assets/fonts/BeVietnamPro-Bold.ttf").as_slice(),
        ),
        (
            "Glyph",
            include_bytes!("../../../assets/fonts/lucide.ttf").as_slice(),
        ),
    ] {
        fonts.font_data.insert(
            name.into(),
            std::sync::Arc::new(FontData::from_static(bytes)),
        );
        let mut family = fonts.families[&FontFamily::Proportional].clone();
        family.insert(0, name.into());
        fonts.families.insert(FontFamily::Name(name.into()), family);
    }
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "Book".into());
    ctx.set_fonts(fonts);
    apply(ctx, LIT)
}
pub fn apply(ctx: &Context, a: Color32) {
    let mut v = Visuals::dark();
    v.panel_fill = INK;
    v.window_fill = PANEL;
    v.window_corner_radius = 14.into();
    v.menu_corner_radius = 12.into();
    v.window_stroke = Stroke::new(1., Color32::from_white_alpha(26));
    v.extreme_bg_color = TILE;
    v.override_text_color = Some(WHITE);
    v.selection.bg_fill = a.gamma_multiply(0.55);
    v.selection.stroke = Stroke::new(1.5, a);
    v.hyperlink_color = a;
    for (w, c) in [
        (&mut v.widgets.inactive, TILE),
        (&mut v.widgets.hovered, Color32::from_gray(57)),
        (&mut v.widgets.active, a.gamma_multiply(0.65)),
        (&mut v.widgets.open, TILE),
    ] {
        w.bg_fill = c;
        w.weak_bg_fill = c;
        w.bg_stroke = Stroke::NONE;
        w.corner_radius = 9.into();
        w.fg_stroke = Stroke::new(1.5, WHITE);
    }
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.animation_time = 0.16;
        s.spacing.item_spacing = vec2(10., 8.);
        s.spacing.button_padding = vec2(14., 9.);
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        s.text_styles.insert(TextStyle::Button, medium(13.));
        s.text_styles.insert(TextStyle::Heading, bold(21.));
    });
}
pub fn glyph(p: &Painter, at: Pos2, code: &str, size: f32, c: Color32) {
    p.text(at, Align2::CENTER_CENTER, code, icons(size), c);
}
pub fn focus(ui: &Ui, r: &Response, rect: Rect, radius: u8) -> f32 {
    let hot = r.hovered() || r.has_focus();
    let t = ui
        .ctx()
        .animate_bool_with_time(r.id.with("hover"), hot, 0.15);
    if r.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.),
            radius,
            Stroke::new(1.5, WHITE),
            StrokeKind::Outside,
        );
    }
    t
}
pub fn tool(ui: &mut Ui, code: &str, hint: &str, size: f32) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hot = focus(ui, &r, rect, 20);
    ui.painter().circle_filled(
        rect.center(),
        size * 0.5,
        Color32::from_white_alpha((hot * 38.) as u8),
    );
    glyph(
        ui.painter(),
        rect.center(),
        code,
        size * 0.54,
        if ui.is_enabled() { WHITE } else { SOFT },
    );
    r.on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(hint)
}
pub fn pill(ui: &mut Ui, icon: &str, text: &str, primary: bool) -> Response {
    let f = bold(14.);
    let width = ui
        .painter()
        .layout_no_wrap(text.into(), f.clone(), WHITE)
        .size()
        .x
        + if icon.is_empty() { 38. } else { 64. };
    let (rect, r) = ui.allocate_exact_size(vec2(width, 43.), Sense::click());
    let t = focus(ui, &r, rect, 22);
    let bg = if primary {
        ui.visuals().hyperlink_color
    } else {
        Color32::from_rgba_unmultiplied(45, 45, 52, 222)
    };
    let fg = if primary && bg.intensity() > 0.60 {
        INK
    } else {
        WHITE
    };
    let bg = bg.lerp_to_gamma(Color32::WHITE, 0.10 * t);
    let p = ui.painter();
    p.rect_filled(rect, 22, bg);
    if !icon.is_empty() {
        glyph(p, rect.left_center() + vec2(24., 0.), icon, 17., fg)
    }
    p.text(
        rect.center() + vec2(if icon.is_empty() { 0. } else { 12. }, 0.),
        Align2::CENTER_CENTER,
        text,
        f,
        fg,
    );
    r.on_hover_cursor(CursorIcon::PointingHand)
}
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    pill(ui, "", text, true)
}
pub fn small(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).size(13.).color(SOFT));
}
pub fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(bold(28.)));
}
pub fn fade(p: &Painter, r: Rect, from: Color32, to: Color32, vertical: bool) {
    let mut m = Mesh::default();
    m.colored_vertex(r.left_top(), from);
    m.colored_vertex(r.right_top(), if vertical { from } else { to });
    m.colored_vertex(r.right_bottom(), to);
    m.colored_vertex(r.left_bottom(), if vertical { to } else { from });
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}
pub fn lunar_mark(ctx: &Context) -> TextureHandle {
    let img = image::load_from_memory(include_bytes!("../../../assets/cinema.png"))
        .expect("embedded Lunar mark")
        .into_rgba8();
    ctx.load_texture(
        "Lunar",
        ColorImage::from_rgba_unmultiplied(
            [img.width() as usize, img.height() as usize],
            img.as_raw(),
        ),
        TextureOptions::LINEAR,
    )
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
