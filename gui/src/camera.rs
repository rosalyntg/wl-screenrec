use std::{
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};

use anyhow::{Context, Result, bail};
use gpui::RenderImage;
use image::{Frame, RgbaImage};
use serde::{Deserialize, Serialize};
use smallvec::smallvec;

pub const CAM_RAW_W: u32 = 480;
pub const CAM_RAW_H: u32 = 270;
const CAM_FRAME_BYTES: usize = (CAM_RAW_W * CAM_RAW_H * 4) as usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CameraCorner {
    #[default]
    BottomRight,
    BottomLeft,
    TopRight,
    TopLeft,
}

impl CameraCorner {
    pub const ALL: &'static [Self] = &[
        Self::BottomRight,
        Self::BottomLeft,
        Self::TopRight,
        Self::TopLeft,
    ];

    pub fn compact_label(self) -> &'static str {
        match self {
            Self::BottomRight => "BR",
            Self::BottomLeft => "BL",
            Self::TopRight => "TR",
            Self::TopLeft => "TL",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CameraShape {
    #[default]
    Rounded,
    Circle,
}

impl CameraShape {
    pub const ALL: &'static [Self] = &[Self::Rounded, Self::Circle];

    pub fn label(self) -> &'static str {
        match self {
            Self::Rounded => "Rounded",
            Self::Circle => "Circle",
        }
    }
}

/// Persisted in-canvas OBS-style webcam overlay layout (normalized to the video frame).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraOverlaySettings {
    pub enabled: bool,
    pub device: String,
    /// Left edge as a fraction of the video frame width (`0.0..=1.0`).
    pub pos_x: f32,
    /// Top edge as a fraction of the video frame height (`0.0..=1.0`).
    pub pos_y: f32,
    /// Overlay width as a fraction of the video frame width (`0.12..=0.55`).
    pub width_frac: f32,
    pub shape: CameraShape,
    pub mirror: bool,
}

impl Default for CameraOverlaySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            device: String::new(),
            pos_x: 0.72,
            pos_y: 0.68,
            width_frac: 0.24,
            shape: CameraShape::Rounded,
            mirror: true,
        }
    }
}

impl CameraOverlaySettings {
    /// Computes `(x_px, y_px, w_px, h_px)` inside a video rectangle of size `(stage_w, stage_h)`.
    pub fn rect_in_stage(&self, stage_w: f32, stage_h: f32) -> (f32, f32, f32, f32) {
        let w_frac = self.width_frac.clamp(0.12, 0.55);
        let (w, h) = match self.shape {
            CameraShape::Rounded => {
                let w = (stage_w * w_frac).clamp(72.0, stage_w * 0.65);
                let h = (w * 9.0 / 16.0).min(stage_h * 0.80);
                let w = h * 16.0 / 9.0;
                (w, h)
            }
            CameraShape::Circle => {
                let side = (stage_w * w_frac)
                    .min(stage_h * 0.65)
                    .clamp(64.0, stage_w.min(stage_h) * 0.75);
                (side, side)
            }
        };
        let max_x = (stage_w - w).max(0.0);
        let max_y = (stage_h - h).max(0.0);
        let x = (self.pos_x * stage_w).clamp(0.0, max_x);
        let y = (self.pos_y * stage_h).clamp(0.0, max_y);
        (x, y, w, h)
    }

    pub fn clamp_to_stage(&mut self, stage_w: f32, stage_h: f32) {
        self.width_frac = self.width_frac.clamp(0.12, 0.55);
        if stage_w <= 1.0 || stage_h <= 1.0 {
            return;
        }
        let (x, y, _, _) = self.rect_in_stage(stage_w, stage_h);
        self.pos_x = (x / stage_w).clamp(0.0, 0.95);
        self.pos_y = (y / stage_h).clamp(0.0, 0.95);
    }

