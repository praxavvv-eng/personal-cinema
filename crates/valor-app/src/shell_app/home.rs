use super::*;

#[derive(Default)]
pub(super) struct Shelves {
    pub dirty: bool,
    pub rows: [Vec<Arc<Group>>; 6],
    pub featured: Vec<Arc<Group>>,
    pub slide: usize,
    pub since: f64,
    pub changed_at: f64,
    pub results: Vec<Arc<Group>>,
    pub filter: Option<(usize, String)>,
}
fn inset(ui: &Ui) -> f32 {
    (ui.available_width() * 0.038).clamp(20., 72.)
}
fn name<'a>(g: &'a Group, m: &'a TmdbSeriesInfo) -> &'a str {
    if m.name.is_empty() {
        &g.title
    } else {
        &m.name
    }
}
fn year(g: &Group, m: &TmdbSeriesInfo) -> String {
    if m.release_year.is_empty() {
        g.year.map(|y| y.to_string()).unwrap_or_default()
    } else {
        m.release_year.clone()
    }
}
fn caption(g: &Group, m: &TmdbSeriesInfo) -> String {
    let mut a = vec![year(g, m)];
    if m.vote_average > 0. {
        a.push(format!("{:.1}/10", m.vote_average))
    }
    if g.cat != 0 {
        a.push(format!("{} ep", g.files.len()))
    }
    a.retain(|s| !s.is_empty());
    a.join("  ·  ")
}
fn crop(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_owned();
    }
    let t = s.chars().take(n).collect::<String>();
    format!("{}…", t.rsplit_once(' ').map_or(t.as_str(), |a| a.0))
}
fn orbit(p: &egui::Painter, r: Rect, a: Color32, lunar: &egui::TextureHandle) {
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    let c = r.center() + vec2(r.width() * 0.24, 0.);
    let size = r.height() * 0.31;
    for i in (0..38).rev() {
        let f = i as f32 / 38.;
        p.circle_filled(c, size * (1. + 1.5 * f), a.gamma_multiply(0.055 * (1. - f)));
    }
    picture(
        &p,
        Rect::from_center_size(c, vec2(size * 2., size * 2.)),
        lunar,
        0,
    );
    for i in 0..3 {
        p.circle_stroke(
            c,
            size * (1.38 + 0.27 * i as f32),
            Stroke::new(1., Color32::from_white_alpha(27)),
        );
    }
}
impl ValorShellApp {
    pub(super) fn nav(&mut self, ui: &mut Ui) {
        let bounds = ui.max_rect();
        let cx = bounds.center().x;
        let a = ui.visuals().hyperlink_color;
        picture(
            ui.painter(),
            Rect::from_center_size(pos2(cx, 34.), vec2(38., 38.)),
            &self.lunar,
            0,
        );
        ui.painter().text(
            pos2(cx, 65.),
            Align2::CENTER_CENTER,
            "L U N A R",
            bold(10.),
            WHITE,
        );
        let step = ((bounds.height() - 95.) / 7.).clamp(47., 69.);
        let codes = [
            icon::HOUSE,
            icon::SEARCH,
            icon::CLAPPERBOARD,
            icon::TV,
            icon::HEART,
            icon::SPARKLES,
            icon::SETTINGS,
        ];
        for (i, code) in codes.iter().enumerate() {
            let cy = if i == 6 {
                bounds.bottom() - 38.
            } else {
                90. + (i as f32 + 0.5) * step
            };
            let c = pos2(cx, cy);
            let rect = Rect::from_center_size(c, vec2(bounds.width() - 10., step.min(59.)));
            let response = ui.interact(rect, ui.scope_id().with(i), Sense::click());
            let t = focus(ui, &response, rect, 14);
            let selected = self.page == i;
            if selected || t > 0. {
                ui.painter().rect_filled(
                    rect,
                    14,
                    if selected {
                        a.gamma_multiply(0.19)
                    } else {
                        Color32::from_white_alpha((15. * t) as u8)
                    },
                );
            }
            let fg = if selected || t > 0. { WHITE } else { SOFT };
            glyph(
                ui.painter(),
                c - vec2(0., 9.),
                code,
                20.,
                if selected {
                    a.lerp_to_gamma(WHITE, 0.32)
                } else {
                    fg
                },
            );
            ui.painter().text(
                c + vec2(0., 13.),
                Align2::CENTER_CENTER,
                PAGES[i],
                medium(10.5),
                fg,
            );
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                self.page = i;
                self.detail = None;
                self.map = None;
            }
        }
    }
    pub(super) fn rebuild(&mut self) {
        if !self.shelves.dirty {
            return;
        }
        let mut rows: [Vec<Arc<Group>>; 6] = Default::default();
        for g in &self.groups {
            rows[1].push(g.clone());
            rows[g.cat + 2].push(g.clone());
            if self.latest(g).is_some() {
                rows[0].push(g.clone())
            }
        }
        rows[0]
            .sort_by_cached_key(|g| std::cmp::Reverse(self.latest(g).map(|(_, p)| p.updated_at)));
        rows[1].sort_by_key(|g| std::cmp::Reverse(g.added));
        let mut featured = vec![];
        for has_art in [true, false] {
            for g in &rows[1] {
                if featured.len() >= 6 {
                    break;
                }
                if g.files.iter().any(|v| v.available)
                    && self.meta.get(&g.key).is_some_and(|m| m.backdrop.is_some()) == has_art
                {
                    featured.push(g.clone())
                }
            }
        }
        rows[1].truncate(24);
        self.shelves.rows = rows;
        self.shelves.featured = featured;
        self.shelves.filter = None;
        self.shelves.dirty = false;
    }
    fn featured(&mut self, ui: &mut Ui) {
        let count = self.shelves.featured.len();
        if count == 0 {
            return;
        }
        let now = ui.input(|i| i.time);
        let idx = self.shelves.slide % count;
        let g = self.shelves.featured[idx].clone();
        let rect = self.hero(ui, &g, true);
        if count < 2 || !ui.is_rect_visible(rect) {
            return;
        }
        let mut target = None;
        let center = rect.right_bottom() - vec2(inset(ui) + 44., 42.);
        let mut controls = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_center_size(center, vec2(88., 40.)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        if tool(&mut controls, icon::CHEVRON_LEFT, "Previous feature", 38.).clicked() {
            target = Some((idx + count - 1) % count)
        }
        if tool(&mut controls, icon::CHEVRON_RIGHT, "Next feature", 38.).clicked() {
            target = Some((idx + 1) % count)
        }
        if rect.width() > 800. {
            for i in 0..count {
                let c = center - vec2(65. + (count - 1 - i) as f32 * 18., 0.);
                let r = Rect::from_center_size(c, vec2(17., 26.));
                if ui
                    .interact(r, ui.scope_id().with(("dot", i)), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    target = Some(i)
                }
                ui.painter().circle_filled(
                    c,
                    if i == idx { 4.5 } else { 3. },
                    if i == idx {
                        ui.visuals().hyperlink_color
                    } else {
                        Color32::from_white_alpha(130)
                    },
                );
            }
        }
        if self.shelves.since == 0. || ui.rect_contains_pointer(rect) || !ui.input(|i| i.focused) {
            self.shelves.since = now;
        }
        let wait = 9. - (now - self.shelves.since);
        if wait <= 0. {
            target.get_or_insert((idx + 1) % count);
        }
        if let Some(next) = target {
            self.shelves.slide = next;
            self.shelves.changed_at = now;
            self.shelves.since = now;
            ui.ctx().request_repaint();
        } else {
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(wait.max(0.01)));
        }
    }
    pub(super) fn hero(&mut self, ui: &mut Ui, g: &Arc<Group>, home: bool) -> Rect {
        let w = ui.available_width();
        let pad = inset(ui);
        let h =
            (ui.ctx().content_rect().height() * if home { 0.575 } else { 0.59 }).clamp(334., 610.);
        let m = self.meta.get(&g.key).cloned().unwrap_or_default();
        let width = (w * 0.49).clamp(352., 660.).min(w - 2. * pad);
        // Details show the complete synopsis once, allowing long text to flow
        // below the fade without shifting or stretching the artwork.
        let extra = if home || m.overview.is_empty() {
            0.
        } else {
            let text =
                ui.painter()
                    .layout(m.overview.clone(), FontId::proportional(14.), WHITE, width);
            (text.size().y - if h < 400. { 54. } else { 70. })
                .max(0.)
                .ceil()
        };
        let (allocated, _) = ui.allocate_exact_size(vec2(w, h + extra), Sense::hover());
        let r = Rect::from_min_size(allocated.min, vec2(w, h));
        if !ui.is_rect_visible(allocated) {
            return r;
        }
        let p = ui.painter().clone();
        let a = ui.visuals().hyperlink_color;
        let image = self.art.load(ui.ctx(), "w1280", m.backdrop.as_deref());
        if let Some(t) = image {
            let mut area = r;
            area.min.x = area.max.x - (h * 2.12).min(w);
            picture(&p, area, &t, 0);
            fade(
                &p,
                Rect::from_min_max(
                    area.min,
                    pos2(area.left() + area.width() * 0.50, area.bottom()),
                ),
                INK,
                Color32::TRANSPARENT,
                false,
            );
        } else {
            orbit(&p, r, a, &self.lunar)
        }
        let shade = if w < 850. { 0.92 } else { 0.78 };
        fade(
            &p,
            Rect::from_min_size(r.min, vec2(w * shade, h)),
            INK,
            Color32::TRANSPARENT,
            false,
        );
        fade(
            &p,
            Rect::from_min_max(r.left_bottom() - vec2(0., h * 0.44), r.max),
            Color32::TRANSPARENT,
            INK,
            true,
        );
        let elapsed = ui.input(|i| i.time) - self.shelves.changed_at;
        if home && (0.0..0.38).contains(&elapsed) {
            p.rect_filled(
                r,
                0,
                Color32::from_black_alpha(((1. - elapsed / 0.38) * 165.) as u8),
            );
            ui.ctx().request_repaint();
        }
        if !home {
            let mut back = ui.new_child(
                UiBuilder::new()
                    .max_rect(Rect::from_min_size(r.min + vec2(pad, 12.), vec2(180., 36.)))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            if tool(&mut back, icon::ARROW_LEFT, "Back to library", 34.).clicked() {
                self.detail = None
            }
            small(&mut back, PAGES[self.page]);
        }
        let base = allocated.left_bottom() + vec2(pad, -if h < 400. { 78. } else { 92. });
        let actions = Rect::from_min_size(base, vec2(width, 45.));
        let mut row = ui.new_child(
            UiBuilder::new()
                .max_rect(actions)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let resume = self
            .latest(g)
            .map(|(v, pos)| (v.item.fingerprint.clone(), pos.position_secs));
        let first = g
            .files
            .iter()
            .find(|v| {
                v.available
                    && v.name.season != Some(0)
                    && !self
                        .positions
                        .get(&v.item.fingerprint)
                        .is_some_and(|p| p.completed)
            })
            .or_else(|| g.files.iter().find(|v| v.available));
        if let Some((fp, at)) = resume {
            if pill(&mut row, icon::PLAY, "Resume", true).clicked() {
                self.start(g, &fp, at)
            }
            if !home && tool(&mut row, icon::REFRESH_CW, "Start over", 36.).clicked() {
                self.start(g, &fp, 0.)
            }
        } else if let Some(v) = first {
            if pill(&mut row, icon::PLAY, "Play", true).clicked() {
                self.start(g, &v.item.fingerprint, 0.)
            }
        } else {
            small(&mut row, "Offline")
        }
        if home {
            if pill(&mut row, icon::INFO, "More info", false).clicked() {
                self.open(g)
            }
        } else if tool(&mut row, icon::ELLIPSIS, "Match or refresh metadata", 38.).clicked() {
            self.match_open = !self.match_open;
        }
        let line = base - vec2(0., extra) - vec2(0., if h < 400. { 86. } else { 102. });
        let mut facts = vec![CATS[g.cat].to_owned(), year(g, &m)];
        if m.vote_average > 0. {
            facts.push(format!("{:.1} / 10", m.vote_average))
        }
        facts.extend(m.genres.iter().take(2).cloned());
        if g.cat > 0 && home {
            facts.push(format!("{} episodes", g.files.len()))
        } else if g.cat == 0 {
            if let Some(runtime) = m.runtime {
                facts.insert(2, format!("{runtime} min"));
            }
        }
        facts.retain(|s| !s.is_empty());
        label_at(
            ui,
            Rect::from_center_size(line + vec2(width * 0.5, 0.), vec2(width, 23.)),
            &facts.join("   ·   "),
            13.,
            WHITE,
        );
        let overview = if m.overview.is_empty() {
            if g.cat == 0 {
                "Movie in your library"
            } else {
                "Series in your library"
            }
        } else {
            &m.overview
        };
        let mut summary = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    line + vec2(0., 17.),
                    base + vec2(width, -8.),
                ))
                .layout(Layout::top_down(Align::Min)),
        );
        summary.set_clip_rect(summary.max_rect().intersect(ui.clip_rect()));
        summary.label(
            RichText::new(if home {
                crop(
                    overview,
                    (width / 8.) as usize * if h < 400. { 2 } else { 3 },
                )
            } else {
                overview.to_owned()
            })
            .size(14.)
            .color(Color32::from_gray(217)),
        );
        let titlebox = Rect::from_min_max(
            pos2(line.x, r.top() + if home { 28. } else { 59. }),
            line + vec2(width, -22.),
        );
        if let Some(logo) = self.art.load(ui.ctx(), "w500", m.title_logo.as_deref()) {
            let factor = (titlebox.width() * 0.85 / logo.size_vec2().x)
                .min(titlebox.height().min(142.) / logo.size_vec2().y);
            let size = logo.size_vec2() * factor;
            picture(
                &p,
                Rect::from_min_size(titlebox.left_bottom() - vec2(0., size.y), size),
                &logo,
                0,
            );
        } else {
            let text = name(g, &m);
            let mut sz = (w * 0.045).clamp(34., 68.);
            loop {
                let galley = p.layout(text.into(), bold(sz), WHITE, width);
                if galley.size().y <= titlebox.height() || sz <= 21. {
                    p.with_clip_rect(titlebox.intersect(ui.clip_rect())).galley(
                        titlebox.left_bottom() - vec2(0., galley.size().y.min(titlebox.height())),
                        galley,
                        WHITE,
                    );
                    break;
                }
                sz -= 3.;
            }
        }
        r
    }
    pub(super) fn card(
        &mut self,
        ui: &mut Ui,
        g: &Arc<Group>,
        width: f32,
        portrait: bool,
        watch: bool,
    ) {
        let h = width * if portrait { 1.48 } else { 0.565 };
        let (rect, response) = ui.allocate_exact_size(vec2(width, h + 51.), Sense::click());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let hot = focus(ui, &response, rect, 12);
        let cover = Rect::from_min_size(rect.min, vec2(width, h)).translate(vec2(0., -2. * hot));
        let m = self.meta.get(&g.key).cloned().unwrap_or_default();
        let mut detail = caption(g, &m);
        let mut progress_info = None;
        let mut still = None;
        if let Some((v, pos)) = self.latest(g) {
            progress_info = Some((
                v.item.fingerprint.clone(),
                pos.position_secs,
                pos.duration_secs,
            ));
            if watch {
                let season = m.season(v);
                still = season
                    .and_then(|sn| m.episodes.get(&sn))
                    .and_then(|e| e.get(&v.name.ep?))
                    .and_then(|ep| ep.still_path.as_deref());
                let left = ((pos.duration_secs - pos.position_secs) / 60.)
                    .ceil()
                    .max(1.);
                detail = format!(
                    "{}   ·   {left:.0} min left",
                    if g.cat == 0 {
                        "Movie".into()
                    } else {
                        episode_number(v, Some(&m))
                    }
                );
            }
        }
        let art = if portrait {
            self.art.load(ui.ctx(), "w342", m.poster.as_deref())
        } else {
            self.art
                .load(ui.ctx(), "w780", still.or(m.backdrop.as_deref()))
        };
        let p = ui.painter();
        let accent = ui.visuals().hyperlink_color;
        p.rect_filled(cover, 10, TILE);
        if let Some(t) = art {
            picture(p, cover, &t, 10)
        } else {
            let cp = p.with_clip_rect(cover.shrink(1.).intersect(ui.clip_rect()));
            fade(
                &cp,
                cover.shrink(2.),
                accent.gamma_multiply(0.32),
                Color32::TRANSPARENT,
                true,
            );
            glyph(
                p,
                cover.center(),
                if portrait {
                    icon::FILM
                } else {
                    icon::CLAPPERBOARD
                },
                32.,
                SOFT,
            );
        }
        if hot > 0. && watch {
            p.rect_filled(cover, 10, Color32::from_black_alpha((hot * 65.) as u8));
            glyph(
                p,
                cover.center(),
                icon::CIRCLE_PLAY,
                32.,
                WHITE.gamma_multiply(hot),
            );
        }
        if let Some((_, at, len)) = &progress_info {
            progress(p, cover.shrink2(vec2(7., 5.)), (*at / len.max(1.)) as f32);
        }
        label_at(
            ui,
            Rect::from_min_size(cover.left_bottom() + vec2(0., 6.), vec2(width, 20.)),
            name(g, &m),
            14.,
            WHITE,
        );
        label_at(
            ui,
            Rect::from_min_size(cover.left_bottom() + vec2(0., 28.), vec2(width, 17.)),
            &detail,
            12.,
            SOFT,
        );
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            if let Some((fp, at, _)) = progress_info.filter(|_| watch) {
                self.start(g, &fp, at)
            } else {
                self.open(g)
            }
        }
    }
    pub(super) fn home(&mut self, ui: &mut Ui) {
        self.rebuild();
        if self.groups.is_empty() {
            let pad = inset(ui);
            let (r, _) = ui.allocate_exact_size(
                vec2(ui.available_width(), ui.ctx().content_rect().height() - 8.),
                Sense::hover(),
            );
            orbit(ui.painter(), r, ui.visuals().hyperlink_color, &self.lunar);
            let mut body = ui.new_child(
                UiBuilder::new()
                    .max_rect(Rect::from_min_size(
                        r.left_center() + vec2(pad, -103.),
                        vec2((r.width() * 0.53).max(310.), 240.),
                    ))
                    .layout(Layout::top_down(Align::Min)),
            );
            body.label(
                RichText::new("Your cinema,\nunder one moon.")
                    .font(bold((r.width() * 0.041).clamp(30., 58.))),
            );
            small(&mut body, "Choose a local folder to start your library.");
            body.add_space(12.);
            if pill(&mut body, icon::FOLDER_OPEN, "Choose folders", true).clicked() {
                self.page = 6;
                self.settings_tab = 0;
            }
            return;
        }
        self.featured(ui);
        let pad = inset(ui);
        for i in 0..6 {
            let list = &self.shelves.rows[i];
            if list.is_empty() {
                continue;
            }
            let length = list.len();
            let columns = ((ui.available_width() - pad) / 275.).clamp(2.15, 6.3);
            let width = ((ui.available_width() - pad) / (columns.floor() + 0.34) - 14.).floor();
            let mut step = 0.;
            ui.horizontal(|ui| {
                ui.add_space(pad);
                let name = match i {
                    0 => "Continue Watching",
                    1 => "Recently Added",
                    _ => PAGES[i],
                };
                if ui
                    .add(
                        egui::Label::new(RichText::new(name).font(bold(19.))).sense(Sense::click()),
                    )
                    .clicked()
                    && i >= 2
                {
                    self.page = i;
                }
                if i >= 2 && tool(ui, icon::CHEVRON_RIGHT, "Open category", 24.).clicked() {
                    self.page = i;
                }
                if length as f32 > columns.floor() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(pad);
                        if tool(ui, icon::CHEVRON_RIGHT, "Scroll right", 30.).clicked() {
                            step = -1.
                        }
                        if tool(ui, icon::CHEVRON_LEFT, "Scroll left", 30.).clicked() {
                            step = 1.
                        }
                    });
                }
            });
            let height = width * 0.565 + 55.;
            shelf_scroll(i, height).show_viewport(ui, |ui, v| {
                ui.set_min_size(vec2(2. * pad + (width + 14.) * length as f32 - 14., height));
                if step != 0. {
                    ui.scroll_with_delta(vec2(step * (width + 14.) * columns.floor(), 0.))
                }
                let start = ((v.left() - pad) / (width + 14.)).floor().max(0.) as usize;
                let end = ((v.right() - pad) / (width + 14.)).ceil() as usize;
                for j in start..end.min(length) {
                    let g = self.shelves.rows[i][j].clone();
                    let mut card = ui.new_child(
                        UiBuilder::new()
                            .id_salt((i, j))
                            .max_rect(Rect::from_min_size(
                                ui.max_rect().min + vec2(pad + j as f32 * (width + 14.), 0.),
                                vec2(width, height),
                            ))
                            .layout(Layout::top_down(Align::Min)),
                    );
                    self.card(&mut card, &g, width, false, i == 0);
                }
            });
            ui.add_space(14.);
        }
    }
}

fn shelf_scroll(i: usize, height: f32) -> ScrollArea {
    ScrollArea::horizontal()
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .id_salt(("shelf", i))
        .max_height(height)
        .auto_shrink([false, false])
}

#[test]
fn horizontal_shelf_preserves_swipe_offset_without_a_scrollbar() {
    let ctx = egui::Context::default();
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(680., 475.))),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let shelf = shelf_scroll(1, 180.)
                .horizontal_scroll_offset(210.)
                .show_viewport(ui, |ui, _| {
                    ui.set_min_size(vec2(1600., 180.));
                });
            assert!((shelf.state.clamped_offset().x - 210.).abs() < 1.);
        });
        // An empty shelf viewport must never paint a scroll track or thumb.
        assert!(!output.shapes.iter().any(|s| matches!(&s.shape,egui::Shape::Rect(rect) if rect.rect.width()>80. && rect.rect.height()<20.)));
    }
}
