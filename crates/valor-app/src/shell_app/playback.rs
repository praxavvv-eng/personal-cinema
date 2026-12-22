use super::*;

#[derive(Default)]
pub(super) struct Controls {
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
        let list: Vec<_> = g
            .files
            .iter()
            .filter(|v| v.available && Path::new(&v.item.file_path).is_file())
            .collect();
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
        self.play.last_motion = Some(Instant::now());
        self.play.last_saved = Some(Instant::now());
        self.player.events().try_iter().for_each(drop);
        if let Err(e) = self.player.ensure_render_context() {
            self.play.error = Some(e);
            return;
        }
        let tracks = self.tracks();
        self.command(Cmd::SetTrackPreferences {
            default_audio_lang: tracks.audio.map(|(_, s)| s).unwrap_or_else(|| "eng".into()),
            default_sub_lang: tracks.sub.map(|(_, s)| s).unwrap_or_else(|| "eng".into()),
            subtitles_enabled: !tracks.off,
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
    }
    fn leave(&mut self, ctx: &egui::Context) {
        self.checkpoint();
        let token = self.player.snapshot().read().token;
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
            self.command(if next {
                Cmd::Next { token }
            } else {
                Cmd::Prev { token }
            });
        }
    }
    fn keys(&mut self, ctx: &egui::Context, s: &PlayerSnapshot) {
        let token = s.token;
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
            })
        }
        if key(Key::N) {
            self.skip_item(s, true)
        }
        if key(Key::P) {
            self.skip_item(s, false)
        }
        if key(Key::ArrowLeft) || key(Key::ArrowRight) {
            self.command(Cmd::Seek {
                token,
                seconds: s.position_secs + if key(Key::ArrowLeft) { -10. } else { 10. },
                exact: true,
            });
        }
        if key(Key::ArrowUp) || key(Key::ArrowDown) {
            self.command(Cmd::SetVolume {
                token,
                volume: (s.volume + if key(Key::ArrowUp) { 5. } else { -5. }).clamp(0., 100.),
            })
        }
        let pressed = ctx.input(|i| i.key_down(Key::Space) && i.focused);
        if pressed {
            let t = self
                .play
                .held
                .get_or_insert((Instant::now(), s.speed.max(0.25), false));
            if !t.2 && t.0.elapsed() >= Duration::from_millis(320) {
                t.2 = true;
                self.command(Cmd::SetSpeed { token, speed: 2. });
            }
            ctx.request_repaint_after(Duration::from_millis(40));
        } else if let Some((_, speed, fast)) = self.play.held.take() {
            if fast {
                self.command(Cmd::SetSpeed { token, speed })
            } else if ctx.input(|i| i.focused) {
                self.command(Cmd::Toggle { token })
            }
        }
    }
    fn track_menu(&mut self, ui: &mut Ui, s: &PlayerSnapshot) {
        let token = s.token;
        ui.menu_button("Tracks", |ui| {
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
    }
    pub(super) fn player_page(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.player.pump();
        let s = self.player.snapshot().read().clone();
        let token = s.token;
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
            self.play.current = s.path.clone();
            self.play.click_due = None;
            self.play.applied = false;
            self.play.drag = None;
            self.play.error = None;
            self.play.last_motion = Some(Instant::now());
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
            !i.events.is_empty()
                && (i.pointer.delta() != egui::Vec2::ZERO
                    || i.pointer.any_down()
                    || !i.keys_down.is_empty())
        }) {
            self.play.last_motion = Some(Instant::now());
        }
        self.keys(&ctx, &s);
        if self.playing.is_none() {
            return;
        }
        let r = ui.max_rect();
        let p = ui.painter();
        p.rect_filled(r, 0, Color32::BLACK);
        let bridge = self.player.render_bridge();
        p.add(video_surface(
            r,
            self.render_error.clone(),
            Some(token),
            0.,
            false,
            move |f, w, h, c| bridge.render_frame(f, w, h, c),
        ));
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
        let show = s.state != State::Playing
            || self
                .play
                .last_motion
                .is_some_and(|t| t.elapsed().as_secs_f32() < 2.6)
            || egui::Popup::is_any_open(&ctx)
            || self.play.drag.is_some();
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
        let mut top = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_size(
                    r.min + vec2(14., 12.),
                    vec2(r.width() - 28., 46.),
                ))
                .layout(Layout::left_to_right(Align::Center)),
        );
        if top.button("‹  Library").clicked() {
            self.leave(&ctx);
            return;
        }
        if let Some(path) = &s.path {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            top.add(
                egui::Label::new(
                    RichText::new(name).background_color(Color32::from_black_alpha(170)),
                )
                .truncate(),
            );
        }
        let bar = Rect::from_min_max(
            r.left_bottom() + vec2(12., -96.),
            r.right_bottom() - vec2(12., 10.),
        );
        ui.painter()
            .rect_filled(bar, 12, Color32::from_rgba_unmultiplied(16, 18, 24, 231));
        let mut row = ui.new_child(
            UiBuilder::new()
                .max_rect(bar.shrink2(vec2(15., 9.)))
                .layout(Layout::top_down(Align::Min)),
        );
        row.spacing_mut().item_spacing = vec2(7., 5.);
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
        progress(row.painter(), line, frac);
        row.painter().circle_filled(
            line.left_center() + vec2(line.width() * frac, 0.),
            if drag.hovered() { 7. } else { 5. },
            LIT,
        );
        row.horizontal(|ui| {
            ui.spacing_mut().button_padding = vec2(8., 7.);
            if s.queue.len() > 1
                && ui
                    .add_enabled(s.queue_index > 0, Button::new("Prev"))
                    .clicked()
            {
                self.skip_item(&s, false);
            }
            if ui
                .button(if s.state == State::Paused {
                    "Play"
                } else {
                    "Pause"
                })
                .clicked()
            {
                self.command(Cmd::Toggle { token })
            }
            if s.queue.len() > 1
                && ui
                    .add_enabled(s.queue_index + 1 < s.queue.len(), Button::new("Next"))
                    .clicked()
            {
                self.skip_item(&s, true);
            }
            small(ui, format!("{} / {}", clock(at), clock(s.duration_secs)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button(if self.play.full { "Window" } else { "Full" })
                    .clicked()
                {
                    self.full(&ctx)
                }
                self.track_menu(ui, &s);
                ui.menu_button(format!("{}×", s.speed.max(0.25)), |ui| {
                    for speed in [0.5, 0.75, 1., 1.25, 1.5, 1.75, 2.] {
                        if ui.button(format!("{speed}×")).clicked() {
                            self.command(Cmd::SetSpeed { token, speed });
                            ui.close();
                        }
                    }
                });
                let mut volume = s.volume;
                ui.spacing_mut().slider_width = if r.width() > 800. { 85. } else { 50. };
                if ui
                    .add(egui::Slider::new(&mut volume, 0.0..=100.).show_value(false))
                    .changed()
                {
                    self.command(Cmd::SetVolume { token, volume });
                }
                if ui.button(if s.muted { "Sound" } else { "Mute" }).clicked() {
                    self.command(Cmd::SetMute {
                        token,
                        muted: !s.muted,
                    })
                }
            });
        });
    }
}