    pub fn snap_to_corner(&mut self, corner: CameraCorner, stage_w: f32, stage_h: f32) {
        let sw = stage_w.max(320.0);
        let sh = stage_h.max(180.0);
        let (_, _, w, h) = self.rect_in_stage(sw, sh);
        let margin_x = (sw * 0.03).clamp(8.0, 24.0);
        let margin_y = (sh * 0.04).clamp(8.0, 24.0);
        let (x, y) = match corner {
            CameraCorner::TopLeft => (margin_x, margin_y),
            CameraCorner::TopRight => ((sw - w - margin_x).max(0.0), margin_y),
            CameraCorner::BottomLeft => (margin_x, (sh - h - margin_y).max(0.0)),
            CameraCorner::BottomRight => (
                (sw - w - margin_x).max(0.0),
                (sh - h - margin_y).max(0.0),
            ),
        };
        self.pos_x = (x / sw).clamp(0.0, 0.95);
        self.pos_y = (y / sh).clamp(0.0, 0.95);
    }
}

#[derive(Default)]
struct SharedCameraSlot {
    generation: u64,
    bgra: Vec<u8>,
    error: Option<String>,
}

struct RecordingTee {
    path: PathBuf,
    child: Child,
    stdin: Option<ChildStdin>,
}

pub struct CameraFrameSnapshot {
    pub generation: u64,
    pub image: Arc<RenderImage>,
}

/// Shared, thread-safe live V4L2 webcam engine backed by a single `ffmpeg` reader process.
/// Supports zero-conflict frame teeing during recording so the webcam stays live in the preview
/// while simultaneously saving a synced webcam track for automatic compositing.
#[derive(Clone)]
pub struct CameraCaptureHandle {
    inner: Arc<Mutex<CameraCaptureInner>>,
    slot: Arc<Mutex<SharedCameraSlot>>,
    tee: Arc<Mutex<Option<RecordingTee>>>,
}

struct CameraCaptureInner {
    active_device: Option<String>,
    stop_flag: Option<Arc<AtomicBool>>,
    child: Option<Arc<Mutex<Option<Child>>>>,
    thread: Option<JoinHandle<()>>,
}

impl Default for CameraCaptureHandle {
    fn default() -> Self {
        Self::new()
    }
}

impl CameraCaptureHandle {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(CameraCaptureInner {
                active_device: None,
                stop_flag: None,
                child: None,
                thread: None,
            })),
            slot: Arc::new(Mutex::new(SharedCameraSlot::default())),
            tee: Arc::new(Mutex::new(None)),
        }
    }

    pub fn start_device(&self, device_path: &str) {
        let mut inner = self.inner.lock().unwrap();
        if inner.active_device.as_deref() == Some(device_path) {
            return;
        }
        stop_inner(&mut inner, &self.slot);

        let stop_flag = Arc::new(AtomicBool::new(false));
        let child_arc: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(None));
        let slot = self.slot.clone();
        let tee = self.tee.clone();
        let dev = device_path.to_string();
        let t_stop = stop_flag.clone();
        let t_child = child_arc.clone();

        if let Ok(mut s) = self.slot.lock() {
            s.error = None;
            s.generation = 0;
            s.bgra.clear();
        }

        let handle = thread::Builder::new()
            .name("wl-cam-capture".into())
            .spawn(move || {
                camera_reader_loop(dev, slot, tee, t_stop, t_child);
            })
            .ok();

        inner.active_device = Some(device_path.to_string());
        inner.stop_flag = Some(stop_flag);
        inner.child = Some(child_arc);
        inner.thread = handle;
    }

    pub fn stop(&self) {
        let _ = self.stop_recording_tee();
        if let Ok(mut inner) = self.inner.lock() {
            stop_inner(&mut inner, &self.slot);
        }
    }

    pub fn is_active(&self) -> bool {
        self.inner
            .lock()
            .map(|i| i.active_device.is_some())
            .unwrap_or(false)
    }

    pub fn error(&self) -> Option<String> {
        self.slot.lock().ok().and_then(|s| s.error.clone())
    }

    /// Starts teeing raw BGRA frames from the active webcam reader into a temporary MKV file.
    pub fn start_recording_tee(&self, output_path: PathBuf) -> Result<()> {
        let _ = self.stop_recording_tee();
        let size_arg = format!("{CAM_RAW_W}x{CAM_RAW_H}");
        let mut child = Command::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "bgra",
                "-s",
                &size_arg,
                "-r",
                "24",
                "-i",
                "pipe:0",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-crf",
                "18",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(&output_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("Failed to start webcam recorder tee (ffmpeg)")?;

        let stdin = child.stdin.take();
        if let Ok(mut guard) = self.tee.lock() {
            *guard = Some(RecordingTee {
                path: output_path,
                child,
                stdin,
            });
        }
        Ok(())
    }

    /// Flushes and finalizes the temporary webcam recording, returning its file path if created.
    pub fn stop_recording_tee(&self) -> Option<PathBuf> {
        let mut rec = self.tee.lock().ok()?.take()?;
        drop(rec.stdin.take());
        let _ = rec.child.wait();
        if rec.path.exists() {
            Some(rec.path)
        } else {
            None
        }
    }

    pub fn take_frame(
        &self,
        last_gen: u64,
        mirror: bool,
        square_crop: bool,
        force_refresh: bool,
    ) -> Option<CameraFrameSnapshot> {
        let guard = self.slot.lock().ok()?;
        if guard.generation == 0 || guard.bgra.len() != CAM_FRAME_BYTES {
            return None;
        }
        if !force_refresh && guard.generation == last_gen {
            return None;
        }
        let generation = guard.generation;
        let (w, h, pixels) = transform_bgra_frame(
            &guard.bgra,
            CAM_RAW_W,
            CAM_RAW_H,
            mirror,
            square_crop,
        );
        drop(guard);

        let rgba_img = RgbaImage::from_raw(w, h, pixels)?;
        let render_img = Arc::new(RenderImage::new(smallvec![Frame::new(rgba_img)]));
        Some(CameraFrameSnapshot {
            generation,
            image: render_img,
        })
    }
}

