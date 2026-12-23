pub mod texture_cache;
pub mod theme;
use egui::*;
pub use theme::*;

pub fn configure(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        (
            "Book",
            include_bytes!("../../../assets/fonts/Inter-Regular.ttf").as_slice(),
        ),
        (
            "Medium",
            include_bytes!("../../../assets/fonts/Inter-Medium.ttf").as_slice(),
        ),
        (
            "Semi",
            include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf").as_slice(),
        ),
        (
            "Bold",
            include_bytes!("../../../assets/fonts/InterDisplay-Bold.ttf").as_slice(),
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
    v.text_cursor.stroke = Stroke::new(2., WHITE);
    v.selection.bg_fill = a.gamma_multiply(0.55);
    v.selection.stroke = Stroke::new(1.5, a);
    v.hyperlink_color = a;
    for (w, c) in [
        (&mut v.widgets.inactive, TILE),
        (&mut v.widgets.hovered, Color32::from_rgb(58, 58, 62)),
        (&mut v.widgets.active, a.gamma_multiply(0.65)),
        (&mut v.widgets.open, TILE),
    ] {
        w.bg_fill = c;
        w.weak_bg_fill = c;
        w.bg_stroke = Stroke::NONE;
        w.corner_radius = 10.into();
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
fn face(ui: &mut Ui, size: f32, hint: &str) -> (Rect, Response, f32) {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hot = focus(ui, &r, rect, (size * 0.5) as u8);
    let r = r
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(hint);
    (rect, r, hot)
}
/// Borderless round icon button that lights up under the pointer.
pub fn tool(ui: &mut Ui, code: &str, hint: &str, size: f32) -> Response {
    let (rect, r, hot) = face(ui, size, hint);
    ui.painter().circle_filled(
        rect.center(),
        size * 0.5,
        Color32::from_white_alpha((hot * 34.) as u8),
    );
    glyph(
        ui.painter(),
        rect.center(),
        code,
        size * 0.50,
        if ui.is_enabled() { WHITE } else { SOFT },
    );
    r
}
/// Translucent "glass" surface used for everything that floats over artwork.
pub fn glass(p: &Painter, r: Rect, radius: u8, lift: f32) {
    p.rect(
        r,
        radius,
        Color32::from_rgba_unmultiplied(34, 34, 38, 188)
            .lerp_to_gamma(Color32::from_rgba_unmultiplied(96, 96, 102, 222), lift),
        Stroke::new(1., Color32::from_white_alpha(30)),
        StrokeKind::Inside,
    );
}
/// Round glass button holding an icon.
pub fn orb(ui: &mut Ui, code: &str, hint: &str, size: f32) -> Response {
    let (rect, r, hot) = face(ui, size, hint);
    glass(ui.painter(), rect.expand(hot * 1.5), 255, hot);
    glyph(ui.painter(), rect.center(), code, size * 0.46, WHITE);
    r
}
pub fn play_shape(p: &Painter, c: Pos2, s: f32, color: Color32) {
    p.add(Shape::convex_polygon(
        vec![
            c + vec2(-0.34 * s, -0.48 * s),
            c + vec2(0.52 * s, 0.),
            c + vec2(-0.34 * s, 0.48 * s),
        ],
        color,
        Stroke::NONE,
    ));
}
pub fn pause_shape(p: &Painter, c: Pos2, s: f32, color: Color32) {
    for dx in [-0.22, 0.22] {
        p.rect_filled(
            Rect::from_center_size(c + vec2(dx * s, 0.), vec2(0.26 * s, 0.92 * s)),
            (0.06 * s) as u8,
            color,
        );
    }
}
pub fn pill(ui: &mut Ui, icon: &str, text: &str, primary: bool) -> Response {
    let f = semi(15.);
    let width = ui
        .painter()
        .layout_no_wrap(text.into(), f.clone(), WHITE)
        .size()
        .x
        + if icon.is_empty() { 48. } else { 74. };
    let width = if primary { width.max(132.) } else { width };
    let (rect, r) = ui.allocate_exact_size(vec2(width, 46.), Sense::click());
    let t = focus(ui, &r, rect, 23);
    let body = rect.expand2(vec2(2. * t, 1. * t));
    let p = ui.painter();
    let fg = if primary { INK } else { WHITE };
    if primary {
        p.rect_filled(body, 25, Color32::WHITE);
    } else {
        glass(p, body, 25, t);
    }
    let text_width = p.layout_no_wrap(text.into(), f.clone(), fg).size().x;
    let group = text_width + if icon.is_empty() { 0. } else { 26. };
    let mut x = rect.center().x - group * 0.5;
    if !icon.is_empty() {
        let c = pos2(x + 8., rect.center().y);
        if icon == icon::PLAY {
            play_shape(p, c + vec2(1., 0.), 15., fg);
        } else {
            glyph(p, c, icon, 18., fg);
        }
        x += 26.;
    }
    p.text(pos2(x, rect.center().y), Align2::LEFT_CENTER, text, f, fg);
    r.on_hover_cursor(CursorIcon::PointingHand)
}
/// Capsule segmented control. Returns true when the selection changed.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, choices: &[(T, &str)]) -> bool {
    let mut changed = false;
    let back = ui.painter().add(Shape::Noop);
    let inner = ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(2., 4.);
        for &(v, name) in choices {
            let f = medium(13.);
            let w = ui
                .painter()
                .layout_no_wrap(name.into(), f.clone(), WHITE)
                .size()
                .x
                + 28.;
            let (rect, r) = ui.allocate_exact_size(vec2(w, 32.), Sense::click());
            let hot = focus(ui, &r, rect, 16);
            let on = *value == v;
            let fill = if on {
                Color32::WHITE
            } else {
                Color32::from_white_alpha((hot * 24.) as u8)
            };
            ui.painter().rect_filled(rect, 16, fill);
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                name,
                f,
                if on { INK } else { WHITE },
            );
            if r.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on {
                *value = v;
                changed = true;
            }
        }
    });
    ui.painter().set(
        back,
        epaint::RectShape::filled(
            inner.response.rect.expand(3.),
            19,
            Color32::from_white_alpha(20),
        ),
    );
    changed
}
/// On/off switch.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) {
    let (rect, r) = ui.allocate_exact_size(vec2(46., 28.), Sense::click());
    focus(ui, &r, rect, 14);
    let t = ui.ctx().animate_bool_with_time(r.id, *on, 0.18);
    let p = ui.painter();
    p.rect_filled(
        rect,
        14,
        Color32::from_rgb(70, 70, 74).lerp_to_gamma(ui.visuals().hyperlink_color, t),
    );
    p.circle_filled(
        pos2(rect.left() + 14. + 18. * t, rect.center().y),
        11.5,
        Color32::WHITE,
    );
    let r = r.on_hover_cursor(CursorIcon::PointingHand);
    if r.clicked() {
        *on = !*on;
    }
    r.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, *on, label));
}
/// Vertical gradient through several (position, black alpha) stops.
pub fn scrim(p: &Painter, r: Rect, vertical: bool, stops: &[(f32, u8)]) {
    for pair in stops.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let part = if vertical {
            Rect::from_min_max(
                pos2(r.left(), r.top() + r.height() * a.0),
                pos2(r.right(), r.top() + r.height() * b.0),
            )
        } else {
            Rect::from_min_max(
                pos2(r.left() + r.width() * a.0, r.top()),
                pos2(r.left() + r.width() * b.0, r.bottom()),
            )
        };
        fade(
            p,
            part,
            Color32::from_black_alpha(a.1),
            Color32::from_black_alpha(b.1),
            vertical,
        );
    }
}
/// Text laid out on at most `rows` lines with an ellipsis.
pub fn wrapped(
    p: &Painter,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    rows: usize,
) -> std::sync::Arc<Galley> {
    let mut job = text::LayoutJob::simple(text.to_owned(), font, color, width);
    job.wrap.max_rows = rows;
    job.wrap.overflow_character = Some('…');
    p.layout_job(job)
}
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    pill(ui, "", text, true)
}
pub fn small(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).size(13.).color(SOFT));
}
pub fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(bold(34.)));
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
    picture_tinted(p, r, texture, round, Color32::WHITE)
}
pub fn picture_tinted(p: &Painter, r: Rect, texture: &TextureHandle, round: u8, tint: Color32) {
    let size = texture.size_vec2();
    let scale = (r.width() / size.x).max(r.height() / size.y);
    let uv = Rect::from_center_size(pos2(0.5, 0.5), r.size() / (size * scale));
    p.add(egui::epaint::RectShape::filled(r, round, tint).with_texture(texture.id(), uv));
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
    p.rect_filled(bar, 2, Color32::from_white_alpha(70));
    p.rect_filled(
        Rect::from_min_size(bar.min, vec2(bar.width() * ratio.clamp(0., 1.), 4.)),
        2,
        Color32::WHITE,
    );
}
