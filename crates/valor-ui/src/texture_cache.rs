use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use parking_lot::{Condvar, Mutex};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const MAX_GPU_TEXTURES: usize = 256;
const MAX_GPU_BYTES: usize = MAX_GPU_TEXTURES * 320 * 180 * 4;
const WORKER_THREADS: usize = 3;
const REJECT_COOLDOWN: Duration = Duration::from_secs(4);
const UPLOAD_BUDGET: Duration = Duration::from_millis(3);

struct DecodedImage {
    fingerprint: String,
    image: Option<ColorImage>,
}

struct QueueState {
    stopping: bool,
    queue: VecDeque<(String, PathBuf)>,
    queued_keys: HashSet<String>,
    in_flight: HashSet<String>,
}

struct SharedLoader {
    state: Mutex<QueueState>,
    ready: Condvar,
}

pub struct LruTextureCache {
    gpu_textures: HashMap<String, TextureHandle>,
    access_order: VecDeque<String>,
    loader: Arc<SharedLoader>,
    result_rx: Receiver<DecodedImage>,
    worker_sender: Option<SyncSender<DecodedImage>>,
    rejected_at: HashMap<String, Instant>,
    max_textures: usize,
    gpu_bytes: usize,
    byte_budget: usize,
    last_pump_pass: u64,
}

impl LruTextureCache {
    pub fn new() -> Self {
        let (result_tx, result_rx) = sync_channel::<DecodedImage>(WORKER_THREADS);
        let loader = Arc::new(SharedLoader {
            state: Mutex::new(QueueState {
                stopping: false,
                queue: VecDeque::new(),
                queued_keys: HashSet::new(),
                in_flight: HashSet::new(),
            }),
            ready: Condvar::new(),
        });

        Self {
            gpu_textures: HashMap::new(),
            access_order: VecDeque::new(),
            loader,
            result_rx,
            worker_sender: Some(result_tx),
            rejected_at: HashMap::new(),
            max_textures: MAX_GPU_TEXTURES,
            gpu_bytes: 0,
            byte_budget: MAX_GPU_BYTES,
            last_pump_pass: u64::MAX,
        }
    }

    fn start_workers(&mut self, ctx: &Context) {
        let Some(result_tx) = self.worker_sender.take() else {
            return;
        };
        for idx in 0..WORKER_THREADS {
            let shared = Arc::clone(&self.loader);
            let tx = result_tx.clone();
            let repaint = ctx.clone();
            thread::Builder::new()
                .name(format!("valor-thumb-decoder-{idx}"))
                .spawn(move || loop {
                    let item = {
                        let mut st = shared.state.lock();
                        loop {
                            if st.stopping {
                                return;
                            }
                            if let Some((fp, path)) = st.queue.pop_front() {
                                st.queued_keys.remove(&fp);
                                if st.in_flight.insert(fp.clone()) {
                                    break (fp, path);
                                }
                                continue;
                            }
                            shared.ready.wait(&mut st);
                        }
                    };
                    let (fp, path) = item;
                    let decoded = decode_disk_thumbnail(&path);
                    if tx
                        .send(DecodedImage {
                            fingerprint: fp,
                            image: decoded,
                        })
                        .is_err()
                    {
                        return;
                    }
                    repaint.request_repaint();
                })
                .expect("Failed to spawn thumbnail decoder thread");
        }
    }

