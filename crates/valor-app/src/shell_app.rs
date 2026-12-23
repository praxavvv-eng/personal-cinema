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

#[derive(Default)]
struct FirstFrame {
    start: Option<Instant>,
    last_probe: Option<Instant>,
    submitted: bool,
    elapsed_ms: Option<u128>,
}

impl FirstFrame {
    fn presented(&mut self) {
        if self.submitted {
            self.elapsed_ms = self.start.take().map(|start| start.elapsed().as_millis());
            self.submitted = false;
        }
    }

    fn probe(&mut self, sample: impl FnOnce(&mut [u8])) {
        let Some(start) = self.start else { return };
        if start.elapsed() > Duration::from_secs(6) {
            self.start = None;
            return;
        }
        if self.submitted
            || self
                .last_probe
                .is_some_and(|t| t.elapsed() < Duration::from_millis(100))
        {
            return;
        }
        self.last_probe = Some(Instant::now());
        let mut strip = [0; 64 * 4];
        sample(&mut strip);
        self.submitted = strip
            .as_chunks::<4>()
            .0
            .iter()
            .any(|px| px[..3].iter().any(|v| *v > 12));
    }
}

#[test]
fn startup_needs_picture_then_presentation() {
    let mut timer = FirstFrame {
        start: Some(Instant::now()),
        ..Default::default()
    };
    timer.probe(|s| s[3] = 255);
    timer.presented();
    assert!(timer.elapsed_ms.is_none());
    timer.last_probe = None;
    timer.probe(|s| s[4] = 32);
    assert!(timer.elapsed_ms.is_none());
    timer.presented();
    assert!(timer.elapsed_ms.is_some());
}