impl Drop for CameraCaptureInner {
    fn drop(&mut self) {
        if let Some(flag) = self.stop_flag.take() {
            flag.store(true, Ordering::SeqCst);
        }
        if let Some(child_arc) = self.child.take()
            && let Ok(mut guard) = child_arc.lock()
            && let Some(mut child) = guard.take()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn stop_inner(inner: &mut CameraCaptureInner, slot: &Arc<Mutex<SharedCameraSlot>>) {
    inner.active_device = None;
    if let Some(flag) = inner.stop_flag.take() {
        flag.store(true, Ordering::SeqCst);
    }
    if let Some(child_arc) = inner.child.take()
        && let Ok(mut guard) = child_arc.lock()
        && let Some(mut child) = guard.take()
    {
        let _ = child.kill();
        let _ = child.wait();
    }
    if let Some(handle) = inner.thread.take() {
        let _ = handle.join();
    }
    if let Ok(mut s) = slot.lock() {
        s.generation = 0;
        s.bgra.clear();
        s.error = None;
    }
}

fn camera_reader_loop(
    device: String,
    slot: Arc<Mutex<SharedCameraSlot>>,
    tee: Arc<Mutex<Option<RecordingTee>>>,
    stop_flag: Arc<AtomicBool>,
    child_holder: Arc<Mutex<Option<Child>>>,
) {
    let filter = format!(
        "fps=24,scale={CAM_RAW_W}:{CAM_RAW_H}:force_original_aspect_ratio=increase,crop={CAM_RAW_W}:{CAM_RAW_H}"
    );
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-fflags",
        "nobuffer",
        "-flags",
        "low_delay",
        "-f",
        "v4l2",
        "-i",
        &device,
        "-vf",
        &filter,
        "-pix_fmt",
        "bgra",
        "-f",
        "rawvideo",
        "pipe:1",
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            if let Ok(mut s) = slot.lock() {
                s.error = Some(format!("Could not start ffmpeg for {device}: {e}"));
            }
            return;
        }
    };

    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return;
    };
    let stderr = child.stderr.take();

    if let Ok(mut holder) = child_holder.lock() {
        *holder = Some(child);
    }

    let stderr_last = Arc::new(Mutex::new(None::<String>));
    if let Some(stderr) = stderr {
        let err_ref = stderr_last.clone();
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                let trimmed = line.trim();
                if !trimmed.is_empty()
                    && let Ok(mut e) = err_ref.lock()
                {
                    *e = Some(trimmed.to_string());
                }
            }
        });
    }

    let mut buf = vec![0u8; CAM_FRAME_BYTES];
    while !stop_flag.load(Ordering::Relaxed) {
        if stdout.read_exact(&mut buf).is_err() {
            break;
        }
        for px in buf.chunks_exact_mut(4) {
            px[3] = 0xff;
        }

        // Tee raw BGRA frame to active recording encoder if recording with camera overlay
        if let Ok(mut tee_guard) = tee.lock()
            && let Some(rec) = tee_guard.as_mut()
            && let Some(stdin) = rec.stdin.as_mut()
            && stdin.write_all(&buf).is_err()
        {
            rec.stdin = None;
        }

        if let Ok(mut s) = slot.lock() {
            if s.bgra.len() != CAM_FRAME_BYTES {
                s.bgra = vec![0u8; CAM_FRAME_BYTES];
            }
            s.bgra.copy_from_slice(&buf);
            s.generation = s.generation.wrapping_add(1).max(1);
            s.error = None;
        }
    }

    if let Ok(mut holder) = child_holder.lock()
        && let Some(mut child) = holder.take()
    {
        let _ = child.kill();
        let _ = child.wait();
    }

    if !stop_flag.load(Ordering::Relaxed) {
        let detail = stderr_last
            .lock()
            .ok()
            .and_then(|e| e.clone())
            .unwrap_or_else(|| format!("Camera stream ended ({device} may be busy or disconnected)"));
        if let Ok(mut s) = slot.lock() {
            s.error = Some(detail);
        }
    }
}

