use eframe::egui;
fn vertical_padding(strip: &[u8], height: usize) -> Option<usize> {
    let stride = strip.len() / height;
    let edge = |rows: &mut dyn Iterator<Item = &[u8]>| {
        for (y, row) in rows.take(height / 25 + 1).enumerate() {
            let peak = row.chunks_exact(4).flat_map(|px| &px[..3]).copied().max()?;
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
