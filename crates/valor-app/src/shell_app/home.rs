use super::*;

/// How far the first shelf rides up over the feature artwork.
const HERO_OVERLAP: f32 = 68.;

#[derive(Default)]
pub(super) struct Shelves {
    pub dirty: bool,
    pub rows: [Vec<Arc<Group>>; 6],
    pub featured: Vec<Arc<Group>>,
    pub slide: usize,
    pub previous: usize,
    pub since: f64,
    pub changed_at: f64,
    pub results: Vec<Arc<Group>>,
    pub filter: Option<(usize, String)>,
}
pub(super) fn inset_of(width: f32) -> f32 {
    (width * 0.042).clamp(22., 80.).round()
}
fn inset(ui: &Ui) -> f32 {
    inset_of(ui.available_width())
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
    let size = r.height() * 0.22;
    for i in (0..38).rev() {
        let f = i as f32 / 38.;
        p.circle_filled(c, size * (1. + 2.2 * f), a.gamma_multiply(0.030 * (1. - f)));
    }
    picture(
        &p,
        Rect::from_center_size(c, vec2(size * 2., size * 2.)),
        lunar,
        0,
    );
}
pub(super) const NAV_HEIGHT: f32 = 86.;
impl ValorShellApp {
    /// Floating tab bar drawn above the page content.
    pub(super) fn nav(&mut self, ui: &mut Ui, bounds: Rect) {
        let roomy = bounds.width() > 1080.;
        let logo = Rect::from_center_size(
            pos2(
                bounds.left() + inset_of(bounds.width()) + 16.,
                bounds.top() + 41.,
            ),
            vec2(32., 32.),
        );
        picture(ui.painter(), logo, &self.lunar, 0);
        if roomy {
            ui.painter().text(
                logo.right_center() + vec2(10., 0.),
                Align2::LEFT_CENTER,
                "Lunar",
                bold(19.),
                WHITE,
            );
        }
        let pad = if bounds.width() > 860. { 34. } else { 24. };
        let font = medium(14.);
        let items: [(usize, &str); 7] = [
            (0, ""),
            (2, ""),
            (3, ""),
            (4, ""),
            (5, ""),
            (1, icon::SEARCH),
            (6, icon::SETTINGS),
        ];
        let widths: Vec<f32> = items
            .iter()
            .map(|(page, code)| {
                if code.is_empty() {
                    ui.painter()
                        .layout_no_wrap(PAGES[*page].into(), font.clone(), WHITE)
                        .size()
                        .x
                        + pad
                } else {
                    44.
                }
            })
            .collect();
        let total: f32 = widths.iter().sum::<f32>() + 10.;
        let left = (bounds.center().x - total * 0.5)
            .max(logo.right() + 14.)
            .round();
        let capsule = Rect::from_min_size(pos2(left, bounds.top() + 18.), vec2(total, 46.));
        glass(ui.painter(), capsule, 23, 0.);
        let indicator = ui.painter().add(egui::Shape::Noop);
        let mut x = capsule.left() + 5.;
        for (i, (page, code)) in items.into_iter().enumerate() {
            let rect = Rect::from_min_size(pos2(x, capsule.top() + 5.), vec2(widths[i], 36.));
            x += widths[i];
            let response = ui.interact(rect, ui.scope_id().with(("nav", page)), Sense::click());
            let t = focus(ui, &response, rect, 18);
            let selected = self.page == page;
            if selected {
                let time = 0.22;
                let slide = ui.ctx().animate_value_with_time(
                    egui::Id::unique("nav-x"),
                    rect.left() - capsule.left(),
                    time,
                );
                let width =
                    ui.ctx()
                        .animate_value_with_time(egui::Id::unique("nav-w"), rect.width(), time);
                ui.painter().set(
                    indicator,
                    egui::epaint::RectShape::filled(
                        Rect::from_min_size(
                            pos2(capsule.left() + slide, rect.top()),
                            vec2(width, rect.height()),
                        ),
                        18,
                        Color32::WHITE,
                    ),
                );
            } else if t > 0. {
                ui.painter()
                    .rect_filled(rect, 18, Color32::from_white_alpha((28. * t) as u8));
            }
            let fg = if selected { INK } else { WHITE };
            if code.is_empty() {
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    PAGES[page],
                    font.clone(),
                    fg,
                );
            } else {
                glyph(ui.painter(), rect.center(), code, 17., fg);
            }
            let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
            let response = if code.is_empty() {
                response
            } else {
                response.on_hover_text(PAGES[page])
            };
            if response.clicked() {
                self.page = page;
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
            ui.add_space(NAV_HEIGHT);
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
        let hovered = ui.rect_contains_pointer(rect);
        if hovered {
            for (dx, code, hint, next) in [
                (
                    26.,
                    icon::CHEVRON_LEFT,
                    "Previous feature",
                    (idx + count - 1) % count,
                ),
                (
                    rect.width() - 26.,
                    icon::CHEVRON_RIGHT,
                    "Next feature",
                    (idx + 1) % count,
                ),
            ] {
                let at = pos2(rect.left() + dx, rect.center().y);
                let mut side = ui.new_child(
                    UiBuilder::new()
                        .id_salt(hint)
                        .max_rect(Rect::from_center_size(at, vec2(38., 38.))),
                );
                if orb(&mut side, code, hint, 38.).clicked() {
                    target = Some(next)
                }
            }
        }
        // Page dots: the current one stretches into a short capsule.
        let y = rect.bottom() - HERO_OVERLAP - 26.;
        let mut x = rect.center().x - ((count - 1) as f32 * 16. + 22.) * 0.5;
        for i in 0..count {
            let grow =
                ui.ctx()
                    .animate_bool_with_time(egui::Id::unique(("dot", i)), i == idx, 0.25);
            let width = 7. + 15. * grow;
            let dot = Rect::from_min_size(pos2(x, y - 3.5), vec2(width, 7.));
            x += width + 9.;
            if ui
                .interact(
                    dot.expand2(vec2(4., 9.)),
                    ui.scope_id().with(("dot", i)),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                target = Some(i)
            }
            ui.painter()
                .rect_filled(dot, 4, Color32::from_white_alpha(90 + (165. * grow) as u8));
        }
        if self.shelves.since == 0. || hovered || !ui.input(|i| i.focused) {
            self.shelves.since = now;
        }
        let wait = 9. - (now - self.shelves.since);
        if wait <= 0. {
            target.get_or_insert((idx + 1) % count);
        }
        if let Some(next) = target {
            self.shelves.previous = idx;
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
        let view = ui.ctx().content_rect().height();
        let m = self.meta.get(&g.key).cloned().unwrap_or_default();
        let width = (w * 0.44).clamp(380., 620.).min(w - 2. * pad);
        let short = view < 620.;
        let overview = if m.overview.is_empty() {
            if g.cat == 0 {
                "A movie from your library"
            } else {
                "A series from your library"
            }
        } else {
            &m.overview
        };
        // The home feature previews two lines; details show the whole synopsis.
        let summary = wrapped(
            ui.painter(),
            overview,
            FontId::proportional(15.),
            Color32::from_rgb(210, 210, 214),
            width,
            if home { 2 } else { 60 },
        );
        let logo = self.art.load(ui.ctx(), "w500", m.title_logo.as_deref());
        let heading = if logo.is_some() {
            None
        } else {
            let size = (w * 0.043).clamp(34., if short { 44. } else { 68. });
            Some(wrapped(
                ui.painter(),
                name(g, &m),
                bold(size),
                WHITE,
                width,
                2,
            ))
        };
        let logo_size = logo.as_ref().map(|t| {
            let factor = (width * 0.8 / t.size_vec2().x)
                .min(if short { 82. } else { 140. } / t.size_vec2().y);
            t.size_vec2() * factor
        });
        let title_height = heading
            .as_ref()
            .map_or_else(|| logo_size.map_or(0., |s| s.y), |h| h.size().y);
        let bottom = if home { HERO_OVERLAP + 56. } else { 26. };
        let content = title_height + 16. + 20. + 12. + summary.size().y + 24. + 46.;
        let base = (view * if home { 0.80 } else { 0.72 }).clamp(360., 900.);
        let h = base.max(content + bottom + 92.).round();
        let (allocated, _) = ui.allocate_exact_size(
            vec2(w, if home { h - HERO_OVERLAP } else { h }),
            Sense::hover(),
        );
        let r = Rect::from_min_size(allocated.min, vec2(w, h));
        if !ui.is_rect_visible(r) {
            return r;
        }
        let p = ui.painter().clone();
        let a = ui.visuals().hyperlink_color;
        // Cross-fade from the previous feature to the new one.
        let elapsed = ui.input(|i| i.time) - self.shelves.changed_at;
        let blend = if home {
            ((elapsed / 0.7) as f32).clamp(0., 1.)
        } else {
            1.
        };
        if blend < 1. {
            ui.ctx().request_repaint();
            if let Some(old) = self.shelves.featured.get(self.shelves.previous).cloned() {
                let path = self.meta.get(&old.key).and_then(|m| m.backdrop.clone());
                if let Some(t) = self.art.load(ui.ctx(), "w1280", path.as_deref()) {
                    picture(&p, r, &t, 0);
                }
            }
        }
        let eased = blend * blend * (3. - 2. * blend);
        if let Some(t) = self.art.load(ui.ctx(), "w1280", m.backdrop.as_deref()) {
            picture_tinted(&p, r, &t, 0, Color32::WHITE.gamma_multiply(eased));
        } else {
            orbit(&p, r, a, &self.lunar)
        }
        scrim(
            &p,
            r,
            false,
            &[(0., 205), (0.28, 150), (0.52, 45), (0.72, 0)],
        );
        scrim(
            &p,
            r,
            true,
            &[(0.42, 0), (0.64, 66), (0.80, 165), (0.92, 232), (1., 255)],
        );
        let mut fading = p.clone();
        fading.multiply_opacity(eased);
        let left = r.left() + pad;
        let buttons = pos2(left, r.bottom() - bottom - 46.);
        let summary_at = buttons - vec2(0., 24. + summary.size().y);
        let meta_at = summary_at - vec2(0., 12. + 10.);
        let title_bottom = meta_at.y - 10. - 16.;
        if let Some(galley) = heading {
            let at = pos2(left, title_bottom - galley.size().y);
            fading.galley(
                at + vec2(0., 2.),
                galley.clone(),
                Color32::from_black_alpha(120),
            );
            fading.galley(at, galley, WHITE);
        } else if let (Some(t), Some(size)) = (logo, logo_size) {
            picture_tinted(
                &fading,
                Rect::from_min_size(pos2(left, title_bottom - size.y), size),
                &t,
                0,
                Color32::WHITE,
            );
        }
        let mut facts = vec![CATS[g.cat].to_owned()];
        facts.extend(m.genres.iter().take(2).cloned());
        facts.push(year(g, &m));
        if g.cat == 0 {
            if let Some(runtime) = m.runtime {
                facts.push(format!("{} hr {} min", runtime / 60, runtime % 60));
            }
        } else {
            let n = g.files.len();
            facts.push(format!("{n} episode{}", if n == 1 { "" } else { "s" }));
        }
        if m.vote_average > 0. {
            facts.push(format!("★ {:.1}", m.vote_average))
        }
        facts.retain(|s| !s.is_empty());
        let line = wrapped(
            &fading,
            &facts.join("  ·  "),
            medium(13.5),
            SOFT.lerp_to_gamma(WHITE, 0.35),
            width.max(520.).min(w - 2. * pad),
            1,
        );
        fading.galley(pos2(left, meta_at.y - line.size().y * 0.5), line, SOFT);
        fading.galley(summary_at, summary, WHITE);
        let mut row = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_size(buttons, vec2(w - 2. * pad, 46.)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        row.spacing_mut().item_spacing.x = 12.;
        let resume = self.latest(g).map(|(v, pos)| {
            let label = if g.cat == 0 {
                "Resume".to_owned()
            } else {
                format!("Resume {}", episode_number(v, Some(&m)))
            };
            (v.item.fingerprint.clone(), pos.position_secs, label)
        });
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
        if let Some((fp, at, label)) = resume {
            if pill(&mut row, icon::PLAY, &label, true).clicked() {
                self.start(g, &fp, at)
            }
            if !home && orb(&mut row, icon::ROTATE_CCW, "Start over", 46.).clicked() {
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
        } else if orb(&mut row, icon::ELLIPSIS, "Match or refresh metadata", 46.).clicked() {
            self.match_open = !self.match_open;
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
        let h = (width * if portrait { 1.5 } else { 0.5625 }).round();
        let (rect, response) = ui.allocate_exact_size(vec2(width, h + 54.), Sense::click());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let hot = focus(ui, &response, rect, 14);
        let slot = Rect::from_min_size(rect.min, vec2(width, h));
        // Lift the artwork toward the viewer, like a focused tvOS tile.
        let cover = slot.expand2(vec2(width, h) * 0.022 * hot);
        let m = self.meta.get(&g.key).cloned().unwrap_or_default();
        let mut detail = caption(g, &m);
        let mut progress_info = None;
        let mut still = None;
        let mut left_text = String::new();
        if let Some((v, pos)) = self.latest(g) {
            progress_info = Some((
                v.item.fingerprint.clone(),
                pos.position_secs,
                pos.duration_secs,
            ));
            if watch {
                let season = m.season(v);
                let episode = season
                    .and_then(|sn| m.episodes.get(&sn))
                    .and_then(|e| e.get(&v.name.ep?));
                still = episode.and_then(|ep| ep.still_path.as_deref());
                let left = ((pos.duration_secs - pos.position_secs) / 60.)
                    .ceil()
                    .max(1.);
                left_text = format!("{left:.0} min left");
                detail = if g.cat == 0 {
                    "Movie".into()
                } else {
                    let number = episode_number(v, Some(&m));
                    match episode.map(|e| e.title.as_str()).filter(|s| !s.is_empty()) {
                        Some(title) => format!("{number}  ·  {title}"),
                        None => number,
                    }
                };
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
        if hot > 0. {
            p.add(
                egui::epaint::Shadow {
                    offset: [0, 10],
                    blur: 28,
                    spread: 2,
                    color: Color32::from_black_alpha((220. * hot) as u8),
                }
                .as_shape(cover, 12),
            );
        }
        p.rect_filled(cover, 12, TILE);
        if let Some(t) = art {
            picture(p, cover, &t, 12)
        } else {
            let cp = p.with_clip_rect(cover.shrink(1.).intersect(ui.clip_rect()));
            fade(
                &cp,
                cover.shrink(3.),
                accent.gamma_multiply(0.30),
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
        if let Some((_, at, len)) = &progress_info {
            let ratio = (*at / len.max(1.)) as f32;
            if watch {
                scrim(
                    p,
                    Rect::from_min_max(pos2(cover.left(), cover.bottom() - 60.), cover.max)
                        .shrink2(vec2(1., 0.)),
                    true,
                    &[(0., 0), (0.6, 150), (0.86, 196), (1., 120)],
                );
                let y = cover.bottom() - 17.;
                play_shape(p, pos2(cover.left() + 18., y), 11., Color32::WHITE);
                let text = p.layout_no_wrap(left_text, medium(12.), WHITE);
                let end = cover.right() - 12. - text.size().x;
                p.galley(pos2(end, y - text.size().y * 0.5), text, WHITE);
                progress(
                    p,
                    Rect::from_min_max(pos2(cover.left() + 30., y - 2.), pos2(end - 10., y + 2.)),
                    ratio,
                );
            } else {
                progress(p, cover.shrink2(vec2(10., 8.)), ratio);
            }
        }
        p.rect_stroke(
            cover,
            12,
            Stroke::new(1. + hot, Color32::from_white_alpha(22 + (130. * hot) as u8)),
            egui::StrokeKind::Inside,
        );
        let under = vec2(1., h + 10. + 4. * hot);
        label_at(
            ui,
            Rect::from_min_size(rect.min + under, vec2(width, 19.)),
            name(g, &m),
            14.,
            WHITE,
        );
        label_at(
            ui,
            Rect::from_min_size(rect.min + under + vec2(0., 20.), vec2(width, 17.)),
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
                        vec2((r.width() * 0.53).max(310.), 260.),
                    ))
                    .layout(Layout::top_down(Align::Min)),
            );
            body.label(
                RichText::new("Your cinema,\nunder one moon.")
                    .font(bold((r.width() * 0.043).clamp(32., 62.))),
            );
            small(&mut body, "Choose a local folder to start your library.");
            body.add_space(16.);
            if pill(&mut body, icon::FOLDER_OPEN, "Choose folders", true).clicked() {
                self.page = 6;
                self.settings_tab = 0;
            }
            return;
        }
        self.featured(ui);
        let pad = inset(ui);
        for i in 0..6 {
            let length = self.shelves.rows[i].len();
            if length == 0 {
                continue;
            }
            let portrait = i == 1;
            let gap = 18.;
            let span = ui.available_width() - pad;
            let columns = if portrait {
                (span / 205.).clamp(3.2, 9.)
            } else {
                (span / 320.).clamp(2.15, 5.4)
            };
            let width = (span / (columns.floor() + 0.3) - gap).floor();
            ui.horizontal(|ui| {
                ui.add_space(pad);
                let name = match i {
                    0 => "Continue Watching",
                    1 => "Recently Added",
                    _ => PAGES[i],
                };
                let mut open = ui
                    .add(
                        egui::Label::new(RichText::new(name).font(semi(20.)))
                            .selectable(false)
                            .sense(Sense::click()),
                    )
                    .clicked();
                if i >= 2 {
                    open |= tool(ui, icon::CHEVRON_RIGHT, "Open category", 26.).clicked();
                }
                if open && i >= 2 {
                    self.page = i;
                }
            });
            let cover = (width * if portrait { 1.5 } else { 0.5625 }).round();
            let height = cover + 54. + 24.;
            let memory = egui::Id::unique(("shelf-step", i));
            let step = ui.data_mut(|d| d.remove_temp::<f32>(memory)).unwrap_or(0.);
            let out = shelf_scroll(i, height).show_viewport(ui, |ui, v| {
                ui.set_min_size(vec2(2. * pad + (width + gap) * length as f32 - gap, height));
                if step != 0. {
                    ui.scroll_with_delta(vec2(step * (width + gap) * columns.floor(), 0.))
                }
                let start = ((v.left() - pad) / (width + gap)).floor().max(0.) as usize;
                let end = ((v.right() - pad) / (width + gap)).ceil() as usize;
                for j in start..end.min(length) {
                    let g = self.shelves.rows[i][j].clone();
                    let mut card = ui.new_child(
                        UiBuilder::new()
                            .id_salt((i, j))
                            .max_rect(Rect::from_min_size(
                                ui.max_rect().min + vec2(pad + j as f32 * (width + gap), 12.),
                                vec2(width, height - 24.),
                            ))
                            .layout(Layout::top_down(Align::Min)),
                    );
                    self.card(&mut card, &g, width, portrait, i == 0);
                }
            });
            // Paging arrows appear at the edges only while pointing at a row.
            let view = out.inner_rect;
            if ui.rect_contains_pointer(view) {
                let offset = out.state.offset().x;
                for (show, x, code, hint, dir) in [
                    (
                        offset > 1.,
                        view.left() + 26.,
                        icon::CHEVRON_LEFT,
                        "Scroll left",
                        1.,
                    ),
                    (
                        offset + view.width() < out.content_size.x - 1.,
                        view.right() - 26.,
                        icon::CHEVRON_RIGHT,
                        "Scroll right",
                        -1.,
                    ),
                ] {
                    if !show {
                        continue;
                    }
                    let at = pos2(x, view.top() + 12. + cover * 0.5);
                    let mut arrow = ui.new_child(
                        UiBuilder::new()
                            .id_salt((i, hint))
                            .max_rect(Rect::from_center_size(at, vec2(40., 40.))),
                    );
                    if orb(&mut arrow, code, hint, 40.).clicked() {
                        ui.data_mut(|d| d.insert_temp(memory, dir as f32));
                        ui.ctx().request_repaint();
                    }
                }
            }
            ui.add_space(8.);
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
