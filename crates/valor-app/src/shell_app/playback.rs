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
// All player menus use the same anchor, spacing and selected state.
fn flyout(ui: &mut Ui, code: &str, title: &str, size: f32, width: f32, body: impl FnOnce(&mut Ui)) {
    let button = tool(ui, code, title, size);
    let popup = egui::Popup::from_toggle_button_response(&button)
        .align(egui::emath::RectAlign::TOP_END)
        .align_alternatives(&[])
        .gap(46.)
        .width(width)
        .frame(
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(21, 21, 26, 250))
                .corner_radius(17)
                .inner_margin(10)
                .stroke(Stroke::new(1., Color32::from_white_alpha(28)))
                .shadow(ui.visuals().popup_shadow),
        );
    if popup.is_open() {
        let c = button.rect.center();
        ui.painter().rect_filled(
            Rect::from_center_size(c + vec2(0., size * 0.44), vec2(16., 3.)),
            2,
            ui.visuals().hyperlink_color,
        );
    }
    popup.show(|ui| {
        ui.set_width(width - 20.);
        ui.spacing_mut().item_spacing = vec2(0., 3.);
        let (heading, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::hover());
        glyph(
            ui.painter(),
            heading.left_center() + vec2(19., -2.),
            code,
            18.,
            ui.visuals().hyperlink_color.lerp_to_gamma(WHITE, 0.32),
        );
        ui.painter().text(
            heading.left_center() + vec2(39., -2.),
            Align2::LEFT_CENTER,
            title,
            bold(15.),
            WHITE,
        );
        ui.painter().hline(
            heading.x_range().shrink(8.),
            heading.bottom(),
            Stroke::new(1., Color32::from_white_alpha(24)),
        );
        ui.add_space(4.);
        let max_h = (ui.ctx().content_rect().height() - 215.).clamp(112., 360.);
        ScrollArea::vertical()
            .id_salt(title)
            .max_height(max_h)
            .auto_shrink([false, true])
            .show(ui, body);
    });
}
fn option_row(ui: &mut Ui, name: &str, note: &str, active: bool) -> bool {
    let height = if note.is_empty() { 38. } else { 54. };
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let hover = focus(ui, &response, r, 10);
    let a = ui.visuals().hyperlink_color;
    let p = ui.painter();
    if active {
        p.rect_filled(r, 10, a.gamma_multiply(0.24));
    }
    if hover > 0. {
        p.rect_filled(r, 10, Color32::from_white_alpha((hover * 24.) as u8));
    }
    let text_pos = r.left_center() + vec2(13., if note.is_empty() { 0. } else { -9. });
    label_at(
        ui,
        Rect::from_min_size(text_pos - vec2(0., 10.), vec2(r.width() - 56., 20.)),
        name,
        14.,
        WHITE,
    );
    if !note.is_empty() {
        label_at(
            ui,
            Rect::from_min_size(text_pos + vec2(0., 9.), vec2(r.width() - 56., 18.)),
            note,
            12.,
            SOFT,
        );
    }
    if active {
        glyph(
            p,
            r.right_center() - vec2(22., 0.),
            icon::CHECK,
            19.,
            a.lerp_to_gamma(WHITE, 0.48),
        );
    }
    if response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        ui.close();
        true
    } else {
        false
    }
}
fn track_text(t: &valor_player::PlayerTrack) -> (String, String) {
    let code = valor_core::normalize_language_code(t.language.as_deref(), t.title.as_deref());
    let language = valor_core::ISO_639_TABLE
        .iter()
        .find(|l| l.canonical_iso639_2t == code)
        .map(|l| l.english_name)
        .or(t.language.as_deref())
        .unwrap_or("");
    let title = t
        .title
        .as_deref()
        .unwrap_or("")
        .split('|')
        .next()
        .unwrap_or("")
        .trim();
    let name = if language.is_empty() || language == "und" {
        format!("Track {}", t.id)
    } else {
        language.to_owned()
    };
    let detail = if title.is_empty() || title.eq_ignore_ascii_case(&name) {
        t.codec.as_deref().unwrap_or("").to_uppercase()
    } else {
        title.strip_prefix(&name).unwrap_or(title).trim().to_owned()
    };
    let mut fields = vec![format!("Track {}", t.id)];
    if name == fields[0] {
        fields.clear()
    }
    if t.external {
        fields.push("External".into())
    }
    if !detail.is_empty() {
        fields.push(detail)
    }
    (name, fields.join("   ·   "))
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
        let key = |k| {
            ctx.input(|i| {
            if matches!(k, Key::ArrowUp|Key::ArrowDown|Key::ArrowLeft|Key::ArrowRight) {
                return i.key_pressed(k);
            }
            // A held toggle must not bounce fullscreen, skip multiple episodes
            // or restart temporary speed after a focus or media change.
            i.events.iter().any(|ev|matches!(ev,egui::Event::Key { key,pressed:true,repeat:false,.. } if *key==k))
        })
        };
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
    fn track_menu(&mut self, ui: &mut Ui, s: &PlayerSnapshot, size: f32, audio: bool) {
        let token = s.token;
        let (kind, code, title) = if audio {
            ("audio", icon::AUDIO_LINES, "Audio")
        } else {
            ("sub", icon::CAPTIONS, "Subtitles")
        };
        flyout(ui, code, title, size, 308., |ui| {
            let mut tracks = s.tracks.iter().filter(|t| t.kind == kind).peekable();
            if audio && tracks.peek().is_none() {
                small(ui, "No audio tracks available");
            }
            if !audio
                && option_row(
                    ui,
                    "Off",
                    "",
                    !s.tracks.iter().any(|v| v.kind == kind && v.selected),
                )
            {
                let mut t = self.tracks();
                t.off = true;
                self.save_tracks(&t);
                self.command(Cmd::DisableSubtitles { token });
            }
            for v in tracks {
                let (name, info) = track_text(v);
                if option_row(ui, &name, &info, v.selected) {
                    let mut t = self.tracks();
                    let choice = Some((v.id, v.language.clone().unwrap_or_default()));
                    if audio {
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
                }
            }
            if !audio {
                ui.add_space(4.);
                if option_row(ui, "Open subtitle file…", "", false) {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter(
                            "Subtitles",
                            &["srt", "vtt", "ass", "ssa", "sub", "idx", "sup"],
                        )
                        .pick_file()
                    {
                        self.command(Cmd::LoadSubtitle { token, path });
                    }
                }
            }
        })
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
                r.contains(pt) && (pt.y > r.bottom() - 106. || pt.y < r.top() + 56.)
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
                Rect::from_min_max(r.left_bottom() - vec2(0., 165.), r.max),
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
            center.max.y -= 112.;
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
        // Resume position is known before the new file's duration and volume.
        // Keep the back button available while opening, without a false 100% seek.
        if matches!(s.state, State::Loading | State::Idle | State::Error) {
            return;
        }
        let bar = Rect::from_min_max(
            r.left_bottom() + vec2(pad, -102.),
            r.right_bottom() - vec2(pad, 14.),
        );
        let accent = ui.visuals().hyperlink_color;
        let mut row = ui.new_child(
            UiBuilder::new()
                .max_rect(bar.shrink2(vec2(if wide { 78. } else { 68. }, 0.)))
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
        let frac = timeline_fraction(at, s.duration_secs);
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

        for (x, secs, anchor) in [
            (bar.left(), at, Align2::LEFT_CENTER),
            (bar.right(), s.duration_secs, Align2::RIGHT_CENTER),
        ] {
            p.text(
                pos2(x, seek.center().y),
                anchor,
                clock(secs),
                medium(if wide { 14. } else { 12. }),
                WHITE,
            );
        }
        let size = if wide { 43. } else { 34. };
        let gap = if wide { 8. } else { 2. };
        let mid = pos2(bar.center().x, bar.bottom() - size * 0.5 - 5.);
        let count = if s.queue.len() > 1 { 5. } else { 3. };
        let center_width = count * size + (count - 1.) * gap + 10.;
        let mut make_row = |area: Rect, right: bool| {
            let mut child = ui.new_child(UiBuilder::new().max_rect(area).layout(if right {
                Layout::right_to_left(Align::Center)
            } else {
                Layout::left_to_right(Align::Center)
            }));
            child.spacing_mut().item_spacing.x = gap;
            child
        };
        let middle = Rect::from_center_size(mid, vec2(center_width, size + 10.));
        let mut transport = make_row(middle, false);
        let step = self.prefs.interval;
        if s.queue.len() > 1
            && transport
                .add_enabled_ui(s.queue_index > 0, |ui| {
                    tool(ui, icon::SKIP_BACK, "Previous episode  P", size)
                })
                .inner
                .clicked()
        {
            self.skip_item(&s, false);
        }
        if tool(
            &mut transport,
            icon::REWIND,
            &format!("Back {step}s  ←"),
            size,
        )
        .clicked()
        {
            self.seek_by(&s, -1)
        }
        let paused = s.state == State::Paused;
        let (box_rect, toggle) =
            transport.allocate_exact_size(egui::Vec2::splat(size + 10.), Sense::click());
        let hot = focus(&transport, &toggle, box_rect, 28);
        p.circle_filled(box_rect.center(), size * 0.5 + hot * 2., WHITE);
        glyph(
            &p,
            box_rect.center() + vec2(if paused { 1.5 } else { 0. }, 0.),
            if paused { icon::PLAY } else { icon::PAUSE },
            size * 0.55,
            INK,
        );
        if toggle
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Play or pause  Space")
            .clicked()
        {
            self.command(Cmd::Toggle { token })
        }
        if tool(
            &mut transport,
            icon::FAST_FORWARD,
            &format!("Forward {step}s  →"),
            size,
        )
        .clicked()
        {
            self.seek_by(&s, 1)
        }
        if s.queue.len() > 1
            && transport
                .add_enabled_ui(s.queue_index + 1 < s.queue.len(), |ui| {
                    tool(ui, icon::SKIP_FORWARD, "Next episode  N", size)
                })
                .inner
                .clicked()
        {
            self.skip_item(&s, true);
        }
        let mut sound = make_row(
            Rect::from_min_max(
                pos2(bar.left(), middle.top()),
                pos2(middle.left() - 5., middle.bottom()),
            ),
            false,
        );
        if tool(
            &mut sound,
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
            });
        }
        sound.spacing_mut().slider_width = if wide { 108. } else { 70. };
        sound.spacing_mut().interact_size.y = 16.;
        sound.visuals_mut().slider_trailing_fill = true;
        sound.visuals_mut().selection.bg_fill = accent;
        sound.visuals_mut().widgets.inactive.fg_stroke.color = WHITE;
        let mut volume = s.volume;
        if sound
            .add(
                egui::Slider::new(&mut volume, 0.0..=100.)
                    .show_value(false)
                    .handle_shape(egui::style::HandleShape::Circle),
            )
            .on_hover_text(format!("Volume  {volume:.0}%   ↑ ↓"))
            .changed()
        {
            self.command(Cmd::SetVolume { token, volume });
        }
        let mut side = make_row(
            Rect::from_min_max(
                pos2(middle.right() + 5., middle.top()),
                pos2(bar.right(), middle.bottom()),
            ),
            true,
        );
        if tool(
            &mut side,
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
        flyout(&mut side, icon::RATIO, "Video size", size, 262., |ui| {
            let hints = [
                "Show the complete picture",
                "Crop to fill the screen",
                "Use the source resolution",
            ];
            for (i, name) in settings::FITS.iter().enumerate() {
                if option_row(ui, name, hints[i], self.prefs.fit == i) {
                    self.prefs.fit = i;
                    self.display_options(token);
                    self.save_prefs(&ctx);
                }
            }
        });
        flyout(&mut side, icon::GAUGE, "Playback speed", size, 220., |ui| {
            for speed in [0.5, 0.75, 1., 1.25, 1.5, 1.75, 2.] {
                let name = if speed == 1. {
                    "1×    Normal".to_owned()
                } else {
                    format!("{speed}×")
                };
                if option_row(ui, &name, "", (s.speed - speed).abs() < 0.001) {
                    self.command(Cmd::SetSpeed { token, speed });
                    self.play.speed = speed;
                    self.toast(format!("{speed}×"));
                }
            }
        });
        self.track_menu(&mut side, &s, size, true);
        self.track_menu(&mut side, &s, size, false);
    }
}

fn timeline_fraction(at: f64, duration: f64) -> f32 {
    if duration > 0. && duration.is_finite() && at.is_finite() {
        (at / duration).clamp(0., 1.) as f32
    } else {
        0.
    }
}

#[test]
fn resume_waits_for_duration() {
    assert_eq!(timeline_fraction(131., 0.), 0.);
    assert_eq!(timeline_fraction(131., 262.), 0.5);
    assert_eq!(timeline_fraction(131., 130.), 1.);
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

#[test]
fn readable_track_options() {
    let track = valor_player::PlayerTrack {
        id: 2,
        language: Some("ko".into()),
        title: Some("Korean HE-AAC 2.0 | release".into()),
        ..Default::default()
    };
    let (name, detail) = track_text(&track);
    assert_eq!(name, "Korean");
    assert_eq!(detail, "Track 2   ·   HE-AAC 2.0");
    let external = valor_player::PlayerTrack {
        id: 3,
        external: true,
        language: Some("eng".into()),
        codec: Some("srt".into()),
        ..Default::default()
    };
    assert_eq!(
        track_text(&external),
        ("English".into(), "Track 3   ·   External   ·   SRT".into())
    );
}