    pub fn pump_uploads(&mut self, ctx: &Context) {
        let pass = ctx.cumulative_pass_nr();
        if self.last_pump_pass == pass {
            return;
        }
        self.last_pump_pass = pass;
        let started = Instant::now();
        let mut pumped = false;
        let mut more_waiting = false;
        while let Ok(decoded) = self.result_rx.try_recv() {
            self.loader
                .state
                .lock()
                .in_flight
                .remove(&decoded.fingerprint);
            match decoded.image {
                Some(img) => {
                    self.rejected_at.remove(&decoded.fingerprint);
                    let handle = ctx.load_texture(
                        format!("thumb_{}", decoded.fingerprint),
                        img,
                        TextureOptions::LINEAR,
                    );
                    self.insert_texture(ctx, decoded.fingerprint, handle);
                    pumped = true;
                }
                None => {
                    if self.rejected_at.len() >= MAX_GPU_TEXTURES {
                        self.rejected_at
                            .retain(|_, ts| ts.elapsed() < REJECT_COOLDOWN);
                        if self.rejected_at.len() >= MAX_GPU_TEXTURES {
                            if let Some(oldest) = self
                                .rejected_at
                                .iter()
                                .min_by_key(|(_, t)| **t)
                                .map(|(k, _)| k.clone())
                            {
                                self.rejected_at.remove(&oldest);
                            }
                        }
                    }
                    self.rejected_at.insert(decoded.fingerprint, Instant::now());
                }
            }
            if started.elapsed() >= UPLOAD_BUDGET {
                more_waiting = true;
                break;
            }
        }
        if pumped {
            ctx.request_repaint();
        } else if more_waiting {
            // 8ms here meant texture uploads could re-enter the frame loop
            // almost immediately, starving input handling. 16ms aligns with
            // vsync and still drains the queue promptly.
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    fn insert_texture(&mut self, _ctx: &Context, fingerprint: String, handle: TextureHandle) {
        if let Some(old) = self.gpu_textures.remove(&fingerprint) {
            self.gpu_bytes -= old.byte_size();
            self.access_order.retain(|key| key != &fingerprint);
        }
        let bytes = handle.byte_size();
        // Keep one oversized artwork drawable without repeatedly decoding it.
        while self.gpu_textures.len() >= self.max_textures
            || self.gpu_bytes + bytes > self.byte_budget
        {
            let Some(key) = self.access_order.pop_front() else {
                break;
            };
            if let Some(old) = self.gpu_textures.remove(&key) {
                self.gpu_bytes -= old.byte_size();
            }
        }
        self.gpu_bytes += bytes;
        self.access_order.push_back(fingerprint.clone());
        self.gpu_textures.insert(fingerprint, handle);
    }

    fn enqueue_decode(
        &mut self,
        ctx: &Context,
        fingerprint: &str,
        path: &Path,
        high_priority: bool,
    ) {
        if let Some(ts) = self.rejected_at.get(fingerprint) {
            if ts.elapsed() < REJECT_COOLDOWN {
                return;
            }
        }
        self.start_workers(ctx);
        let mut st = self.loader.state.lock();
        if st.in_flight.contains(fingerprint) {
            return;
        }
        if st.queued_keys.contains(fingerprint) {
            if high_priority {
                if let Some(pos) = st.queue.iter().position(|(k, _)| k == fingerprint) {
                    if let Some(pair) = st.queue.remove(pos) {
                        st.queue.push_front(pair);
                    }
                }
            }
            return;
        }
        while st.queue.len() >= 512 {
            if let Some((old_fp, _)) = st.queue.pop_back() {
                st.queued_keys.remove(&old_fp);
            }
        }
        st.queued_keys.insert(fingerprint.to_string());
        if high_priority {
            st.queue
                .push_front((fingerprint.to_string(), path.to_path_buf()));
        } else {
            st.queue
                .push_back((fingerprint.to_string(), path.to_path_buf()));
        }
        drop(st);
        self.loader.ready.notify_one();
    }

    pub fn get_or_request(
        &mut self,
        ctx: &Context,
        fingerprint: &str,
        disk_path: Option<&PathBuf>,
    ) -> Option<&TextureHandle> {
        self.pump_uploads(ctx);

        if self.gpu_textures.contains_key(fingerprint) {
            if let Some(pos) = self.access_order.iter().position(|k| k == fingerprint) {
                self.access_order.remove(pos);
            }
            self.access_order.push_back(fingerprint.to_string());
            return self.gpu_textures.get(fingerprint);
        }

        if let Some(p) = disk_path {
            self.enqueue_decode(ctx, fingerprint, p, true);
        }

        None
    }

    pub fn prefetch(&mut self, ctx: &Context, items: &[(&str, PathBuf)]) {
        for (fp, path) in items {
            if !self.gpu_textures.contains_key(*fp) {
                self.enqueue_decode(ctx, fp, path, false);
            }
        }
    }

    pub fn get(
        &mut self,
        fingerprint: &str,
        path: &std::path::Path,
        ctx: &Context,
    ) -> Option<&TextureHandle> {
        let pb = path.to_path_buf();
        self.get_or_request(ctx, fingerprint, Some(&pb))
    }

    pub fn loaded_gpu_count(&self) -> usize {
        self.gpu_textures.len()
    }

    pub fn estimated_vram_mb(&self) -> f32 {
        self.gpu_bytes as f32 / (1024.0 * 1024.0)
    }
}

fn decode_disk_thumbnail(path: &std::path::Path) -> Option<ColorImage> {
    let meta = std::fs::metadata(path).ok()?;
    let len = meta.len();
    if len == 0 || len > 5_000_000 {
        return None;
    }
    let img = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    // Size according to the requested TMDB variant, including old cache entries.
    let edge = match path.file_name()?.to_str()?.split('_').next()? {
        "w1280" => 1280,
        "w780" => 780,
        "w342" => 540,
        "w300" => 320,
        _ => 600,
    };
    let rgba = if img.width().max(img.height()) > edge {
        img.thumbnail(edge, edge).into_rgba8()
    } else {
        img.into_rgba8()
    };
    let (w, h) = rgba.dimensions();
    Some(ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        &rgba.into_raw(),
    ))
}

impl Drop for LruTextureCache {
    fn drop(&mut self) {
        self.loader.state.lock().stopping = true;
        self.loader.ready.notify_all();
    }
}

impl Default for LruTextureCache {
    fn default() -> Self {
        Self::new()
    }
}
