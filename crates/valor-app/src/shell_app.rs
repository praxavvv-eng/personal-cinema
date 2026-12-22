use eframe::egui;
fn vertical_padding(strip: &[u8], height: usize) -> Option<usize> {
    let stride = strip.len() / height;
    let edge = |rows: &mut dyn Iterator<Item = &[u8]>| {
        for (y, row) in rows.take(height / 25 + 1).enumerate() {
            let peak = row
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|px| &px[..3])
                .copied()
                .max()?;
            if peak > 12 {
                return (peak >= 20).then_some(y);
            }
        }
        None
    };
    let low = edge(&mut strip.chunks_exact(stride))?;
    let high = edge(&mut strip.chunks_exact(stride).rev())?;
    (low.abs_diff(high) <= 2).then_some(low.min(high))
}

#[test]
fn fullscreen_padding_requires_matching_black_edges() {
    let mut pixels = vec![0; 1440 * 4];
    pixels[28 * 4..1412 * 4].fill(80);
    assert_eq!(vertical_padding(&pixels, 1440), Some(28));
    pixels[..28 * 4].fill(80);
    assert_eq!(vertical_padding(&pixels, 1440), None);
    pixels.fill(80);
    assert_eq!(vertical_padding(&pixels, 1440), Some(0));
    pixels.fill(0);
    assert_eq!(vertical_padding(&pixels, 1440), None);
}