/// Probes video dimensions `(width, height)` via `ffprobe`, falling back to `1920x1080`.
fn probe_video_dimensions(path: &Path) -> (u32, u32) {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=p=0:s=x",
        ])
        .arg(path)
        .output();

    if let Ok(out) = out
        && out.status.success()
    {
        let txt = String::from_utf8_lossy(&out.stdout);
        if let Some((w_s, h_s)) = txt.trim().split_once('x')
            && let (Ok(w), Ok(h)) = (w_s.parse::<u32>(), h_s.parse::<u32>())
            && w > 0
            && h > 0
        {
            return (w, h);
        }
    }
    (1920, 1080)
}

/// Composites the recorded webcam track onto the recorded screen video at the exact normalized
/// position, size, shape, and mirror settings placed in the preview canvas.
pub fn composite_camera_overlay(
    screen_path: &Path,
    cam_path: &Path,
    final_path: &Path,
    settings: &CameraOverlaySettings,
) -> Result<()> {
    let (main_w, main_h) = probe_video_dimensions(screen_path);
    let (rx, ry, rw, rh) = settings.rect_in_stage(main_w as f32, main_h as f32);
    let cam_w = ((rw.round() as u32) & !1).max(64);
    let cam_h = ((rh.round() as u32) & !1).max(64);
    let cam_x = (rx.round() as i32).clamp(0, (main_w.saturating_sub(cam_w)) as i32);
    let cam_y = (ry.round() as i32).clamp(0, (main_h.saturating_sub(cam_h)) as i32);

    let flip = if settings.mirror { "hflip," } else { "" };
    let filter_complex = match settings.shape {
        CameraShape::Rounded => format!(
            "[1:v]{flip}scale={cam_w}:{cam_h},format=yuva420p[cam];[0:v][cam]overlay=x={cam_x}:y={cam_y}:shortest=1[out]"
        ),
        CameraShape::Circle => format!(
            "[1:v]{flip}crop=ih:ih,scale={cam_w}:{cam_w},format=yuva420p,geq=lum='p(X,Y)':cb='p(X,Y)':cr='p(X,Y)':a='if(lte(hypot(X-W/2,Y-H/2),W/2-1),255,0)'[cam];[0:v][cam]overlay=x={cam_x}:y={cam_y}:shortest=1[out]"
        ),
    };

    let output = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(screen_path)
        .arg("-i")
        .arg(cam_path)
        .args(["-filter_complex", &filter_complex])
        .args([
            "-map",
            "[out]",
            "-map",
            "0:a?",
            "-c:a",
            "copy",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "18",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(final_path)
        .output()
        .context("Failed to execute ffmpeg for camera overlay compositing")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("Camera composite failed: {}", stderr.trim());
    }
    Ok(())
}

/// Applies optional horizontal mirroring and center square crop (for Circle overlay) in memory.
pub fn transform_bgra_frame(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    mirror: bool,
    square_crop: bool,
) -> (u32, u32, Vec<u8>) {
    let (crop_x, crop_y, dst_w, dst_h) = if square_crop {
        let side = src_w.min(src_h);
        ((src_w - side) / 2, (src_h - side) / 2, side, side)
    } else {
        (0, 0, src_w, src_h)
    };

    if !mirror && !square_crop {
        return (src_w, src_h, src.to_vec());
    }

    let mut out = vec![0u8; (dst_w * dst_h * 4) as usize];
    for dy in 0..dst_h {
        let sy = crop_y + dy;
        let src_row = (sy * src_w * 4) as usize;
        let dst_row = (dy * dst_w * 4) as usize;
        for dx in 0..dst_w {
            let rel_x = if mirror { dst_w - 1 - dx } else { dx };
            let sx = crop_x + rel_x;
            let s_off = src_row + (sx * 4) as usize;
            let d_off = dst_row + (dx * 4) as usize;
            out[d_off..d_off + 4].copy_from_slice(&src[s_off..s_off + 4]);
        }
    }

    (dst_w, dst_h, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirror_flips_horizontal_pixels() {
        let mut src = vec![0u8; 4 * 2 * 4];
        for y in 0..2u32 {
            for x in 0..4u32 {
                let off = ((y * 4 + x) * 4) as usize;
                src[off] = (x + 1 + y * 10) as u8;
                src[off + 3] = 255;
            }
        }
        let (w, h, out) = transform_bgra_frame(&src, 4, 2, true, false);
        assert_eq!((w, h), (4, 2));
        assert_eq!(out[0], 4);
        assert_eq!(out[4], 3);
        assert_eq!(out[8], 2);
        assert_eq!(out[12], 1);
    }

    #[test]
    fn square_crop_centers_and_mirrors() {
        let mut src = vec![0u8; 4 * 2 * 4];
        for y in 0..2u32 {
            for x in 0..4u32 {
                let off = ((y * 4 + x) * 4) as usize;
                src[off] = (x + 10 * y) as u8;
                src[off + 3] = 255;
            }
        }
        let (w, h, out) = transform_bgra_frame(&src, 4, 2, false, true);
        assert_eq!((w, h), (2, 2));
        assert_eq!(out[0], 1);
        assert_eq!(out[4], 2);
        assert_eq!(out[8], 11);
        assert_eq!(out[12], 12);

        let (_, _, out_m) = transform_bgra_frame(&src, 4, 2, true, true);
        assert_eq!(out_m[0], 2);
        assert_eq!(out_m[4], 1);
        assert_eq!(out_m[8], 12);
        assert_eq!(out_m[12], 11);
    }

    #[test]
    fn rect_in_stage_clamps_within_bounds() {
        let mut cfg = CameraOverlaySettings {
            pos_x: 0.99,
            pos_y: 0.99,
            width_frac: 0.30,
            ..Default::default()
        };
        let (x, y, w, h) = cfg.rect_in_stage(640.0, 360.0);
        assert!(x + w <= 640.1);
        assert!(y + h <= 360.1);
        cfg.snap_to_corner(CameraCorner::TopLeft, 640.0, 360.0);
        assert!(cfg.pos_x < 0.05 && cfg.pos_y < 0.08);
    }
}
