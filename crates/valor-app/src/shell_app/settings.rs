use super::*;

#[derive(Clone, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub(super) struct Preferences {
    pub accent: [u8; 3],
    pub hide: f64,
    pub interval: u32,
    pub speed: f64,
    pub fit: usize,
    pub sub_size: f64,
    pub outline: bool,
    pub audio: String,
    pub subs: String,
}
pub(super) const FITS: [&str; 3] = ["Fit", "Fill", "Original"];
impl Default for Preferences {
    fn default() -> Self {
        Self {
            accent: [148, 102, 214],
            hide: 2.,
            interval: 10,
            speed: 1.,
            fit: 0,
            sub_size: 1.,
            outline: true,
            audio: "eng".into(),
            subs: "eng".into(),
        }
    }
}
impl Preferences {
    pub fn color(&self) -> Color32 {
        let [r, g, b] = self.accent;
        Color32::from_rgb(r, g, b)
    }
}
fn options<T: PartialEq + Copy>(ui: &mut Ui, key: &str, value: &mut T, choices: &[(T, &str)]) {
    ui.add_space(8.);
    ui.horizontal_wrapped(|ui| {
        ui.add_sized(
            vec2(168., 32.),
            egui::Label::new(RichText::new(key).font(medium(14.))),
        );
        segmented(ui, value, choices);
    });
}
fn section(ui: &mut Ui, label: &str) {
    ui.add_space(8.);
    ui.label(RichText::new(label).font(semi(19.)));
    ui.add_space(4.);
}
impl ValorShellApp {
    pub(super) fn save_prefs(&mut self, ctx: &egui::Context) {
        apply(ctx, self.prefs.color());
        if self
            .db
            .set_kv(
                "lunar/preferences",
                &serde_json::to_string(&self.prefs).unwrap(),
            )
            .is_err()
        {
            self.note = "Could not save preferences.".into();
        }
    }
    pub(super) fn settings(&mut self, ui: &mut Ui) {
        let full = ui.available_width();
        let column = full.min(800.);
        let mut area = ui.available_rect_before_wrap();
        area.min.x += ((full - column) * 0.5).floor();
        area.max.x = area.min.x + column;
        ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
            ui.set_width(column);
            self.settings_body(ui);
        });
    }
    fn settings_body(&mut self, ui: &mut Ui) {
        title(ui, "Settings");
        let old = self.prefs.clone();
        let tabs = [
            "Library",
            "Appearance",
            "Playback",
            "Subtitles & audio",
            "TMDB",
            "About",
        ];
        ui.add_space(14.);
        let choices: Vec<_> = tabs.into_iter().enumerate().collect();
        ui.horizontal(|ui| {
            ui.add_space(3.);
            segmented(ui, &mut self.settings_tab, &choices);
        });
        ui.add_space(20.);
        let mut edited = self.prefs.clone();
        let pref = &mut edited;
        let card = Frame::new()
            .fill(PANEL)
            .corner_radius(20)
            .stroke(Stroke::new(1., Color32::from_white_alpha(14)))
            .inner_margin(22);
        card.show(ui, |ui| {
        ui.set_width(ui.available_width());
        match self.settings_tab {
            0 => {
                section(ui, "Library folders");
                small(
                    ui,
                    "Choose a separate folder for each collection. Your files stay where they are.",
                );
                ui.add_space(10.);
                for (i, cat) in CATS.iter().enumerate() {
                    let group = Frame::new().inner_margin(6);
                    group.show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.strong(*cat);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let chosen = !self.roots[i].as_os_str().is_empty();
                                if ui
                                    .button(if chosen { "Change" } else { "Choose folder" })
                                    .clicked()
                                {
                                    let dialog = rfd::FileDialog::new()
                                        .set_title(format!("Choose {cat} folder"));
                                    if let Some(p) = dialog.pick_folder() {
                                        self.set_root(i, valor_core::normalize_path(&p));
                                    }
                                } else if chosen && ui.button("Disconnect").clicked() {
                                    self.set_root(i, PathBuf::new());
                                }
                            });
                        });
                        if !self.roots[i].as_os_str().is_empty() {
                            small(ui, self.roots[i].display().to_string());
                            ui.colored_label(ui.visuals().hyperlink_color, &self.status[i]);
                        }
                    });
                    ui.separator();
                }
                ui.add_space(6.);
                if ui.button("Check folders now").clicked() {
                    self.refresh();
                }
            }
            1 => {
                section(ui, "Accent color");
                small(ui, "Choose a preset or mix your own color.");
                ui.add_space(12.);
                ui.horizontal_wrapped(|ui| {
                    for (name, rgb) in [
                        ("Iris", [148, 102, 214]),
                        ("Coral", [245, 110, 111]),
                        ("Lagoon", [83, 206, 189]),
                        ("Glacier", [97, 159, 242]),
                        ("Amber", [243, 174, 76]),
                    ] {
                        let (r, response) = ui.allocate_exact_size(vec2(44., 44.), Sense::click());
                        let [red, green, blue] = rgb;
                        let hot = focus(ui, &response, r, 22);
                        ui.painter().circle_filled(
                            r.center(),
                            17. + hot,
                            Color32::from_rgb(red, green, blue),
                        );
                        if pref.accent == rgb {
                            ui.painter()
                                .circle_stroke(r.center(), 21., Stroke::new(1.5, WHITE));
                        }
                        if response.on_hover_text(name).clicked() {
                            pref.accent = rgb;
                        }
                    }
                    ui.label("Custom");
                    ui.color_edit_button_srgb(&mut pref.accent);
                });
            }
            2 => {
                section(ui, "Player controls");
                options(
                    ui,
                    "Hide controls after",
                    &mut pref.hide,
                    &[(1., "1s"), (2., "2s"), (3., "3s"), (4., "4s"), (5., "5s")],
                );
                options(
                    ui,
                    "Seek interval",
                    &mut pref.interval,
                    &[(5, "5s"), (10, "10s"), (15, "15s")],
                );
                options(
                    ui,
                    "Default speed",
                    &mut pref.speed,
                    &[
                        (0.75, "0.75×"),
                        (1., "1×"),
                        (1.25, "1.25×"),
                        (1.5, "1.5×"),
                        (2., "2×"),
                    ],
                );
                options(
                    ui,
                    "Video size",
                    &mut pref.fit,
                    &[(0, "Fit"), (1, "Fill"), (2, "Original")],
                );
                small(ui,"Fit shows the entire frame. Fill crops the edges. Original uses the source size.");
                section(ui, "Shortcuts");
                small(ui,"Space to play or pause   ·   Hold Space for 2×   ·   F for fullscreen   ·   Esc to go back");
                small(ui,"Left / Right to seek   ·   Up / Down for volume   ·   M to mute   ·   P / N to change episode");
            }
            3 => {
                section(ui, "Subtitle appearance");
                options(
                    ui,
                    "Text size",
                    &mut pref.sub_size,
                    &[
                        (0.8, "Small"),
                        (1., "Normal"),
                        (1.25, "Large"),
                        (1.5, "Extra large"),
                    ],
                );
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    ui.add_sized(
                        vec2(168., 28.),
                        egui::Label::new(RichText::new("Outline text").font(medium(14.))),
                    );
                    switch(ui, &mut pref.outline, "Outline text subtitles");
                });
                small(
                    ui,
                    "Embedded styling and image-based subtitles may override these settings.",
                );
                section(ui, "Preferred languages");
                for (kind, lang) in [("Audio", &mut pref.audio), ("Subtitles", &mut pref.subs)] {
                    let mut all = vec![
                        ("eng", "English"),
                        ("hin", "Hindi"),
                        ("kor", "Korean"),
                        ("jpn", "Japanese"),
                        ("", "Auto"),
                    ];
                    if kind == "Subtitles" {
                        all.push(("off", "Off"));
                    }
                    let mut picked = all
                        .iter()
                        .position(|(id, _)| *id == lang.as_str())
                        .unwrap_or(usize::MAX);
                    let choices: Vec<_> = all
                        .iter()
                        .enumerate()
                        .map(|(i, (_, label))| (i, *label))
                        .collect();
                    ui.add_space(8.);
                    ui.horizontal_wrapped(|ui| {
                        ui.add_sized(vec2(96., 32.), egui::Label::new(kind));
                        if segmented(ui, &mut picked, &choices) {
                            *lang = all[picked].0.to_owned();
                        }
                    });
                }
                small(
                    ui,
                    "Choosing a track during playback overrides these defaults for that series.",
                );
            }
            4 => {
                section(ui, "The Movie Database");
                small(
                    ui,
                    if self.has_key {
                        "Credential saved on this device"
                    } else {
                        "Offline library  ·  No credential saved"
                    },
                );
                small(ui,"Use a v3 API key or a v4 read token. Saved in Windows Credential Manager. Clear and save to work offline.");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.token)
                            .password(true)
                            .hint_text("TMDB key or token")
                            .desired_width((ui.available_width() - 125.).max(140.)),
                    );
                    if primary(ui, "Save").clicked() {
                        self.token = self.token.trim().into();
                        self.note = if credentials::save(&self.token) {
                            self.has_key = !self.token.is_empty();
                            self.refresh();
                            if self.token.is_empty() {
                                "Credential cleared.".into()
                            } else {
                                "Credential saved. Checking metadata…".into()
                            }
                        } else {
                            "Windows could not store this credential.".into()
                        };
                    }
                });
                if let Some(error) = self.issues.values().next() {
                    small(ui, error);
                }
                ui.add_space(12.);
            }
            _ => {
                ui.add_space(20.);
                ui.horizontal(|ui| {
                    ui.image((self.lunar.id(), vec2(40., 40.)));
                    ui.label(RichText::new("Lunar").font(bold(23.)));
                });
                if let Some(ms) = self.startup.lock().elapsed_ms {
                    small(
                        ui,
                        format!(
                            "Last playback start   {ms} ms to first nonblack frame (estimated)"
                        ),
                    );
                }
                small(
                    ui,
                    concat!("Windows x64   ·   Version ", env!("CARGO_PKG_VERSION")),
                );
                small(
                    ui,
                    "Built on Valor by harsheye under the MIT license. Playback powered by libmpv.",
                );
                small(ui,"Inter and Lucide. See LICENSE and ThirdParty.txt in the application folder.");
                ui.add_space(16.);
                ui.image((self.logo.id(), vec2(64., 46.)));
                small(
                    ui,
                    "This product uses the TMDB API but is not endorsed or certified by TMDB.",
                );
            }
        }
        });
        self.prefs = edited;
        if old != self.prefs {
            self.save_prefs(ui.ctx())
        }
        if !self.note.is_empty() {
            ui.add_space(8.);
            ui.label(&self.note);
        }
    }
}