/// Render into a persistent GPU surface. If the video thread is busy seeking,
/// blit the last frame of this item instead of the freshly cleared window.
fn video_surface(
    rect: egui::Rect,
    callback_error: std::sync::Arc<parking_lot::Mutex<Option<String>>>,
    token: Option<u64>,
    radius: f32,
    fit_height: bool,
    render: impl Fn(i32, i32, i32, bool) -> Result<bool, String> + Send + Sync + 'static,
) -> egui::Shape {
    let video_callback = egui_glow::CallbackFn::new(move |info, painter| {
        let gl = painter.gl();
        let (
            prev_fbo,
            prev_vp,
            prev_scissor_box,
            prev_scissor,
            prev_blend,
            prev_tex,
            prev_prog,
            prev_vao,
            depth,
            stencil,
        ) = unsafe {
            use egui_glow::glow::{self, HasContext};
            let fbo = gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING);
            let mut vp = [0i32; 4];
            gl.get_parameter_i32_slice(glow::VIEWPORT, &mut vp);
            let mut sb = [0i32; 4];
            gl.get_parameter_i32_slice(glow::SCISSOR_BOX, &mut sb);
            let sc = gl.is_enabled(glow::SCISSOR_TEST);
            let bl = gl.is_enabled(glow::BLEND);
            let tex = gl.get_parameter_i32(glow::ACTIVE_TEXTURE);
            let prog = gl.get_parameter_i32(glow::CURRENT_PROGRAM);
            let vao = gl.get_parameter_i32(glow::VERTEX_ARRAY_BINDING);
            (
                fbo,
                vp,
                sb,
                sc,
                bl,
                tex,
                prog,
                vao,
                gl.is_enabled(glow::DEPTH_TEST),
                gl.is_enabled(glow::STENCIL_TEST),
            )
        };
        let fbo = painter
            .intermediate_fbo()
            .map(|fb| fb.0.get() as i32)
            .unwrap_or(prev_fbo);
        let viewport = info.viewport_in_pixels();
        let clip = info.clip_rect_in_pixels();
        let (w, h) = (viewport.width_px.max(1), viewport.height_px.max(1));

        // Render mpv into an offscreen FBO of size (w, h) and blit into `fbo`
        // at `viewport`, because mpv's OpenGL FBO renderer always draws at (0, 0, w, h)
        // and ignores the caller's scissor/viewport.
        struct VideoSurface {
            last_frame: Option<u64>,
            padding: Option<i32>,
            samples: u32,
            fbo: egui_glow::glow::NativeFramebuffer,
            rbo: egui_glow::glow::NativeRenderbuffer,
            w: i32,
            h: i32,
        }
        thread_local! {
            static SURFACES: std::cell::RefCell<[Option<VideoSurface>; 2]> =
                const { std::cell::RefCell::new([None, None]) };
        }

        let index = usize::from(token.is_some());
        let surface = SURFACES.with(|cell| {
            use egui_glow::glow::{self, HasContext};
            let slot = &mut cell.borrow_mut()[index];
            let needs_new = match slot.as_ref() {
                Some(existing) => existing.w != w || existing.h != h,
                None => true,
            };
            if needs_new {
                if let Some(old) = slot.take() {
                    unsafe {
                        gl.delete_framebuffer(old.fbo);
                        gl.delete_renderbuffer(old.rbo);
                    }
                }
                unsafe {
                    if let (Ok(new_fbo), Ok(new_rbo)) =
                        (gl.create_framebuffer(), gl.create_renderbuffer())
                    {
                        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(new_fbo));
                        gl.bind_renderbuffer(glow::RENDERBUFFER, Some(new_rbo));
                        gl.renderbuffer_storage(glow::RENDERBUFFER, glow::RGBA8, w, h);
                        gl.framebuffer_renderbuffer(
                            glow::FRAMEBUFFER,
                            glow::COLOR_ATTACHMENT0,
                            glow::RENDERBUFFER,
                            Some(new_rbo),
                        );
                        gl.bind_renderbuffer(glow::RENDERBUFFER, None);
                        gl.bind_framebuffer(
                            glow::FRAMEBUFFER,
                            std::num::NonZeroU32::new(fbo as u32).map(glow::NativeFramebuffer),
                        );
                        *slot = Some(VideoSurface {
                            last_frame: None,
                            padding: None,
                            samples: 0,
                            fbo: new_fbo,
                            rbo: new_rbo,
                            w,
                            h,
                        });
                    }
                }
            }
            slot.as_ref().map(|s| {
                (
                    s.fbo.0.get() as i32,
                    token.is_some() && s.last_frame == token,
                )
            })
        });

        let Some((target_fbo, cached)) = surface else {
            return;
        };
        unsafe {
            use egui_glow::glow::{self, HasContext};
            gl.disable(glow::BLEND);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::STENCIL_TEST);
            gl.viewport(0, 0, w, h);
        }
        let fresh = match render(target_fbo, w, h, cached) {
            Ok(fresh) => {
                *callback_error.lock() = None;
                fresh
            }
            Err(error) => {
                let mut previous = callback_error.lock();
                if previous.as_deref() != Some(error.as_str()) {
                    tracing::error!("Video render callback failed: {error}");
                    *previous = Some(error);
                }
                false
            }
        };
        if fresh {
            SURFACES.with(|cell| {
                if let Some(s) = &mut cell.borrow_mut()[index] {
                    if s.last_frame != token {
                        s.padding = None;
                        s.samples = 0;
                    }
                    s.last_frame = token;
                }
            });
        }
        if fresh || cached {
            let src_fbo = target_fbo;
            unsafe {
                use egui_glow::glow::{self, HasContext};
                gl.bind_framebuffer(
                    glow::READ_FRAMEBUFFER,
                    std::num::NonZeroU32::new(src_fbo as u32).map(glow::NativeFramebuffer),
                );
                gl.bind_framebuffer(
                    glow::DRAW_FRAMEBUFFER,
                    std::num::NonZeroU32::new(fbo as u32).map(glow::NativeFramebuffer),
                );
                let padding = if fit_height && w > h && h >= 100 {
                    SURFACES.with(|cell| {
                        let mut surfaces = cell.borrow_mut();
                        let s = surfaces[index].as_mut().unwrap();
                        if fresh && s.padding.is_none() && s.samples < 180 {
                            // Bound GPU readbacks during dark opening frames.
                            if s.samples % 15 == 0 {
                                let mut strip = vec![0; 32 * h as usize * 4];
                                gl.read_pixels(
                                    w / 2 - 16,
                                    0,
                                    32,
                                    h,
                                    glow::RGBA,
                                    glow::UNSIGNED_BYTE,
                                    glow::PixelPackData::Slice(Some(&mut strip)),
                                );
                                s.padding = vertical_padding(&strip, h as usize).map(|n| n as i32);
                            }
                            s.samples += 1;
                        }
                        s.padding.unwrap_or(0)
                    })
                } else {
                    0
                };
                gl.enable(glow::SCISSOR_TEST);
                // Restrict the actual framebuffer copy, including partially scrolled previews.
                let left = viewport.left_px;
                let bottom = viewport.from_bottom_px;
                let right = (left + w).min(clip.left_px + clip.width_px);
                let top = (bottom + h).min(clip.from_bottom_px + clip.height_px);
                gl.scissor(
                    left.max(clip.left_px),
                    bottom.max(clip.from_bottom_px),
                    (right - left.max(clip.left_px)).max(0),
                    (top - bottom.max(clip.from_bottom_px)).max(0),
                );
                let radius = ((radius * info.pixels_per_point).round() as i32)
                    .min(w / 2)
                    .min(h / 2);
                let copy = |x: i32, y: i32, end: i32| {
                    gl.blit_framebuffer(
                        x,
                        y,
                        w - x,
                        end,
                        left + x,
                        bottom + y,
                        left + w - x,
                        bottom + end,
                        glow::COLOR_BUFFER_BIT,
                        glow::NEAREST,
                    );
                };
                if padding > 0 {
                    let side = (w as f64 * padding as f64 / h as f64).round() as i32;
                    gl.blit_framebuffer(
                        side,
                        padding,
                        w - side,
                        h - padding,
                        left,
                        bottom,
                        left + w,
                        bottom + h,
                        glow::COLOR_BUFFER_BIT,
                        glow::LINEAR,
                    );
                } else {
                    copy(0, radius, h - radius);
                }
                // Adjacent scanlines with the same inset share a single blit.
                let mut start = 0;
                let mut inset = radius;
                for row in 0..=radius {
                    let dy = (radius as f32 - row as f32 - 0.5).max(0.);
                    let next =
                        (radius as f32 - ((radius * radius) as f32 - dy * dy).sqrt()).ceil() as i32;
                    if next != inset || row == radius {
                        if row > start {
                            copy(inset, start, row);
                            copy(inset, h - row, h - start);
                        }
                        start = row;
                        inset = next;
                    }
                }
                gl.bind_framebuffer(
                    glow::FRAMEBUFFER,
                    std::num::NonZeroU32::new(prev_fbo as u32).map(glow::NativeFramebuffer),
                );
            }
        }
        unsafe {
            use egui_glow::glow::{self, HasContext};
            gl.viewport(prev_vp[0], prev_vp[1], prev_vp[2], prev_vp[3]);
            if depth {
                gl.enable(glow::DEPTH_TEST);
            } else {
                gl.disable(glow::DEPTH_TEST);
            }
            if stencil {
                gl.enable(glow::STENCIL_TEST);
            } else {
                gl.disable(glow::STENCIL_TEST);
            }
            gl.scissor(
                prev_scissor_box[0],
                prev_scissor_box[1],
                prev_scissor_box[2],
                prev_scissor_box[3],
            );
            if prev_scissor {
                gl.enable(glow::SCISSOR_TEST);
            } else {
                gl.disable(glow::SCISSOR_TEST);
            }
            if prev_blend {
                gl.enable(glow::BLEND);
            } else {
                gl.disable(glow::BLEND);
            }
            gl.active_texture(prev_tex as u32);
            gl.use_program(std::num::NonZeroU32::new(prev_prog as u32).map(glow::NativeProgram));
            gl.bind_vertex_array(
                std::num::NonZeroU32::new(prev_vao as u32).map(glow::NativeVertexArray),
            );
        }
    });
    egui::Shape::Callback(egui::PaintCallback {
        rect,
        callback: std::sync::Arc::new(video_callback),
    })
}

