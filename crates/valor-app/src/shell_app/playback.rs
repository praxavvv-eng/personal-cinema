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
        .gap(16.)
        .width(width)
        .frame(
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(30, 30, 33, 247))
                .corner_radius(22)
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
        } else if matches!(s.state, State::Loading | State::Buffering) {
            spinner(&p, r.center(), ctx.input(|i| i.time));
            ctx.request_repaint_after(Duration::from_millis(30));
        }
        let hovering = ctx.input(|i| {
            i.pointer.hover_pos().is_some_and(|pt| {
                r.contains(pt) && (pt.y > r.bottom() - 170. || pt.y < r.top() + 84.)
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
        // Controls dissolve in and out instead of snapping.
        let opacity = ctx.animate_bool_with_time(egui::Id::unique("player-chrome"), show, 0.24);
        ctx.request_repaint_after(Duration::from_millis(if s.state == State::Playing {
            80
        } else if s.state == State::Loading {
            30
        } else {
            230
        }));
        let mut center = r;
        if show {
            center.min.y += 80.;
            center.max.y -= 160.;
        }
        let click = ui.interact(center, ui.scope_id().with("screen"), Sense::click());
        // The first half of a double click must not pause the movie.
        let now = ctx.input(|i| i.time);
        if click.double_clicked() {
            self.play.click_due = None;
            self.full(&ctx);
        } else if click.clicked() && !egui::Popup::is_any_open(&ctx) {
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
        if let Some((time, text)) = &self.play.feedback {
            if time.elapsed() < Duration::from_millis(800) || self.play.held.is_some_and(|v| v.2) {
                let c = r.center_top() + vec2(0., r.height() * 0.17);
                let text = p.layout_no_wrap(text.clone(), semi(15.), WHITE);
                let back = Rect::from_center_size(c, vec2((text.size().x + 44.).max(96.), 40.));
                glass(&p, back, 20, 0.);
                p.galley(c - text.size() * 0.5, text, WHITE);
            }
        }
        // Offer the following episode during the closing seconds.
        let remaining = s.duration_secs - s.position_secs;
        if s.queue_index + 1 < s.queue.len()
            && s.duration_secs > 120.
            && remaining > 0.
            && remaining < 30.
            && matches!(s.state, State::Playing | State::Paused)
        {
            // Fixed height, so it never moves away from a pointer that wakes the controls.
            let lift = 142.;
            let mut next = ui.new_child(
                UiBuilder::new()
                    .id_salt("next-up")
                    .max_rect(Rect::from_min_max(
                        pos2(r.right() - 300., r.bottom() - lift - 46.),
                        pos2(r.right() - 40., r.bottom() - lift),
                    ))
                    .layout(Layout::right_to_left(Align::Center)),
            );
            if pill(&mut next, icon::SKIP_FORWARD, "Next episode", true).clicked() {
                self.skip_item(&s, true);
                return;
            }
        }
        if !show {
            ctx.set_cursor_icon(egui::CursorIcon::None);
            if opacity <= 0. {
                return;
            }
        }
        let wide = r.width() > 900.;
        let pad = if wide { 40. } else { 18. };
        let mut faded = p.clone();
        faded.multiply_opacity(opacity);
        scrim(
            &faded,
            Rect::from_min_size(r.min, vec2(r.width(), 140.)),
            true,
            &[(0., 175), (0.5, 80), (1., 0)],
        );
        scrim(
            &faded,
            Rect::from_min_max(pos2(r.left(), r.bottom() - 300.), r.max),
            true,
            &[(0., 0), (0.4, 70), (0.7, 165), (1., 230)],
        );
        let mut chrome = ui.new_child(UiBuilder::new().id_salt("chrome").max_rect(r));
        chrome.set_opacity(opacity);
        let mut back = chrome.new_child(
            UiBuilder::new()
                .id_salt("back")
                .max_rect(Rect::from_min_size(r.min + vec2(pad, 24.), vec2(46., 46.))),
        );
        if orb(&mut back, icon::ARROW_LEFT, "Back to library  Esc", 46.).clicked() {
            self.leave(&ctx);
            return;
        }
        let loading = matches!(s.state, State::Loading | State::Idle | State::Error);
        let (title, subtitle) = self.now_playing(&s);
        // Resume position is known before the new file's duration and volume.
        // Keep the back button and title while opening, without a false 100% seek.
        if loading {
            faded.text(
                r.left_bottom() + vec2(pad, -60.),
                Align2::LEFT_BOTTOM,
                title,
                bold(28.),
                WHITE,
            );
            return;
        }

        // Volume, top right.
        let slider = if wide { 120. } else { 80. };
        let volume_box = Rect::from_min_size(
            pos2(r.right() - pad - slider - 70., r.top() + 24.),
            vec2(slider + 70., 46.),
        );
        glass(chrome.painter(), volume_box, 23, 0.);
        let mut sound = chrome.new_child(
            UiBuilder::new()
                .id_salt("sound")
                .max_rect(volume_box.shrink2(vec2(6., 4.)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        if tool(
            &mut sound,
            if s.muted {
                icon::VOLUME_X
            } else {
                icon::VOLUME_2
            },
            "Mute  M",
            36.,
        )
        .clicked()
        {
            self.command(Cmd::SetMute {
                token,
                muted: !s.muted,
            });
        }
        sound.spacing_mut().slider_width = slider;
        sound.spacing_mut().slider_rail_height = 5.;
        sound.spacing_mut().interact_size.y = 16.;
        let visuals = sound.visuals_mut();
        visuals.slider_trailing_fill = true;
        visuals.selection.bg_fill = Color32::WHITE;
        visuals.widgets.inactive.bg_fill = Color32::from_white_alpha(60);
        visuals.widgets.inactive.fg_stroke.color = WHITE;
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

        // Transport, centred on the picture.
        let step = self.prefs.interval;
        let spread = if wide { 138. } else { 100. };
        let paused = s.state == State::Paused;
        for (dx, size, dir) in [(-spread, 68., -1), (0., 90., 0), (spread, 68., 1)] {
            let rect = Rect::from_center_size(r.center() + vec2(dx, 0.), vec2(size, size));
            let button =
                chrome.interact(rect, chrome.scope_id().with(("move", dir)), Sense::click());
            let hot = focus(&chrome, &button, rect, (size * 0.5) as u8);
            let painter = chrome.painter();
            glass(painter, rect.expand(hot * 3.), 255, hot);
            let at = rect.center();
            if dir == 0 {
                if paused {
                    play_shape(painter, at + vec2(3., 0.), 34., Color32::WHITE);
                } else {
                    pause_shape(painter, at, 32., Color32::WHITE);
                }
            } else {
                glyph(
                    painter,
                    at,
                    if dir < 0 {
                        icon::ROTATE_CCW
                    } else {
                        icon::ROTATE_CW
                    },
                    36.,
                    WHITE,
                );
                painter.text(
                    at + vec2(0., 1.),
                    Align2::CENTER_CENTER,
                    step,
                    semi(11.),
                    WHITE,
                );
            }
            let hint = match dir {
                0 => "Play or pause  Space".to_owned(),
                -1 => format!("Back {step}s  ←"),
                _ => format!("Forward {step}s  →"),
            };
            if button
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(hint)
                .clicked()
            {
                if dir == 0 {
                    self.command(Cmd::Toggle { token })
                } else {
                    self.seek_by(&s, dir)
                }
            }
        }

        // Timeline.
        let y = r.bottom() - 54.;
        let seek = Rect::from_min_max(
            pos2(r.left() + pad, y - 13.),
            pos2(r.right() - pad, y + 13.),
        );
        let drag = chrome.interact(
            seek,
            chrome.scope_id().with("timeline"),
            Sense::click_and_drag(),
        );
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
        let grow = ctx.animate_bool_with_time(
            egui::Id::unique("timeline-grow"),
            drag.hovered() || drag.dragged(),
            0.14,
        );
        let thick = 5. + 4. * grow;
        let line = Rect::from_center_size(seek.center(), vec2(seek.width(), thick));
        let painter = chrome.painter().clone();
        painter.rect_filled(line, 5, Color32::from_white_alpha(70));
        painter.rect_filled(
            Rect::from_min_size(line.min, vec2(line.width() * frac, thick)),
            5,
            Color32::WHITE,
        );
        if grow > 0. {
            painter.circle_filled(
                line.left_center() + vec2(line.width() * frac, 0.),
                8. * grow,
                Color32::WHITE,
            );
        }
        for (x, text, anchor) in [
            (seek.left(), clock(at), Align2::LEFT_CENTER),
            (
                seek.right(),
                format!("−{}", clock((s.duration_secs - at).max(0.))),
                Align2::RIGHT_CENTER,
            ),
        ] {
            painter.text(
                pos2(x, y + 24.),
                anchor,
                text,
                medium(12.5),
                Color32::from_rgb(208, 208, 212),
            );
        }
        if let Some(point) = drag.hover_pos() {
            let ratio = ((point.x - seek.left()) / seek.width()).clamp(0., 1.);
            let c = pos2(
                point.x.clamp(seek.left() + 36., seek.right() - 36.),
                y - 27.,
            );
            glass(&painter, Rect::from_center_size(c, vec2(72., 28.)), 14, 0.);
            painter.text(
                c,
                Align2::CENTER_CENTER,
                clock(ratio as f64 * s.duration_secs),
                medium(13.),
                WHITE,
            );
        }

        // Options capsule, bottom right above the timeline.
        let queue = s.queue.len() > 1;
        let count = if queue { 7. } else { 5. };
        let tray = Rect::from_min_size(
            pos2(r.right() - pad - (count * 40. + 10.), y - 72.),
            vec2(count * 40. + 10., 48.),
        );
        glass(chrome.painter(), tray, 24, 0.);
        let mut side = chrome.new_child(
            UiBuilder::new()
                .id_salt("tray")
                .max_rect(tray.shrink2(vec2(5., 5.)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        side.spacing_mut().item_spacing.x = 2.;
        let size = 38.;
        self.track_menu(&mut side, &s, size, false);
        self.track_menu(&mut side, &s, size, true);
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
        if queue {
            if side
                .add_enabled_ui(s.queue_index > 0, |ui| {
                    tool(ui, icon::SKIP_BACK, "Previous episode  P", size)
                })
                .inner
                .clicked()
            {
                self.skip_item(&s, false);
            }
            if side
                .add_enabled_ui(s.queue_index + 1 < s.queue.len(), |ui| {
                    tool(ui, icon::SKIP_FORWARD, "Next episode  N", size)
                })
                .inner
                .clicked()
            {
                self.skip_item(&s, true);
            }
        }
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

        // What is playing, bottom left.
        let room = (tray.left() - r.left() - pad - 24.).max(120.);
        let heading = wrapped(
            &faded,
            &title,
            bold(if wide { 30. } else { 21. }),
            WHITE,
            room,
            1,
        );
        let base = y - 24.;
        let heading_at = pos2(r.left() + pad, base - heading.size().y);
        faded.galley(heading_at, heading, WHITE);
        if !subtitle.is_empty() {
            let line = wrapped(
                &faded,
                &subtitle,
                medium(13.5),
                Color32::from_rgb(200, 200, 205),
                room,
                1,
            );
            faded.galley(heading_at - vec2(0., line.size().y + 3.), line, SOFT);
        }
    }

    fn now_playing(&self, s: &PlayerSnapshot) -> (String, String) {
        let Some(g) = &self.playing else {
            return Default::default();
        };
        let meta = self.meta.get(&g.key);
        let title = meta
            .map(|m| m.name.as_str())
            .filter(|n| !n.is_empty())
            .unwrap_or(&g.title)
            .to_owned();
        let subtitle = g
            .files
            .iter()
            .find(|v| Some(Path::new(&v.item.file_path)) == s.path.as_deref() && g.cat != 0)
            .map(|v| {
                let number = episode_number(v, meta.map(AsRef::as_ref));
                let name = meta.and_then(|m| {
                    m.episodes
                        .get(&m.season(v)?)?
                        .get(&v.name.ep?)
                        .map(|e| e.title.clone())
                });
                match name.filter(|n| !n.is_empty()) {
                    Some(name) => format!("{number}  ·  {name}"),
                    None => number,
                }
            })
            .unwrap_or_default();
        (title, subtitle)
    }
}

fn spinner(p: &egui::Painter, c: egui::Pos2, time: f64) {
    let head = time as f32 * 5.5;
    for i in 0..22 {
        let a = head - i as f32 * 0.19;
        p.circle_filled(
            c + vec2(a.cos(), a.sin()) * 22.,
            2.2,
            Color32::from_white_alpha(255 - i * 11),
        );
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