/// Render into a persistent GPU surface. If the video thread is busy seeking,
/// blit the last frame of this item instead of the freshly cleared window.
fn video_surface(
    rect: egui::Rect,
    startup: Arc<parking_lot::Mutex<FirstFrame>>,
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
                        if gl.check_framebuffer_status(glow::FRAMEBUFFER)
                            != glow::FRAMEBUFFER_COMPLETE
                        {
                            gl.bind_framebuffer(
                                glow::FRAMEBUFFER,
                                std::num::NonZeroU32::new(fbo as u32).map(glow::NativeFramebuffer),
                            );
                            gl.delete_framebuffer(new_fbo);
                            gl.delete_renderbuffer(new_rbo);
                            return None;
                        }
                        // Keep a same-item image while the decoder is busy. Never
                        // copy pixels from another queue item or stretch the frame.
                        let mut retained = None;
                        if let Some(old) = slot.take() {
                            if token.is_some() && old.last_frame == token {
                                gl.disable(glow::SCISSOR_TEST);
                                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(old.fbo));
                                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(new_fbo));
                                let k = (w as f32 / old.w as f32).min(h as f32 / old.h as f32);
                                let dx = (w - (old.w as f32 * k).round() as i32) / 2;
                                let dy = (h - (old.h as f32 * k).round() as i32) / 2;
                                gl.clear_buffer_f32_slice(glow::COLOR, 0, &[0., 0., 0., 1.]);
                                gl.blit_framebuffer(
                                    0,
                                    0,
                                    old.w,
                                    old.h,
                                    dx,
                                    dy,
                                    w - dx,
                                    h - dy,
                                    glow::COLOR_BUFFER_BIT,
                                    glow::LINEAR,
                                );
                                retained = token;
                            }
                            gl.delete_framebuffer(old.fbo);
                            gl.delete_renderbuffer(old.rbo);
                        }
                        gl.bind_framebuffer(
                            glow::FRAMEBUFFER,
                            std::num::NonZeroU32::new(fbo as u32).map(glow::NativeFramebuffer),
                        );
                        *slot = Some(VideoSurface {
                            last_frame: retained,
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
                    needs_new,
                )
            })
        });

        let Some((target_fbo, cached, resized)) = surface else {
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
        let fresh = match render(target_fbo, w, h, cached && !resized) {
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
                // Only sample a freshly blitted picture, ignoring alpha and black preroll.
                if fresh && w >= 64 && h > 0 && right > left && top > bottom {
                    startup.lock().probe(|strip| {
                        gl.read_pixels(
                            w / 2 - 32,
                            h / 2,
                            64,
                            1,
                            glow::RGBA,
                            glow::UNSIGNED_BYTE,
                            glow::PixelPackData::Slice(Some(strip)),
                        )
                    });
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
    pos2, vec2, Align, Align2, Color32, FontId, Frame, Key, Layout, Rect, RichText, ScrollArea,
    Sense, Stroke, Ui, UiBuilder,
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
mod home;
mod playback;
mod settings;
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
    prefs: settings::Preferences,
    settings_tab: usize,
    has_key: bool,
    shelves: home::Shelves,
    db: Arc<Database>,
    worker: Worker,
    roots: Roots,
    status: [String; 4],
    groups: Vec<Arc<Group>>,
    page: usize,
    view: (usize, Option<String>),
    view_since: f64,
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
    lunar: egui::TextureHandle,
    logo: egui::TextureHandle,
    map: Option<(String, u32, u32)>,
    positions: HashMap<String, PlaybackPosition>,
    player: PlayerService,
    playing: Option<Arc<Group>>,
    startup: Arc<parking_lot::Mutex<FirstFrame>>,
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
        let prefs: settings::Preferences = db
            .get_kv("lunar/preferences")?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        apply(&ctx, prefs.color());
        let saved = if native {
            credentials::read()
        } else {
            String::new()
        };
        Ok(Self {
            prefs,
            settings_tab: 1,
            has_key: !saved.is_empty(),
            shelves: home::Shelves {
                dirty: true,
                ..Default::default()
            },
            db,
            worker,
            roots,
            status: Default::default(),
            groups: vec![],
            page: 0,
            view: (0, None),
            view_since: -1.,
            detail: None,
            season: None,
            query: String::new(),
            token: saved,
            note: String::new(),
            issues: Default::default(),
            meta: Default::default(),
            hits: Default::default(),
            search_title: String::new(),
            match_open: false,
            send,
            receive,
            art,
            lunar: lunar_mark(&ctx),
            logo: logo(&ctx),
            map: None,
            positions,
            player,
            playing: None,
            startup: Default::default(),
            play: Default::default(),
            render_error,
        })
    }
    fn refresh(&self) {
        let _ = self.worker.tx.send(self.roots.clone());
    }
    fn drain(&mut self) {
        while let Ok(lib) = self.worker.rx.try_recv() {
            self.shelves.dirty = true;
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
                    self.shelves.dirty = true;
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
    fn catalogue(&mut self, ui: &mut Ui) {
        self.rebuild();
        title(ui, PAGES[self.page]);
        ui.add_space(14.);
        let list = if self.page == 1 {
            let (field, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 50.), Sense::hover());
            ui.painter().rect_filled(field, 25, PANEL);
            glyph(
                ui.painter(),
                field.left_center() + vec2(26., 0.),
                icon::SEARCH,
                18.,
                SOFT,
            );
            let mut input = ui.new_child(
                UiBuilder::new()
                    .max_rect(Rect::from_min_max(
                        field.min + vec2(48., 13.),
                        field.max - vec2(20., 12.),
                    ))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            input.add(
                egui::TextEdit::singleline(&mut self.query)
                    .font(FontId::proportional(16.))
                    .frame(Frame::NONE)
                    .desired_width(f32::INFINITY)
                    .hint_text("Search titles and local files"),
            );
            ui.add_space(24.);
            if self
                .shelves
                .filter
                .as_ref()
                .is_none_or(|(_, q)| q != &self.query)
            {
                let q = self.query.trim().to_lowercase();
                self.shelves.results = self
                    .groups
                    .iter()
                    .filter(|g| {
                        q.is_empty()
                            || g.title.to_lowercase().contains(&q)
                            || self
                                .meta
                                .get(&g.key)
                                .is_some_and(|m| m.name.to_lowercase().contains(&q))
                            || g.files
                                .iter()
                                .any(|v| v.item.file_path.to_lowercase().contains(&q))
                    })
                    .cloned()
                    .collect();
                self.shelves.filter = Some((1, self.query.clone()));
            }
            &self.shelves.results
        } else {
            &self.shelves.rows[self.page]
        };
        if list.is_empty() {
            if self.page == 1 && !self.query.is_empty() {
                small(ui, "No matches. Try a different title or filename.");
            } else {
                small(ui, "No titles here yet.");
                if pill(ui, icon::FOLDER_OPEN, "Library folders", true).clicked() {
                    self.page = 6;
                    self.settings_tab = 0;
                }
            }
            return;
        }
        let n = list.len();
        let w = ui.available_width();
        let cols = ((w + 22.) / 214.).floor().max(2.) as usize;
        let cw = ((w + 22.) / cols as f32 - 22.).floor();
        let rh = (cw * 1.5).round() + 86.;
        let (all, _) =
            ui.allocate_exact_size(vec2(w, n.div_ceil(cols) as f32 * rh), Sense::hover());
        let start = ((ui.clip_rect().top() - all.top()) / rh).floor().max(0.) as usize * cols;
        let end = ((ui.clip_rect().bottom() - all.top()) / rh).ceil().max(0.) as usize * cols;
        for j in start..end.min(n) {
            let g = if self.page == 1 {
                self.shelves.results[j].clone()
            } else {
                self.shelves.rows[self.page][j].clone()
            };
            let rect = Rect::from_min_size(
                all.min + vec2((j % cols) as f32 * (cw + 22.), (j / cols) as f32 * rh),
                vec2(cw, rh),
            );
            let mut card = ui.new_child(
                UiBuilder::new()
                    .id_salt(j)
                    .max_rect(rect)
                    .layout(Layout::top_down(Align::Min)),
            );
            self.card(&mut card, &g, cw, true, false);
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
        if self.page == 0 {
            self.home(ui);
            return;
        }
        self.catalogue(ui);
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
        let now = ui.input(|i| i.time);
        if self.view.0 != self.page || self.view.1 != self.detail {
            self.view = (self.page, self.detail.clone());
            self.view_since = now;
        }
        let hero =
            self.detail.is_some() && self.page != 6 || self.page == 0 && !self.groups.is_empty();
        let pad = if hero || self.page == 0 {
            0.
        } else {
            home::inset_of(bounds.width())
        };
        let mut content = ui.new_child(
            UiBuilder::new()
                .max_rect(bounds.shrink2(vec2(pad, 0.)))
                .layout(Layout::top_down(Align::Min)),
        );
        content.set_clip_rect(bounds);
        // New pages ease in instead of snapping.
        let arrive = ((now - self.view_since) / 0.24).clamp(0., 1.) as f32;
        if arrive < 1. {
            content.multiply_opacity(0.15 + 0.85 * arrive);
            ui.ctx().request_repaint();
        }
        let scrolled = ScrollArea::vertical()
            .id_salt((self.page, &self.detail))
            .auto_shrink([false, false])
            .show(&mut content, |ui| {
                ui.spacing_mut().item_spacing.y = 8.;
                if !hero && self.page != 0 {
                    ui.add_space(home::NAV_HEIGHT + 10.);
                }
                self.browse(ui);
                ui.add_space(48.);
            })
            .state
            .offset()
            .y;
        // Details swap the tab bar for a back button that stays put while scrolling.
        if self.detail.is_some() && self.page != 6 {
            let strength = (scrolled / 140.).clamp(0., 1.);
            scrim(
                ui.painter(),
                Rect::from_min_size(bounds.min, vec2(bounds.width(), 100.)),
                true,
                &[
                    (0., (250. * strength) as u8),
                    (0.66, (225. * strength) as u8),
                    (1., 0),
                ],
            );
            let at = bounds.min + vec2(home::inset_of(bounds.width()), 22.);
            let mut back = ui.new_child(
                UiBuilder::new()
                    .id_salt("detail-back")
                    .max_rect(Rect::from_min_size(at, vec2(42., 42.))),
            );
            let escape = ui.input(|i| i.key_pressed(Key::Escape))
                && !egui::Popup::is_any_open(ui.ctx())
                && !ui.ctx().egui_wants_keyboard_input();
            if orb(&mut back, icon::ARROW_LEFT, "Back to library  Esc", 42.).clicked() {
                self.detail = None;
                self.map = None;
            } else if escape && self.map.take().is_none() {
                self.detail = None;
            }
        } else {
            let strength = (scrolled / 140.).clamp(0., 1.);
            scrim(
                ui.painter(),
                Rect::from_min_size(bounds.min, vec2(bounds.width(), 108.)),
                true,
                &[
                    (0., (130. + 120. * strength) as u8),
                    (0.55, (70. + 150. * strength) as u8),
                    (1., 0),
                ],
            );
            self.nav(ui, bounds);
        }
    }
    fn on_exit(&mut self, _: Option<&egui_glow::glow::Context>) {
        self.checkpoint();
        self.player.shutdown(Duration::from_secs(2));
    }
}

impl ValorShellApp {
    fn details(&mut self, ui: &mut Ui, g: &Arc<Group>) {
        let info = self.meta.get(&g.key).cloned().unwrap_or_default();
        self.hero(ui, g, false);
        let pad = home::inset_of(ui.available_width());
        Frame::new()
            .inner_margin(egui::Margin::symmetric(pad as i8, 0))
            .show(ui, |ui| {
                if g.cat == 0 && self.match_open {
                    small(
                        ui,
                        Path::new(&g.files[0].item.file_path)
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy(),
                    );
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
                                    egui::TextEdit::singleline(&mut self.search_title)
                                        .desired_width(190.),
                                );
                                if ui.button("Search TMDB").clicked()
                                    || edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                                {
                                    let _ = self.send.send(Request::Find(
                                        (**g).clone(),
                                        self.search_title.clone(),
                                    ));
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
                                        .button(format!(
                                            "{}   {}    ·    #{}",
                                            hit.title, hit.year, hit.id
                                        ))
                                        .on_hover_text(&hit.overview)
                                        .clicked()
                                    {
                                        let _ =
                                            self.send.send(Request::Choose((**g).clone(), hit.id));
                                        self.match_open = false;
                                        self.issues
                                            .insert(g.key.clone(), "Fetching details…".into());
                                    }
                                }
                            }
                        });
                }

                if g.cat != 0 {
                    self.episodes(ui, g, &info);
                }
                if !info.cast.is_empty() {
                    ui.add_space(22.);
                    ui.label(RichText::new("Cast").font(semi(20.)));
                    ui.add_space(10.);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(18., 14.);
                        for person in &info.cast {
                            let (area, _) =
                                ui.allocate_exact_size(vec2(108., 140.), Sense::hover());
                            let c = area.center_top() + vec2(0., 46.);
                            let p = ui.painter();
                            p.circle_filled(c, 46., TILE);
                            p.circle_stroke(
                                c,
                                45.5,
                                Stroke::new(1., Color32::from_white_alpha(22)),
                            );
                            let initials: String = person
                                .split_whitespace()
                                .filter_map(|word| word.chars().next())
                                .take(2)
                                .collect();
                            p.text(c, Align2::CENTER_CENTER, initials, semi(24.), SOFT);
                            let name =
                                wrapped(p, person, FontId::proportional(12.5), WHITE, 108., 2);
                            p.galley(
                                pos2(area.center().x - name.size().x * 0.5, area.top() + 102.),
                                name,
                                WHITE,
                            );
                        }
                    });
                }
                ui.add_space(24.);
            });
    }
    fn episodes(&mut self, ui: &mut Ui, g: &Arc<Group>, info: &TmdbSeriesInfo) {
        ui.add_space(8.);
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
        let name = |s| match s {
            Some(0) => "Specials".to_owned(),
            Some(n) => format!("Season {n}"),
            None => "Unassigned".to_owned(),
        };
        if seasons.len() == 1 {
            ui.label(RichText::new(name(self.season)).font(semi(20.)));
        } else {
            let names: Vec<_> = seasons.iter().map(|s| (*s, name(*s))).collect();
            let choices: Vec<_> = names.iter().map(|(s, n)| (*s, n.as_str())).collect();
            ui.horizontal(|ui| {
                ui.add_space(3.);
                segmented(ui, &mut self.season, &choices);
            });
        }
        ui.add_space(6.);
        if self.season.is_none() {
            small(
                ui,
                "Season unknown. Use Map to confirm a season and episode for TMDB.",
            );
        }
        let episodes = self.season.and_then(|s| info.episodes.get(&s));
        let active_season = self.season;

        let width = ui.available_width();
        let cols = ((width + 20.) / 300.).floor().max(2.) as usize;
        let cw = ((width + 20.) / cols as f32 - 20.).floor();
        let ch = (cw * 0.5625).round();
        let files: Vec<_> = g
            .files
            .iter()
            .filter(|v| info.season(v) == active_season)
            .collect();
        let height = ch + 132.;
        let (all, _) = ui.allocate_exact_size(
            vec2(width, height * files.len().div_ceil(cols) as f32),
            Sense::hover(),
        );
        for (i, v) in files.iter().enumerate() {
            let cover = Rect::from_min_size(
                all.min
                    + vec2(
                        (i % cols) as f32 * (cw + 20.),
                        (i / cols) as f32 * height + 8.,
                    ),
                vec2(cw, ch),
            );
            if !ui.is_rect_visible(cover.expand(75.)) {
                continue;
            }
            let fp = &v.item.fingerprint;
            let ep = v.name.ep.and_then(|e| episodes?.get(&e));
            let pos = self.positions.get(fp);
            let resume = pos
                .filter(|p| !p.completed && p.position_secs > 1.)
                .map_or(0., |p| p.position_secs);
            let watched = pos.is_some_and(|p| p.completed);
            let label = episode_number(v, Some(info));
            let fname = Path::new(&v.item.file_path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            let text = ep
                .map(|e| e.title.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(&fname);

            let hit = ui.interact(cover, ui.scope_id().with(fp), Sense::click());
            let t = focus(ui, &hit, cover, 12);
            let slot = cover;
            let cover = slot.expand2(slot.size() * 0.018 * t);
            let p = ui.painter();
            p.rect_filled(cover, 12, TILE);
            if let Some(tex) =
                self.art
                    .load(ui.ctx(), "w300", ep.and_then(|e| e.still_path.as_deref()))
            {
                picture(p, cover, &tex, 12);
            } else {
                fade(
                    p,
                    cover.shrink(3.),
                    ui.visuals().hyperlink_color.gamma_multiply(0.25),
                    Color32::TRANSPARENT,
                    false,
                );
                p.text(
                    cover.center(),
                    Align2::CENTER_CENTER,
                    &label,
                    bold(23.),
                    SOFT,
                );
            }
            if t > 0. || !v.available {
                p.rect_filled(
                    cover,
                    12,
                    Color32::from_black_alpha(if v.available { (t * 80.) as u8 } else { 180 }),
                );
            }
            if !v.available {
                p.text(
                    cover.center(),
                    Align2::CENTER_CENTER,
                    "Offline",
                    semi(15.),
                    WHITE,
                );
            } else if t > 0. {
                p.circle_filled(
                    cover.center(),
                    24.,
                    Color32::from_white_alpha((235. * t) as u8),
                );
                play_shape(
                    p,
                    cover.center() + vec2(1.5, 0.),
                    19.,
                    INK.gamma_multiply(t),
                );
            }
            if watched {
                p.circle_filled(cover.right_top() + vec2(-20., 20.), 11., Color32::WHITE);
                glyph(
                    p,
                    cover.right_top() + vec2(-20., 20.),
                    icon::CHECK,
                    14.,
                    INK,
                );
            }
            if let Some(pos) = pos.filter(|_| !watched && resume > 0.) {
                progress(
                    p,
                    cover.shrink2(vec2(10., 8.)),
                    (resume / pos.duration_secs.max(1.)) as f32,
                );
            }
            p.rect_stroke(
                cover,
                12,
                Stroke::new(1. + t, Color32::from_white_alpha(22 + (130. * t) as u8)),
                egui::StrokeKind::Inside,
            );
            let duration = ep
                .and_then(|e| e.runtime_mins)
                .map(|n| format!("  ·  {n} min"))
                .unwrap_or_default();
            let status = if !v.available {
                "  ·  Offline".to_owned()
            } else if watched {
                "  ·  Watched".to_owned()
            } else if resume > 0. {
                format!("  ·  {} watched", clock(resume))
            } else {
                String::new()
            };
            let line = Rect::from_min_size(slot.left_bottom() + vec2(1., 12.), vec2(cw - 38., 17.));
            label_at(ui, line, &format!("{label}{duration}{status}"), 12., SOFT);
            label_at(
                ui,
                Rect::from_min_size(line.min + vec2(0., 20.), vec2(cw - 38., 21.)),
                text,
                15.,
                WHITE,
            );
            if let Some(about) = ep.map(|e| e.overview.as_str()).filter(|s| !s.is_empty()) {
                let galley = wrapped(
                    ui.painter(),
                    about,
                    FontId::proportional(12.5),
                    SOFT,
                    cw - 6.,
                    2,
                );
                ui.painter().galley(line.min + vec2(0., 45.), galley, SOFT);
            }
            let mut menu = ui.new_child(UiBuilder::new().id_salt(("map", i)).max_rect(
                Rect::from_min_size(slot.right_bottom() + vec2(-32., 14.), vec2(32., 40.)),
            ));
            if tool(&mut menu, icon::ELLIPSIS, "Map episode", 30.).clicked() {
                self.map = Some((fp.clone(), self.season.unwrap_or(1), v.name.ep.unwrap_or(1)));
            }
            if v.available
                && hit
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
            {
                self.start(g, fp, resume);
            }
        }
        if let Some((fp, mut sn, mut en)) = self.map.clone() {
            egui::Window::new("Map episode")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, vec2(0., 0.))
                .show(ui.ctx(), |ui| {
                    if let Some(file) = g.files.iter().find(|v| v.item.fingerprint == fp) {
                        small(
                            ui,
                            Path::new(&file.item.file_path)
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy(),
                        );
                    }
                    ui.horizontal(|ui| {
                        ui.label("Season");
                        ui.add(egui::DragValue::new(&mut sn).range(0..=999));
                        ui.label("Episode");
                        ui.add(egui::DragValue::new(&mut en).range(1..=9999));
                    });
                    self.map = Some((fp.clone(), sn, en));
                    ui.horizontal(|ui| {
                        if primary(ui, "Save mapping").clicked()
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
                });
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
        app.shelves.dirty = true;
        app.groups = valor_library::catalog::groups(&app.db, &app.roots)
            .unwrap()
            .into_iter()
            .map(Arc::new)
            .collect();
        assert_eq!(app.groups.len(), 1);
        assert_eq!(app.groups[0].files.len(), 3);
        let mut frame = eframe::Frame::_new_kittest();
        for (w, h, scale) in [
            (680., 475., 1.),
            (1100., 720., 1.5),
            (900., 540., 2.),
            (1366., 768., 1.),
            (1920., 1080., 1.),
            (1536., 864., 1.25),
        ] {
            ctx.set_pixels_per_point(scale);
            for page in 0_usize..13 {
                app.settings_tab = page.saturating_sub(7);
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
        app.prefs.interval = 15;
        app.save_prefs(&ctx);
        app.on_exit(None);
        drop(app);
        let mut reopened = ValorShellApp::new_at(ctx, tmp.path().to_owned(), false).unwrap();
        assert_eq!(reopened.roots[2], root);
        assert_eq!(reopened.prefs.interval, 15);
        let groups = valor_library::catalog::groups(&reopened.db, &reopened.roots).unwrap();
        let (video, position) = reopened.latest(&groups[0]).unwrap();
        assert_eq!(video.item.fingerprint, fp);
        assert_eq!(position.position_secs, 81.25);
        reopened.on_exit(None);
    }
}