use crate::{
    credentials,
    metadata::{self, Hit, Request, TmdbSeriesInfo, Update},
};
use egui::{
    pos2, vec2, Align, Align2, Button, Color32, FontId, Frame, Key, Layout, Rect, RichText,
    ScrollArea, Sense, Stroke, Ui, UiBuilder,
};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        mpsc::{Receiver, Sender, SyncSender},
        Arc,
    },
    time::{Duration, Instant},
};
use valor_core::{Database, PlaybackPosition};
use valor_library::catalog::{Group, Roots, Video, Worker, CATS};
use valor_player::{
    PlaybackState as State, PlayerCommand as Cmd, PlayerEvent, PlayerService, PlayerSnapshot,
};
use valor_ui::{texture_cache::LruTextureCache, *};
mod playback;
const PAGES: [&str; 7] = [
    "Home",
    "Search",
    "Movies",
    "Web Series",
    "K-Dramas",
    "Anime",
    "Settings",
];
type ResultApp<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
struct Art {
    dir: PathBuf,
    cache: LruTextureCache,
    tx: SyncSender<String>,
    rx: Receiver<(String, bool)>,
    waiting: HashSet<String>,
    ready: HashSet<String>,
    failed: HashMap<String, Instant>,
}
impl Art {
    fn load(
        &mut self,
        ctx: &egui::Context,
        size: &str,
        path: Option<&str>,
    ) -> Option<egui::TextureHandle> {
        let name = path?.trim_start_matches('/');
        let key = format!("{size}_{name}");
        if self.ready.contains(&key) {
            return self
                .cache
                .get_or_request(ctx, &key, Some(&self.dir.join(&key)))
                .cloned();
        }
        if !self.waiting.contains(&key)
            && self
                .failed
                .get(&key)
                .is_none_or(|t| t.elapsed().as_secs() > 45)
            && self.tx.try_send(key.clone()).is_ok()
        {
            self.waiting.insert(key);
        }
        None
    }
}
pub struct ValorShellApp {
    db: Arc<Database>,
    worker: Worker,
    roots: Roots,
    status: [String; 4],
    groups: Vec<Arc<Group>>,
    page: usize,
    detail: Option<String>,
    season: Option<u32>,
    query: String,
    token: String,
    note: String,
    issues: HashMap<String, String>,
    meta: HashMap<String, Arc<TmdbSeriesInfo>>,
    hits: HashMap<String, Vec<Hit>>,
    search_title: String,
    match_open: bool,
    send: Sender<Request>,
    receive: Receiver<Update>,
    art: Art,
    logo: egui::TextureHandle,
    map: Option<(String, u32, u32)>,
    positions: HashMap<String, PlaybackPosition>,
    player: PlayerService,
    playing: Option<Arc<Group>>,
    play: playback::Controls,
    render_error: Arc<parking_lot::Mutex<Option<String>>>,
}
impl ValorShellApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> ResultApp<Self> {
        let ctx = cc.egui_ctx.clone();
        configure(&ctx);
        let base = directories::BaseDirs::new()
            .ok_or("Local AppData unavailable")?
            .data_local_dir()
            .join("Personal Cinema");
        Self::new_at(ctx, base, true)
    }
    fn new_at(ctx: egui::Context, base: PathBuf, native: bool) -> ResultApp<Self> {
        std::fs::create_dir_all(&base)?;
        let db = Arc::new(Database::open(base.join("cinema.sqlite3"))?);
        let roots: Roots = db
            .get_kv("roots")?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let positions = db.get_all_playback_positions()?;
        let repaint = ctx.clone();
        let worker = Worker::spawn(db.clone(), move || repaint.request_repaint());
        if native {
            let _ = worker.tx.send(roots.clone());
        }
        let (send, receive) = metadata::worker(db.clone(), ctx.clone());
        let dir = base.join("Art");
        let (tx, rx) = metadata::artwork(dir.clone(), ctx.clone());
        let art = Art {
            dir,
            cache: LruTextureCache::new(),
            tx,
            rx,
            waiting: Default::default(),
            ready: Default::default(),
            failed: Default::default(),
        };
        let repaint = ctx.clone();
        let player = PlayerService::with_frame_notifications(move || repaint.request_repaint());
        let render_error = Arc::new(parking_lot::Mutex::new(if native {
            player.ensure_render_context().err()
        } else {
            None
        }));
        Ok(Self {
            db,
            worker,
            roots,
            status: Default::default(),
            groups: vec![],
            page: 0,
            detail: None,
            season: None,
            query: String::new(),
            token: if native {
                credentials::read()
            } else {
                String::new()
            },
            note: String::new(),
            issues: Default::default(),
            meta: Default::default(),
            hits: Default::default(),
            search_title: String::new(),
            match_open: false,
            send,
            receive,
            art,
            logo: logo(&ctx),
            map: None,
            positions,
            player,
            playing: None,
            play: Default::default(),
            render_error,
        })
    }
    fn refresh(&self) {
        let _ = self.worker.tx.send(self.roots.clone());
    }
    fn drain(&mut self) {
        while let Ok(lib) = self.worker.rx.try_recv() {
            self.status = lib.status;
            let _ = self.send.send(Request::Library(lib.groups.clone()));
            self.groups = lib.groups.into_iter().map(Arc::new).collect();
            if self
                .detail
                .as_ref()
                .is_some_and(|k| !self.groups.iter().any(|g| &g.key == k))
            {
                self.detail = None;
            }
        }
        while let Ok(update) = self.receive.try_recv() {
            match update {
                Update::Info(key, m) => {
                    self.issues.remove(&key);
                    self.hits.remove(&key);
                    self.meta.insert(key, m);
                }
                Update::Choices(key, h) => {
                    self.issues.remove(&key);
                    self.hits.insert(key, h);
                }
                Update::Error(key, e) => {
                    self.issues.insert(key, e);
                }
            }
        }
        while let Ok((key, ok)) = self.art.rx.try_recv() {
            self.art.waiting.remove(&key);
            if ok {
                self.art.ready.insert(key);
            } else {
                self.art.failed.insert(key, Instant::now());
            }
        }
    }
    fn nav(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let (r, _) = ui.allocate_exact_size(vec2(width, 76.), Sense::hover());
        let c = r.left_center() + vec2(23., 0.);
        ui.painter().circle_stroke(c, 13., Stroke::new(2., LIT));
        ui.painter().add(egui::Shape::convex_polygon(
            vec![c + vec2(-3., -6.), c + vec2(-3., 6.), c + vec2(7., 0.)],
            LIT,
            Stroke::NONE,
        ));
        ui.painter().text(
            c + vec2(23., 0.),
            Align2::LEFT_CENTER,
            "Personal\nCinema",
            FontId::proportional(16.),
            WHITE,
        );
        for (i, name) in PAGES.iter().enumerate() {
            if i == 2 || i == 6 {
                ui.add_space(9.);
                ui.separator();
                ui.add_space(9.);
            }
            let (r, response) = ui.allocate_exact_size(vec2(width, 39.), Sense::click());
            let on = self.page == i;
            let hov = ui
                .ctx()
                .animate_bool_with_time(response.id, response.hovered(), 0.14);
            let p = ui.painter();
            if on || hov > 0. {
                p.rect_filled(
                    r,
                    8,
                    if on {
                        Color32::from_rgb(54, 44, 35)
                    } else {
                        TILE.gamma_multiply(hov)
                    },
                );
            }
            if on {
                p.rect_filled(
                    Rect::from_center_size(r.left_center() + vec2(3., 0.), vec2(3., 18.)),
                    2,
                    LIT,
                );
            }
            p.text(
                r.left_center() + vec2(18., 0.),
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(15.),
                if on {
                    LIT
                } else if hov > 0. {
                    WHITE
                } else {
                    SOFT
                },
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
    fn set_root(&mut self, i: usize, path: PathBuf) {
        let overlaps = self.roots.iter().enumerate().any(|(j, p)| {
            j != i
                && !p.as_os_str().is_empty()
                && (valor_core::path_is_within(&path, p) || valor_core::path_is_within(p, &path))
        });
        if !path.as_os_str().is_empty() && (path.to_string_lossy().starts_with(r"\\") || overlaps) {
            self.note =
                "Choose a separate local folder that does not overlap another category.".into();
            return;
        }
        let mut roots = self.roots.clone();
        roots[i] = path;
        if self
            .db
            .set_kv("roots", &serde_json::to_string(&roots).unwrap())
            .is_err()
        {
            self.note = "Could not save folder settings".into();
            return;
        }
        self.roots = roots;
        self.status[i] = "Checking folder…".into();
        self.note.clear();
        self.refresh();
    }

    fn settings(&mut self, ui: &mut Ui) {
        title(ui, "Settings");
        ui.add_space(8.);
        ui.label(RichText::new("Library folders").size(19.).strong());
        small(
            ui,
            "Choose separate folders. Personal Cinema reads your videos in place.",
        );
        for (i, cat) in CATS.iter().enumerate() {
            let group = Frame::new().fill(PANEL).corner_radius(10).inner_margin(12);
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
                            let dialog =
                                rfd::FileDialog::new().set_title(format!("Choose {cat} folder"));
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
                    ui.colored_label(LIT, &self.status[i]);
                }
            });
        }
        if ui.button("Check folders now").clicked() {
            self.refresh();
        }
        if !self.note.is_empty() {
            ui.colored_label(LIT, &self.note);
        }
        ui.add_space(12.);
        ui.label(RichText::new("TMDB metadata").size(19.).strong());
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
        ui.separator();
        ui.strong("Credits");
        ui.image((self.logo.id(), vec2(64., 46.)));
        small(
            ui,
            "This product uses the TMDB API but is not endorsed or certified by TMDB.",
        );
        small(
            ui,
            "Personal Cinema 1.0 • Based on Valor by harsheye. See the included licenses.",
        );
    }
    fn latest<'a>(&'a self, g: &'a Group) -> Option<(&'a Video, &'a PlaybackPosition)> {
        g.files
            .iter()
            .filter(|v| v.available)
            .filter_map(|v| Some((v, self.positions.get(&v.item.fingerprint)?)))
            .filter(|(_, p)| !p.completed && p.position_secs > 1.)
            .max_by_key(|(_, p)| p.updated_at)
    }
    fn open(&mut self, g: &Group) {
        self.detail = Some(g.key.clone());
        self.search_title = g.title.clone();
        self.map = None;
        self.match_open = self.hits.contains_key(&g.key);
        self.season = self.latest(g).and_then(|(v, _)| v.name.season).or_else(|| {
            g.files
                .iter()
                .find_map(|v| v.name.season.filter(|s| *s > 0))
        });
    }
    fn grid(&mut self, ui: &mut Ui, items: &[Arc<Group>]) {
        let w = ui.available_width();
        let cols = (((w + 10.) / 161.).floor() as usize).max(2);
        let width = ((w - (cols - 1) as f32 * 10.) / cols as f32).floor();
        for row in items.chunks(cols) {
            ui.horizontal_top(|ui| {
                for g in row {
                    let (r, b) =
                        ui.allocate_exact_size(vec2(width, width * 1.46 + 54.), Sense::click());
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let m = self.meta.get(&g.key);
                    let title = m.map_or(&g.title, |v| &v.name);
                    let rect = Rect::from_min_size(r.min, vec2(width, width * 1.46));
                    let p = ui.painter();
                    let hov = ui.ctx().animate_bool_with_time(b.id, b.hovered(), 0.15);
                    if let Some(texture) =
                        self.art
                            .load(ui.ctx(), "w342", m.and_then(|v| v.poster.as_deref()))
                    {
                        picture(p, rect, &texture, 10)
                    } else {
                        p.rect_filled(rect, 10, TILE);
                        let shade = [
                            Color32::from_rgb(106, 75, 53),
                            Color32::from_rgb(47, 87, 97),
                            Color32::from_rgb(94, 65, 84),
                            Color32::from_rgb(60, 70, 111),
                        ][g.cat];
                        p.rect_filled(rect.shrink(7.), 7, shade);
                        let initials = title
                            .split_whitespace()
                            .take(2)
                            .filter_map(|w| w.chars().next())
                            .collect::<String>()
                            .to_uppercase();
                        p.text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            initials,
                            FontId::proportional(width * 0.3),
                            WHITE,
                        );
                    }
                    if hov > 0. {
                        p.rect_stroke(
                            rect,
                            10,
                            Stroke::new(2., LIT.gamma_multiply(hov)),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let latest = self.latest(g);
                    if let Some((_, v)) = latest {
                        progress(p, rect, (v.position_secs / v.duration_secs.max(1.)) as f32);
                    }
                    label_at(
                        ui,
                        Rect::from_min_size(rect.left_bottom() + vec2(0., 7.), vec2(width, 20.)),
                        title,
                        15.,
                        WHITE,
                    );
                    let sub = if let Some((v, p)) = latest {
                        if g.cat == 0 {
                            format!("Resume • {}", clock(p.position_secs))
                        } else {
                            format!(
                                "{} • {}",
                                episode_number(v, m.map(|v| v.as_ref())),
                                clock(p.position_secs)
                            )
                        }
                    } else if !g.files.iter().any(|v| v.available) {
                        "Offline".into()
                    } else if g.cat == 0 {
                        m.map(|m| m.release_year.clone())
                            .or_else(|| g.year.map(|y| y.to_string()))
                            .unwrap_or_else(|| "Movie".into())
                    } else {
                        format!("{}  •  {} local", CATS[g.cat], g.files.len())
                    };
                    label_at(
                        ui,
                        Rect::from_min_size(rect.left_bottom() + vec2(0., 29.), vec2(width, 18.)),
                        &sub,
                        13.,
                        SOFT,
                    );
                    if b.on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(title)
                        .clicked()
                    {
                        self.open(g);
                    }
                }
            });
        }
    }
    fn browse(&mut self, ui: &mut Ui) {
        if self.page == 6 {
            self.settings(ui);
            return;
        }
        if let Some(g) = self
            .groups
            .iter()
            .find(|g| Some(&g.key) == self.detail.as_ref())
            .cloned()
        {
            self.details(ui, &g);
            return;
        }
        title(ui, PAGES[self.page]);
        ui.add_space(6.);
        if self.page == 1 {
            ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .desired_width(f32::INFINITY)
                    .hint_text("Find a film, series or local filename"),
            );
        }
        let q = self.query.trim().to_lowercase();
        let mut list: Vec<_> = self
            .groups
            .iter()
            .filter(|g| match self.page {
                0 => true,
                1 => {
                    q.is_empty()
                        || g.title.to_lowercase().contains(&q)
                        || self
                            .meta
                            .get(&g.key)
                            .is_some_and(|m| m.name.to_lowercase().contains(&q))
                        || g.files
                            .iter()
                            .any(|v| v.item.file_path.to_lowercase().contains(&q))
                }
                n => n == g.cat + 2,
            })
            .cloned()
            .collect();
        if list.is_empty() {
            ui.add_space(24.);
            let card = Frame::new().fill(PANEL).corner_radius(14).inner_margin(26);
            card.show(ui,|ui|{
                ui.set_width(ui.available_width());
                if self.page==1&&!q.is_empty(){
                    ui.heading("No matching titles");
                    small(ui,"Try a different title or filename.");
                }else{
                    let category=self.page.checked_sub(2).filter(|i|*i<4);
                    let selected=category.is_some_and(|i|!self.roots[i].as_os_str().is_empty());
                    ui.label(RichText::new(if selected{"No videos here yet"}else{"Your library starts here"}).size(23.));
                    if let Some(i)=category.filter(|_|selected){
                        small(ui,self.roots[i].display().to_string());
                        small(ui,&self.status[i]);
                    }else{
                        small(ui,"Choose a folder for your films or series. New videos appear automatically.");
                    }
                    ui.add_space(4.);
                    if primary(ui,if selected{"Manage folders"}else{"Choose folders"}).clicked(){self.page=6;}
                }
            });
            return;
        }
        if self.page == 0 {
            let mut playing: Vec<_> = list
                .iter()
                .filter(|g| self.latest(g).is_some())
                .cloned()
                .collect();
            playing.sort_by_key(|g| std::cmp::Reverse(self.latest(g).map(|(_, p)| p.updated_at)));
            if !playing.is_empty() {
                ui.heading("Continue Watching");
                self.grid(ui, &playing);
                ui.add_space(10.)
            }
            list.sort_by_key(|g| std::cmp::Reverse(g.added));
            list.truncate(30);
            ui.heading("Recently Added");
        }
        self.grid(ui, &list);
    }
}
fn episode_number(v: &Video, m: Option<&TmdbSeriesInfo>) -> String {
    let s = m.and_then(|m| m.season(v)).or(v.name.season);
    let end = v.name.end.map(|n| format!("–{n}")).unwrap_or_default();
    match (s, v.name.ep) {
        (Some(0), Some(e)) => format!("Special {e}{end}"),
        (Some(s), Some(e)) => format!("S{s:02} E{e:02}{end}"),
        (_, Some(e)) => format!("Episode {e}{end}"),
        _ => "Unnumbered".into(),
    }
}
impl eframe::App for ValorShellApp {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.drain();
        if self.playing.is_some() {
            self.player_page(ui);
            return;
        }
        let bounds = ui.max_rect();
        ui.painter().rect_filled(bounds, 0, INK);
        let width = if bounds.width() > 900. { 184. } else { 148. };
        let mut left = bounds;
        left.max.x = left.min.x + width;
        ui.painter().rect_filled(left, 0, PANEL);
        let mut nav = ui.new_child(
            UiBuilder::new()
                .max_rect(left.shrink2(vec2(10., 0.)))
                .layout(Layout::top_down(Align::Min)),
        );
        ScrollArea::vertical()
            .id_salt("rail")
            .show(&mut nav, |ui| self.nav(ui));
        let mut body = bounds;
        body.min.x = left.max.x;
        let pad = if bounds.width() > 900. { 32. } else { 16. };
        let mut content = ui.new_child(
            UiBuilder::new()
                .max_rect(body.shrink2(vec2(pad, 0.)))
                .layout(Layout::top_down(Align::Min)),
        );
        ScrollArea::vertical()
            .id_salt((self.page, &self.detail))
            .auto_shrink([false, false])
            .show(&mut content, |ui| {
                ui.add_space(pad);
                self.browse(ui);
                ui.add_space(36.);
            });
    }
    fn on_exit(&mut self, _: Option<&egui_glow::glow::Context>) {
        self.checkpoint();
        self.player.shutdown(Duration::from_secs(2));
    }
}

