use super::*;

#[derive(Default)]
pub(super) struct Controls {
    feedback: Option<(Instant, String)>,
    burst: Option<(Instant, f64, i32)>,
    speed: f64,
    previous_token: Option<u64>,
    initialized: Option<u64>,
    last_motion: Option<Instant>,
    click_due: Option<f64>,
    last_saved: Option<Instant>,
    held: Option<(Instant, f64, bool)>,
    drag: Option<f64>,
    full: bool,
    current: Option<PathBuf>,
    applied: bool,
    error: Option<String>,
}
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Tracks {
    audio: Option<(i64, String)>,
    sub: Option<(i64, String)>,
    off: bool,
}
impl ValorShellApp {
    fn command(&mut self, c: Cmd) {
        if let Err(e) = self.player.send(c) {
            self.play.error = Some(e);
        }
    }
    pub(super) fn start(&mut self, g: &Arc<Group>, fp: &str, at: f64) {
        let start = Instant::now();
        let list: Vec<_> = g.files.iter().filter(|v| v.available).collect();
        let Some(index) = list.iter().position(|v| v.item.fingerprint == fp) else {
            self.issues
                .insert(g.key.clone(), "File unavailable. Checking folders…".into());
            self.refresh();
            return;
        };
        let paths = list
            .iter()
            .map(|v| PathBuf::from(&v.item.file_path))
            .collect();
        self.playing = Some(g.clone());
        self.play = Controls::default();
        self.play.previous_token = Some(self.player.snapshot().read().token);
        *self.startup.lock() = FirstFrame {
            start: Some(start),
            ..Default::default()
        };
        self.play.speed = self.prefs.speed;
        self.play.last_motion = Some(Instant::now());
        self.play.last_saved = Some(Instant::now());
        self.player.events().try_iter().for_each(drop);
        if self.render_error.lock().is_some() {
            if let Err(e) = self.player.ensure_render_context() {
                self.play.error = Some(e);
                return;
            }
        }
        let tracks = self.tracks();
        let enabled = !tracks.off && (tracks.sub.is_some() || self.prefs.subs != "off");
        self.command(Cmd::SetTrackPreferences {
            default_audio_lang: tracks
                .audio
                .map(|(_, s)| s)
                .unwrap_or_else(|| self.prefs.audio.clone()),
            default_sub_lang: tracks
                .sub
                .map(|(_, s)| s)
                .unwrap_or_else(|| self.prefs.subs.clone()),
            subtitles_enabled: enabled,
            audio_device: "auto".into(),
        });
        self.command(Cmd::Open {
            paths,
            start_index: index,
            start_position_secs: at,
            origin: Default::default(),
            server_started: false,
        });
    }
    fn tracks(&self) -> Tracks {
        self.playing
            .as_ref()
            .and_then(|g| self.db.get_kv(&format!("tracks/{}", g.key)).ok().flatten())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }
    fn save_tracks(&self, t: &Tracks) {
        if let Some(g) = &self.playing {
            let _ = self.db.set_kv(
                &format!("tracks/{}", g.key),
                &serde_json::to_string(t).unwrap_or_default(),
            );
        }
    }
    fn position(&mut self, path: &Path, at: f64, duration: f64, done: bool) {
        let Some(file) = self.playing.as_ref().and_then(|g| {
            g.files
                .iter()
                .find(|v| Path::new(&v.item.file_path) == path)
        }) else {
            return;
        };
        if !done && (!at.is_finite() || at < 0.5 || duration <= 0. || !duration.is_finite()) {
            return;
        }
        let p = PlaybackPosition {
            fingerprint: file.item.fingerprint.clone(),
            position_secs: if done { 0. } else { at },
            duration_secs: duration,
            completed: done,
            updated_at: chrono::Utc::now(),
        };
        if self.db.save_playback_position(&p).is_ok() {
            self.shelves.dirty = true;
            self.positions.insert(p.fingerprint.clone(), p);
        } else {
            self.play.error = Some("Could not save playback position.".into());
        }
        self.play.last_saved = Some(Instant::now());
    }
    pub(super) fn checkpoint(&mut self) {
        if self.playing.is_none() {
            return;
        }
        let s = self.player.snapshot().read().clone();
        if let Some(path) = &s.path {
            if matches!(
                s.state,
                State::Playing | State::Paused | State::Seeking | State::Buffering
            ) {
                self.position(path, s.position_secs, s.duration_secs, false);
            }
        }
    }
    fn restore(&mut self, s: &PlayerSnapshot) {
        if self.play.applied
            || s.tracks.is_empty()
            || !matches!(s.state, State::Playing | State::Paused)
        {
            return;
        }
        self.play.applied = true;
        let t = self.tracks();
        for (kind, saved) in [("audio", t.audio), ("sub", t.sub)] {
            if kind == "sub" && t.off {
                self.command(Cmd::DisableSubtitles { token: s.token });
                continue;
            }
            if let Some((id, lang)) = saved {
                if let Some(v) = s
                    .tracks
                    .iter()
                    .filter(|v| !v.external && v.kind == kind)
                    .filter(|v| {
                        if lang.is_empty() {
                            v.id == id
                        } else {
                            v.language.as_deref() == Some(&lang)
                        }
                    })
                    .max_by_key(|v| v.id == id)
                {
                    if !v.selected {
                        self.command(Cmd::SelectTrack {
                            token: s.token,
                            id: v.id,
                            kind: kind.into(),
                        });
                    }
                }
            }
        }
    }
    fn full(&mut self, ctx: &egui::Context) {
        self.play.full = !self.play.full;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.play.full));
        // A monitor-sized WGL window can switch to direct presentation, leaving
        // the previous window image frozen on some Windows display drivers.
        // Keep native borderless positioning/restoration, but extend the client
        // one physical row beyond the monitor to keep desktop composition.
        #[cfg(windows)]
        if self.play.full {
            if let Some(size) = ctx.input(|i| i.viewport().monitor_size) {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(
                    size + vec2(0., 1. / ctx.pixels_per_point()),
                ));
            }
        }
        ctx.request_repaint();
    }
    fn leave(&mut self, ctx: &egui::Context) {
        self.checkpoint();
        let token = self.player.snapshot().read().token;
        self.release_hold(token, false);
        self.command(Cmd::Stop { token });
        if self.play.full {
            self.full(ctx);
        }
        self.playing = None;
        self.play = Controls::default();
        ctx.request_repaint();
    }
    fn skip_item(&mut self, s: &PlayerSnapshot, next: bool) {
        if (next && s.queue_index + 1 < s.queue.len()) || (!next && s.queue_index > 0) {
            self.checkpoint();
            let token = s.token;
            self.release_hold(token, false);
            self.command(if next {
                Cmd::Next { token }
            } else {
                Cmd::Prev { token }
            });
        }
    }
    fn toast(&mut self, text: String) {
        self.play.feedback = Some((Instant::now(), text));
    }
    fn seek_by(&mut self, s: &PlayerSnapshot, dir: i32) {
        if s.duration_secs <= 0. {
            return;
        }
        let step = self.prefs.interval as i32 * dir;
        let (from, sum) = self
            .play
            .burst
            .filter(|(t, _, _)| t.elapsed().as_secs_f32() < 0.65)
            .map_or((s.position_secs, 0), |(_, at, n)| (at, n));
        let seconds = (from + step as f64).clamp(0., s.duration_secs);
        self.play.burst = Some((Instant::now(), seconds, sum + step));
        self.command(Cmd::Seek {
            token: s.token,
            seconds,
            exact: true,
        });
        self.toast(format!("{:+}s", sum + step));
    }
    fn display_options(&mut self, token: u64) {
        self.command(Cmd::Display {
            token,
            fit: self.prefs.fit,
            scale: self.prefs.sub_size,
            outline: self.prefs.outline,
        });
    }
    fn release_hold(&mut self, token: u64, tap: bool) {
        if let Some((_, speed, fast)) = self.play.held.take() {
            if fast {
                self.command(Cmd::SetSpeed { token, speed });
                self.toast(format!("{speed}×"));
            } else if tap {
                self.command(Cmd::Toggle { token })
            }
        }
    }
    fn keys(&mut self, ctx: &egui::Context, s: &PlayerSnapshot) {
        let token = s.token;
        if !ctx.input(|i| i.focused)
            || egui::Popup::is_any_open(ctx)
            || ctx.egui_wants_keyboard_input()
        {
            self.release_hold(token, false);
            return;
        }
        let key = |k| ctx.input(|i| i.key_pressed(k));
        if key(Key::Escape) {
            if self.play.full {
                self.full(ctx)
            } else {
                self.leave(ctx)
            }
            return;
        }
        if key(Key::F) || key(Key::F11) {
            self.full(ctx)
        }
        if key(Key::M) {
            self.command(Cmd::SetMute {
                token,
                muted: !s.muted,
            });
            self.toast(if s.muted { "Sound on" } else { "Muted" }.into())
        }
        if key(Key::N) {
            self.skip_item(s, true)
        }
        if key(Key::P) {
            self.skip_item(s, false)
        }
        for (k, d) in [(Key::ArrowLeft, -1), (Key::ArrowRight, 1)] {
            if key(k) {
                self.seek_by(s, d)
            }
        }
        if key(Key::ArrowUp) || key(Key::ArrowDown) {
            let volume = (s.volume + if key(Key::ArrowUp) { 5. } else { -5. }).clamp(0., 100.);
            self.command(Cmd::SetVolume { token, volume });
            self.toast(format!("Volume  {volume:.0}%"));
        }
        if key(Key::Space) && self.play.held.is_none() {
            self.play.held = Some((Instant::now(), s.speed.max(0.25), false));
        }
        if ctx.input(|i| i.key_down(Key::Space)) {
            if let Some(t) = self.play.held.as_mut() {
                if !t.2 && t.0.elapsed() >= Duration::from_millis(320) {
                    t.2 = true;
                    self.command(Cmd::SetSpeed { token, speed: 2. });
                    self.toast("2×".into());
                } else if !t.2 {
                    ctx.request_repaint_after(Duration::from_millis(35));
                }
            }
        } else {
            self.release_hold(token, true)
        }
    }
    fn track_menu(&mut self, ui: &mut Ui, s: &PlayerSnapshot) {
        let token = s.token;
        ui.menu_button(RichText::new(icon::CAPTIONS).font(icons(20.)), |ui| {
            ui.set_max_width(320.);
            ScrollArea::vertical().max_height(300.).show(ui, |ui| {
                for kind in ["audio", "sub"] {
                    ui.strong(if kind == "audio" {
                        "Audio"
                    } else {
                        "Subtitles"
                    });
                    if kind == "sub" && ui.button("Off").clicked() {
                        let mut t = self.tracks();
                        t.off = true;
                        self.save_tracks(&t);
                        self.command(Cmd::DisableSubtitles { token });
                        ui.close();
                    }
                    for v in s.tracks.iter().filter(|v| v.kind == kind) {
                        let name = format!(
                            "{}  {}  {}",
                            v.id,
                            v.language.as_deref().unwrap_or(""),
                            v.title.as_deref().or(v.codec.as_deref()).unwrap_or(kind)
                        );
                        if ui.selectable_label(v.selected, name).clicked() {
                            let mut t = self.tracks();
                            let choice = Some((v.id, v.language.clone().unwrap_or_default()));
                            if kind == "audio" {
                                t.audio = choice
                            } else {
                                t.off = false;
                                if !v.external {
                                    t.sub = choice;
                                }
                            }
                            self.save_tracks(&t);
                            self.command(Cmd::SelectTrack {
                                token,
                                id: v.id,
                                kind: kind.into(),
                            });
                            ui.close();
                        }
                    }
                }
                if ui.button("Open subtitle file…").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter(
                            "Subtitles",
                            &["srt", "vtt", "ass", "ssa", "sub", "idx", "sup"],
                        )
                        .pick_file()
                    {
                        self.command(Cmd::LoadSubtitle { token, path });
                    }
                    ui.close();
                }
            });
        })
        .response
        .on_hover_text("Audio and subtitles");
    }
    pub(super) fn player_page(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // eframe has swapped the buffer submitted by the previous paint callback.
        self.startup.lock().presented();
        self.player.pump();
        let s = self.player.snapshot().read().clone();
        let token = s.token;
        if self.play.previous_token == Some(token)
            && self.play.error.is_none()
            && s.state != State::Error
            && self
                .startup
                .lock()
                .start
                .is_some_and(|start| start.elapsed() < Duration::from_millis(500))
        {
            ui.painter().rect_filled(ui.max_rect(), 0, Color32::BLACK);
            ctx.request_repaint_after(Duration::from_millis(8));
            return;
        }
        self.play.previous_token = None;
        let events: Vec<_> = self.player.events().try_iter().collect();
        for e in events {
            match e {
                PlayerEvent::EndOfItem {
                    path,
                    duration_secs,
                    ..
                } => self.position(&path, 0., duration_secs, true),
                PlayerEvent::EndOfQueue { token: t } if t == token => {
                    self.leave(&ctx);
                    return;
                }
                PlayerEvent::Fatal(e) => self.play.error = Some(e),
                _ => {}
            }
        }
        if self.play.current != s.path {
            self.play.burst = None;
            self.play.feedback = None;
            self.play.held = None;
            self.play.current = s.path.clone();
            self.play.click_due = None;
            self.play.applied = false;
            self.play.drag = None;
            self.play.error = None;
            self.play.last_motion = Some(Instant::now());
        }
        if self.play.initialized != Some(token) && matches!(s.state, State::Playing | State::Paused)
        {
            self.play.initialized = Some(token);
            self.display_options(token);
            let speed = self.play.speed;
            self.command(Cmd::SetSpeed { token, speed });
        }
        self.restore(&s);
        if self
            .play
            .last_saved
            .is_none_or(|t| t.elapsed() > Duration::from_secs(4))
            && s.state == State::Playing
        {
            self.checkpoint();
        }
        if ctx.input(|i| {
            i.pointer.delta().length_sq() > 1. || i.pointer.any_pressed() || i.pointer.any_down()
        }) {
            self.play.last_motion = Some(Instant::now());
        }
        self.keys(&ctx, &s);
        if self.playing.is_none() {
            return;
        }
        let p = ui.painter().clone();
        p.rect_filled(ui.max_rect(), 0, Color32::BLACK);
        let r = if self.play.full {
            // Keep the mpv target at exact display resolution, even on a
            // compositor surface with an extra row.
            let mut rect = ui.max_rect();
            if let Some(size) = ctx.input(|i| i.viewport().monitor_size) {
                rect.max.y = rect.bottom().min(rect.top() + size.y);
            }
            rect
        } else {
            ui.max_rect()
        };
        let bridge = self.player.render_bridge();
        if !matches!(s.state, State::Loading | State::Idle | State::Error) {
            p.add(video_surface(
                r,
                self.startup.clone(),
                self.render_error.clone(),
                Some(token),
                0.,
                false,
                move |f, w, h, c| bridge.render_frame(f, w, h, c),
            ));
        }
        if let Some(message) = s
            .error_message
            .clone()
            .or_else(|| self.play.error.clone())
            .or_else(|| self.render_error.lock().clone())
        {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                message,
                FontId::proportional(16.),
                WHITE,
            );
        } else if s.state == State::Loading {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                "Opening video…",
                FontId::proportional(16.),
                WHITE,
            );
        }
        let hovering = ctx.input(|i| {
            i.pointer.hover_pos().is_some_and(|pt| {
                r.contains(pt) && (pt.y > r.bottom() - 94. || pt.y < r.top() + 56.)
            })
        });
        let show = visible(
            s.state,
            self.play
                .last_motion
                .map_or(f64::MAX, |t| t.elapsed().as_secs_f64()),
            self.prefs.hide,
            hovering,
            egui::Popup::is_any_open(&ctx),
            self.play.drag.is_some(),
        );
        if let Some((time, text)) = &self.play.feedback {
            if time.elapsed() < Duration::from_millis(800) || self.play.held.is_some_and(|v| v.2) {
                let c = r.center_top() + vec2(0., r.height() * 0.18);
                p.rect_filled(
                    Rect::from_center_size(c, vec2(128., 36.)),
                    18,
                    Color32::from_black_alpha(173),
                );
                p.text(c, Align2::CENTER_CENTER, text, medium(15.), WHITE);
            }
        }
        if show {
            fade(
                &p,
                Rect::from_min_size(r.min, vec2(r.width(), 90.)),
                Color32::from_black_alpha(175),
                Color32::TRANSPARENT,
                true,
            );
            fade(
                &p,
                Rect::from_min_max(r.left_bottom() - vec2(0., 135.), r.max),
                Color32::TRANSPARENT,
                Color32::from_black_alpha(222),
                true,
            );
        }
        ctx.request_repaint_after(Duration::from_millis(if s.state == State::Playing {
            80
        } else if s.state == State::Loading {
            30
        } else {
            230
        }));
        let mut center = r;
        if show {
            center.min.y += 65.;
            center.max.y -= 105.;
        }
        let click = ui.interact(center, ui.scope_id().with("screen"), Sense::click());
        // The first half of a double click must not pause the movie.
        let now = ctx.input(|i| i.time);
        if click.double_clicked() {
            self.play.click_due = None;
            self.full(&ctx);
        } else if click.clicked() {
            self.play.click_due =
                Some(now + ctx.options(|o| o.input_options.max_double_click_delay));
        }
        if let Some(due) = self.play.click_due {
            if now >= due {
                self.play.click_due = None;
                self.command(Cmd::Toggle { token });
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(due - now));
            }
        }
        if !show {
            ctx.set_cursor_icon(egui::CursorIcon::None);
            return;
        }
        let wide = r.width() > 820.;
        let pad = if wide { 28. } else { 14. };
        let hi = r.left_top() + vec2(pad, 14.);
        let mut top = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_size(hi, vec2(r.width() - 2. * pad, 40.)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        if tool(&mut top, icon::ARROW_LEFT, "Back to library", 38.).clicked() {
            self.leave(&ctx);
            return;
        }
        if let Some(g) = &self.playing {
            let title = self.meta.get(&g.key).map_or(&g.title, |m| &m.name);
            let suffix = g
                .files
                .iter()
                .find(|v| Some(Path::new(&v.item.file_path)) == s.path.as_deref() && g.cat != 0)
                .map(|v| {
                    format!(
                        "    /    {}",
                        episode_number(v, self.meta.get(&g.key).map(AsRef::as_ref))
                    )
                })
                .unwrap_or_default();
            top.add(
                egui::Label::new(RichText::new(format!("{title}{suffix}")).font(medium(16.)))
                    .truncate(),
            );
        }
        let bar = Rect::from_min_max(
            r.left_bottom() + vec2(pad, -89.),
            r.right_bottom() - vec2(pad, 10.),
        );
        let mut row = ui.new_child(
            UiBuilder::new()
                .max_rect(bar)
                .layout(Layout::top_down(Align::Min)),
        );
        row.spacing_mut().item_spacing = vec2(if wide { 7. } else { 2. }, 4.);
        let (seek, drag) =
            row.allocate_exact_size(vec2(row.available_width(), 20.), Sense::click_and_drag());
        if s.duration_secs > 0. {
            if (drag.dragged() || drag.clicked() || drag.drag_stopped())
                && drag.interact_pointer_pos().is_some()
            {
                let x = drag.interact_pointer_pos().unwrap().x;
                self.play.drag =
                    Some(((x - seek.left()) / seek.width()).clamp(0., 1.) as f64 * s.duration_secs);
            }
            if drag.drag_stopped() || drag.clicked() {
                if let Some(seconds) = self.play.drag.take() {
                    self.command(Cmd::Seek {
                        token,
                        seconds,
                        exact: true,
                    });
                }
            }
        }
        let at = self.play.drag.unwrap_or(s.position_secs);
        let frac = (at / s.duration_secs.max(1.)).clamp(0., 1.) as f32;
        let line = Rect::from_center_size(seek.center(), vec2(seek.width(), 4.));
        row.painter()
            .rect_filled(line, 2, Color32::from_white_alpha(90));
        row.painter().rect_filled(
            Rect::from_min_size(line.min, vec2(line.width() * frac, 4.)),
            2,
            ui.visuals().hyperlink_color,
        );
        if let Some(point) = drag.hover_pos() {
            let ratio = ((point.x - seek.left()) / seek.width()).clamp(0., 1.);
            row.painter().text(
                pos2(
                    point.x.clamp(seek.left() + 34., seek.right() - 34.),
                    seek.top() - 12.,
                ),
                Align2::CENTER_CENTER,
                clock(ratio as f64 * s.duration_secs),
                medium(13.),
                WHITE,
            );
        }
        row.painter().circle_filled(
            line.left_center() + vec2(line.width() * frac, 0.),
            if drag.hovered() { 7. } else { 5. },
            WHITE,
        );

        row.horizontal(|ui| {
            let size = if wide { 38. } else { 32. };
            if s.queue.len() > 1
                && ui
                    .add_enabled_ui(s.queue_index > 0, |ui| {
                        tool(ui, icon::SKIP_BACK, "Previous  P", size)
                    })
                    .inner
                    .clicked()
            {
                self.skip_item(&s, false);
            }
            let step = self.prefs.interval;
            if tool(ui, icon::REWIND, &format!("Back {step}s  ←"), size).clicked() {
                self.seek_by(&s, -1)
            }
            let paused = s.state == State::Paused;
            if tool(
                ui,
                if paused { icon::PLAY } else { icon::PAUSE },
                "Play or pause  Space",
                size + 5.,
            )
            .clicked()
            {
                self.command(Cmd::Toggle { token })
            }
            if tool(ui, icon::FAST_FORWARD, &format!("Forward {step}s  →"), size).clicked() {
                self.seek_by(&s, 1)
            }
            if s.queue.len() > 1
                && ui
                    .add_enabled_ui(s.queue_index + 1 < s.queue.len(), |ui| {
                        tool(ui, icon::SKIP_FORWARD, "Next  N", size)
                    })
                    .inner
                    .clicked()
            {
                self.skip_item(&s, true);
            }
            if tool(
                ui,
                if s.muted {
                    icon::VOLUME_X
                } else {
                    icon::VOLUME_2
                },
                "Mute  M",
                size,
            )
            .clicked()
            {
                self.command(Cmd::SetMute {
                    token,
                    muted: !s.muted,
                })
            }
            ui.spacing_mut().slider_width = if wide { 82. } else { 55. };
            let mut volume = s.volume;
            if ui
                .add(egui::Slider::new(&mut volume, 0.0..=100.).show_value(false))
                .on_hover_text("Volume  ↑ ↓")
                .changed()
            {
                self.command(Cmd::SetVolume { token, volume });
            }
            ui.label(
                RichText::new(format!("{}   /   {}", clock(at), clock(s.duration_secs)))
                    .font(medium(12.)),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tool(
                    ui,
                    if self.play.full {
                        icon::MINIMIZE
                    } else {
                        icon::MAXIMIZE
                    },
                    "Fullscreen  F",
                    size,
                )
                .clicked()
                {
                    self.full(&ctx)
                }
                ui.visuals_mut().button_frame = false;
                ui.spacing_mut().button_padding = vec2(7., 7.);
                ui.menu_button(RichText::new(icon::RATIO).font(icons(19.)), |ui| {
                    for (i, name) in settings::FITS.iter().enumerate() {
                        if ui.selectable_label(self.prefs.fit == i, *name).clicked() {
                            self.prefs.fit = i;
                            self.display_options(token);
                            self.save_prefs(&ctx);
                            ui.close();
                        }
                    }
                })
                .response
                .on_hover_text("Video size");
                ui.menu_button(RichText::new(icon::GAUGE).font(icons(19.)), |ui| {
                    for speed in [0.5, 0.75, 1., 1.25, 1.5, 1.75, 2.] {
                        if ui
                            .selectable_label(s.speed == speed, format!("{speed}×"))
                            .clicked()
                        {
                            self.command(Cmd::SetSpeed { token, speed });
                            self.play.speed = speed;
                            self.toast(format!("{speed}×"));
                            ui.close();
                        }
                    }
                })
                .response
                .on_hover_text(format!("Playback speed  {}×", s.speed));
                self.track_menu(ui, &s);
            });
        });
    }
}

fn visible(state: State, age: f64, delay: f64, hover: bool, menu: bool, drag: bool) -> bool {
    !matches!(state, State::Playing | State::Seeking | State::Buffering)
        || age < delay
        || hover
        || menu
        || drag
}
#[test]
fn feedback_does_not_reveal_transport() {
    for state in [State::Playing, State::Seeking, State::Buffering] {
        assert!(!visible(state, 3., 2., false, false, false));
        assert!(visible(state, 0.8, 1., false, false, false));
        for (hover, menu, drag) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            assert!(visible(state, 9., 2., hover, menu, drag));
        }
    }
    assert!(visible(State::Paused, 5., 2., false, false, false));
}