impl ValorShellApp {
    fn details(&mut self, ui: &mut Ui, g: &Arc<Group>) {
        let info = self.meta.get(&g.key).cloned().unwrap_or_default();
        if ui.button(format!("‹   {}", PAGES[self.page])).clicked() {
            self.detail = None;
            return;
        }
        let name = if info.name.is_empty() {
            &g.title
        } else {
            &info.name
        };
        let width = ui.available_width();
        if let Some(t) = self.art.load(ui.ctx(), "w1280", info.backdrop.as_deref()) {
            let (r, _) = ui.allocate_exact_size(
                vec2(width, (width * 0.32).clamp(142., 310.)),
                Sense::hover(),
            );
            picture(ui.painter(), r, &t, 12);
        }
        ui.add_space(4.);
        ui.horizontal_top(|ui| {
            if let Some(t) = self.art.load(ui.ctx(), "w342", info.poster.as_deref()) {
                let (r, _) = ui.allocate_exact_size(vec2(116., 174.), Sense::hover());
                picture(ui.painter(), r, &t, 9);
            }
            ui.vertical(|ui| {
                title(ui, name);
                let mut facts = vec![CATS[g.cat].to_owned()];
                if !info.release_year.is_empty() {
                    facts.push(info.release_year.clone())
                } else if let Some(y) = g.year {
                    facts.push(y.to_string())
                }
                if info.vote_average > 0. {
                    facts.push(format!("{:.1} / 10", info.vote_average))
                }
                facts.extend(info.genres.iter().take(3).cloned());
                small(ui, facts.join("   •   "));
                if !info.overview.is_empty() {
                    ui.label(&info.overview);
                }
                let resume = self
                    .latest(g)
                    .map(|(v, p)| (v.item.fingerprint.clone(), p.position_secs));
                let first = g
                    .files
                    .iter()
                    .find(|v| {
                        v.available
                            && !self
                                .positions
                                .get(&v.item.fingerprint)
                                .is_some_and(|p| p.completed)
                            && v.name.season != Some(0)
                    })
                    .or_else(|| g.files.iter().find(|v| v.available));
                ui.horizontal_wrapped(|ui| {
                    if let Some((fp, at)) = &resume {
                        if primary(ui, &format!("Resume   {}", clock(*at))).clicked() {
                            self.start(g, fp, *at);
                        }
                        if ui.button("From start").clicked() {
                            self.start(g, fp, 0.)
                        }
                    } else if let Some(file) = first {
                        if primary(ui, "Play").clicked() {
                            self.start(g, &file.item.fingerprint, 0.)
                        }
                    } else {
                        small(ui, "Offline • reconnect the drive");
                    }
                    if ui
                        .button(if info.tmdb_id > 0 {
                            "Change match"
                        } else {
                            "Match on TMDB"
                        })
                        .clicked()
                    {
                        self.match_open = !self.match_open;
                    }
                });
            });
        });
        if g.cat == 0 {
            small(ui, &g.files[0].item.file_path);
        }
        if let Some(e) = self.issues.get(&g.key) {
            small(ui, e);
        }
        if self.hits.contains_key(&g.key)
            && !self.match_open
            && ui.button("Choose a TMDB match").clicked()
        {
            self.match_open = true;
        }
        if self.match_open {
            Frame::new()
                .fill(PANEL)
                .corner_radius(10)
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        let edit = ui.add(
                            egui::TextEdit::singleline(&mut self.search_title).desired_width(190.),
                        );
                        if ui.button("Search TMDB").clicked()
                            || edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                        {
                            let _ = self
                                .send
                                .send(Request::Find((**g).clone(), self.search_title.clone()));
                            self.issues.insert(g.key.clone(), "Searching…".into());
                        }
                        if info.tmdb_id > 0 && ui.button("Refresh").clicked() {
                            let _ = self.send.send(Request::Refresh((**g).clone()));
                            self.match_open = false;
                        }
                    });
                    if let Some(hits) = self.hits.get(&g.key) {
                        if hits.is_empty() {
                            small(ui, "No results. Try another spelling.")
                        } else {
                            small(
                                ui,
                                if g.cat == 0 {
                                    "Choose the film"
                                } else {
                                    "Apply one match to the entire series folder"
                                },
                            );
                        }
                        for hit in hits {
                            if ui
                                .button(format!("{}   {}    ·    #{}", hit.title, hit.year, hit.id))
                                .on_hover_text(&hit.overview)
                                .clicked()
                            {
                                let _ = self.send.send(Request::Choose((**g).clone(), hit.id));
                                self.match_open = false;
                                self.issues
                                    .insert(g.key.clone(), "Fetching details…".into());
                            }
                        }
                    }
                });
        }
        if g.cat == 0 {
            return;
        }
        ui.add_space(12.);
        let mut seasons: Vec<_> = g.files.iter().map(|v| info.season(v)).collect();
        seasons.sort();
        seasons.dedup();
        if !seasons.contains(&self.season) {
            self.season = seasons
                .iter()
                .copied()
                .find(|s| s.is_some_and(|n| n > 0))
                .unwrap_or(seasons[0])
        }
        ui.horizontal_wrapped(|ui| {
            ui.heading("Episodes");
            for s in seasons {
                let label = match s {
                    Some(0) => "Specials".into(),
                    Some(n) => format!("Season {n}"),
                    None => "Unassigned".into(),
                };
                ui.selectable_value(&mut self.season, s, label);
            }
        });
        if self.season.is_none() {
            small(
                ui,
                "Season unknown. Use Map to confirm a season and episode for TMDB.",
            );
        }
        let episodes = self.season.and_then(|s| info.episodes.get(&s));
        let active_season = self.season;
        for v in g.files.iter().filter(|v| info.season(v) == active_season) {
            let fp = &v.item.fingerprint;
            let ep = v.name.ep.and_then(|e| episodes?.get(&e));
            let pos = self.positions.get(fp);
            let resume = pos
                .filter(|p| !p.completed && p.position_secs > 1.)
                .map_or(0., |p| p.position_secs);
            let watched = pos.is_some_and(|p| p.completed);
            let label = episode_number(v, Some(&info));
            let fname = Path::new(&v.item.file_path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            let text = ep
                .map(|e| e.title.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(&fname);
            let (r, b) = ui.allocate_exact_size(vec2(width, 100.), Sense::click());
            if ui.is_rect_visible(r) {
                let p = ui.painter();
                p.rect_filled(r, 10, if b.hovered() { TILE } else { PANEL });
                let thumb = Rect::from_min_size(
                    r.min + vec2(10., 10.),
                    vec2(if width > 570. { 142. } else { 82. }, 80.),
                );
                if let Some(t) =
                    self.art
                        .load(ui.ctx(), "w300", ep.and_then(|v| v.still_path.as_deref()))
                {
                    picture(p, thumb, &t, 6)
                } else {
                    p.rect_filled(thumb, 6, TILE);
                    p.text(
                        thumb.center(),
                        Align2::CENTER_CENTER,
                        v.name.ep.map_or_else(|| "—".into(), |e| format!("{e:02}")),
                        FontId::proportional(23.),
                        SOFT,
                    );
                }
                if let Some(pos) = pos {
                    progress(
                        p,
                        thumb,
                        if watched {
                            1.
                        } else {
                            (pos.position_secs / pos.duration_secs.max(1.)) as f32
                        },
                    );
                }
                let line = |y: f32| {
                    Rect::from_min_size(
                        pos2(thumb.right() + 14., r.top() + y),
                        vec2((width - thumb.width() - 145.).max(30.), 22.),
                    )
                };
                label_at(
                    ui,
                    line(12.),
                    &format!(
                        "{}{}",
                        label,
                        if watched {
                            "  •  Watched"
                        } else if resume > 0. {
                            "  •  In progress"
                        } else {
                            ""
                        }
                    ),
                    13.,
                    LIT,
                );
                label_at(ui, line(37.), text, 16., WHITE);
                label_at(
                    ui,
                    line(64.),
                    ep.map(|e| e.overview.as_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or(&fname),
                    13.,
                    SOFT,
                );
                let mut action = ui.new_child(
                    UiBuilder::new()
                        .max_rect(Rect::from_min_size(
                            r.right_top() + vec2(-102., 9.),
                            vec2(94., 88.),
                        ))
                        .layout(Layout::top_down(Align::Center)),
                );
                if action
                    .add_enabled(
                        v.available,
                        Button::new(if !v.available {
                            "Offline"
                        } else if resume > 0. {
                            "Resume"
                        } else {
                            "Play"
                        }),
                    )
                    .clicked()
                    || v.available && b.clicked()
                {
                    self.start(g, fp, resume);
                }
                if action.small_button("Map").clicked() {
                    self.map = Some((fp.clone(), self.season.unwrap_or(1), v.name.ep.unwrap_or(1)));
                }
                b.on_hover_text(if let Some(ep) = ep {
                    format!("{}\n{}", ep.overview, v.item.file_path)
                } else {
                    v.item.file_path.clone()
                });
            }
            if let Some((id, mut sn, mut en)) = self.map.clone().filter(|(id, _, _)| id == fp) {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Season");
                    ui.add(egui::DragValue::new(&mut sn).range(0..=999));
                    ui.label("Episode");
                    ui.add(egui::DragValue::new(&mut en).range(1..=9999));
                    self.map = Some((id, sn, en));
                    if ui.button("Save mapping").clicked()
                        && self
                            .db
                            .set_kv(&format!("episode/{fp}"), &format!("[{sn},{en}]"))
                            .is_ok()
                    {
                        self.season = Some(sn);
                        self.map = None;
                        self.refresh();
                    }
                    if ui.button("Cancel").clicked() {
                        self.map = None;
                    }
                });
            }
        }
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    use eframe::App;
    #[test]
    fn library_detail_settings_resize_and_dpi() {
        let ctx = egui::Context::default();
        configure(&ctx);
        let tmp = tempfile::tempdir().unwrap();
        let mut app = ValorShellApp::new_at(ctx.clone(), tmp.path().to_owned(), false).unwrap();
        let root = tmp.path().join("Shows");
        let folder = root.join("Our Sticky Love").join("Season 1");
        std::fs::create_dir_all(&folder).unwrap();
        for n in 1..=3 {
            let p = folder.join(format!("EP{n}.mkv"));
            std::fs::write(&p, vec![n; 256]).unwrap();
            std::fs::File::options()
                .write(true)
                .open(&p)
                .unwrap()
                .set_modified(std::time::SystemTime::now() - Duration::from_secs(12))
                .unwrap();
        }
        app.roots[2] = root.clone();
        valor_library::scanner::scan_directory(
            &root,
            &app.db,
            Default::default(),
            Default::default(),
            |_| {},
        )
        .unwrap();
        app.groups = valor_library::catalog::groups(&app.db, &app.roots)
            .unwrap()
            .into_iter()
            .map(Arc::new)
            .collect();
        assert_eq!(app.groups.len(), 1);
        assert_eq!(app.groups[0].files.len(), 3);
        let mut frame = eframe::Frame::_new_kittest();
        for (w, h, scale) in [(680., 475., 1.), (1100., 720., 1.5), (900., 540., 2.)] {
            ctx.set_pixels_per_point(scale);
            for page in [0, 1, 2, 3, 4, 5, 6, 7] {
                app.page = page.min(6);
                app.detail = None;
                if page == 7 {
                    app.page = 4;
                    app.open(&app.groups[0].clone());
                }
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(w, h))),
                    ..Default::default()
                };
                let out = ctx.run_ui(input, |ui| app.ui(ui, &mut frame));
                let primitives = ctx.tessellate(out.shapes, out.pixels_per_point);
                assert!(!primitives.is_empty());
                assert!(primitives.iter().all(|p| p.clip_rect.is_finite()));
            }
        }
        // Exercise the real shutdown path with an in-progress player snapshot.
        app.playing = Some(app.groups[0].clone());
        let video = &app.groups[0].files[1];
        let fp = video.item.fingerprint.clone();
        {
            let snapshot = app.player.snapshot();
            let mut state = snapshot.write();
            state.path = Some(PathBuf::from(&video.item.file_path));
            state.state = State::Paused;
            state.position_secs = 81.25;
            state.duration_secs = 600.;
        }
        app.db
            .set_kv("roots", &serde_json::to_string(&app.roots).unwrap())
            .unwrap();
        app.on_exit(None);
        drop(app);
        let mut reopened = ValorShellApp::new_at(ctx, tmp.path().to_owned(), false).unwrap();
        assert_eq!(reopened.roots[2], root);
        let groups = valor_library::catalog::groups(&reopened.db, &reopened.roots).unwrap();
        let (video, position) = reopened.latest(&groups[0]).unwrap();
        assert_eq!(video.item.fingerprint, fp);
        assert_eq!(position.position_secs, 81.25);
        reopened.on_exit(None);
    }
}
