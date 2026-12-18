use std::{
    collections::HashMap,
    ffi::CString,
    fs::File,
    os::fd::{AsFd, FromRawFd},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use gpui::RenderImage;
use image::{Frame, RgbaImage};
use memmap2::MmapMut;
use smallvec::smallvec;
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    backend::ObjectId,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_buffer::WlBuffer,
        wl_output::{self, Mode, WlOutput},
        wl_registry::WlRegistry,
        wl_shm::{Format as ShmFormat, WlShm},
        wl_shm_pool::WlShmPool,
    },
};
use wayland_protocols::{
    ext::{
        image_capture_source::v1::client::{
            ext_image_capture_source_v1::ExtImageCaptureSourceV1,
            ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1,
        },
        image_copy_capture::v1::client::{
            ext_image_copy_capture_frame_v1::{self, ExtImageCopyCaptureFrameV1, FailureReason},
            ext_image_copy_capture_manager_v1::{ExtImageCopyCaptureManagerV1, Options as ExtOptions},
            ext_image_copy_capture_session_v1::{self, ExtImageCopyCaptureSessionV1},
        },
    },
    xdg::xdg_output::zv1::client::{
        zxdg_output_manager_v1::ZxdgOutputManagerV1,
        zxdg_output_v1::{self, ZxdgOutputV1},
    },
};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{self, Flags as FrameFlags, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
};

const MAX_PREVIEW_W: u32 = 820;
const MAX_PREVIEW_H: u32 = 460;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewTarget {
    pub enabled: bool,
    pub output_name: String,
    pub cap_cursor: bool,
    /// Logical (x, y, w, h) in Region mode.
    pub crop_region: Option<(i32, i32, u32, u32)>,
    pub crop_to_area: bool,
    pub interval_ms: u64,
    pub accent_rgb: (u8, u8, u8),
}

impl Default for PreviewTarget {
    fn default() -> Self {
        Self {
            enabled: true,
            output_name: String::new(),
            cap_cursor: true,
            crop_region: None,
            crop_to_area: true,
            interval_ms: 67,
            accent_rgb: (0xa8, 0xc7, 0xfa),
        }
    }
}

#[derive(Default)]
struct SharedFrameSlot {
    generation: u64,
    width: u32,
    height: u32,
    bgra: Vec<u8>,
    source_label: String,
    error: Option<String>,
    protocol_unsupported: bool,
}

pub struct LivePreviewSnapshot {
    pub generation: u64,
    pub image: Arc<RenderImage>,
    pub width: u32,
    pub height: u32,
    pub source_label: String,
}

pub struct LivePreviewHandle {
    target: Arc<Mutex<PreviewTarget>>,
    slot: Arc<Mutex<SharedFrameSlot>>,
    stop_flag: Arc<AtomicBool>,
    _thread: Option<JoinHandle<()>>,
}

impl LivePreviewHandle {
    pub fn start(initial: PreviewTarget) -> Self {
        let target = Arc::new(Mutex::new(initial));
        let slot = Arc::new(Mutex::new(SharedFrameSlot::default()));
        let stop_flag = Arc::new(AtomicBool::new(false));

        let t_target = target.clone();
        let t_slot = slot.clone();
        let t_stop = stop_flag.clone();

        let handle = thread::Builder::new()
            .name("wl-preview".into())
            .spawn(move || {
                if let Err(err) = preview_loop(t_target, t_slot.clone(), t_stop)
                    && let Ok(mut s) = t_slot.lock()
                {
                    s.error = Some(format!("{err:#}"));
                }
            })
            .ok();

        Self {
            target,
            slot,
            stop_flag,
            _thread: handle,
        }
    }

    pub fn update_target(&self, new_target: PreviewTarget) {
        if let Ok(mut t) = self.target.lock()
            && *t != new_target
        {
            *t = new_target;
        }
    }

    pub fn take_if_newer(&self, last_gen: u64) -> Option<LivePreviewSnapshot> {
        let guard = self.slot.lock().ok()?;
        if guard.generation == 0 || guard.generation == last_gen || guard.bgra.is_empty() {
            return None;
        }
        let w = guard.width;
        let h = guard.height;
        let bgra = guard.bgra.clone();
        let generation = guard.generation;
        let source_label = guard.source_label.clone();
        drop(guard);

        let rgba_img = RgbaImage::from_raw(w, h, bgra)?;
        let frame = Frame::new(rgba_img);
        let render_img = Arc::new(RenderImage::new(smallvec![frame]));
        Some(LivePreviewSnapshot {
            generation,
            image: render_img,
            width: w,
            height: h,
            source_label,
        })
    }

    pub fn error(&self) -> Option<String> {
        self.slot.lock().ok().and_then(|s| s.error.clone())
    }

    pub fn is_protocol_unsupported(&self) -> bool {
        self.slot
            .lock()
            .map(|s| s.protocol_unsupported)
            .unwrap_or(false)
    }
}

impl Drop for LivePreviewHandle {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
    }
}

#[derive(Clone, Debug)]
struct TrackedOutput {
    wl_output: WlOutput,
    name: Option<String>,
    x: i32,
    y: i32,
    logical_w: i32,
    logical_h: i32,
    pixel_w: i32,
    pixel_h: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ShmSpec {
    format: ShmFormat,
    width: u32,
    height: u32,
    stride: u32,
}

struct ReusableShmBuffer {
    spec: ShmSpec,
    _file: File,
    mmap: MmapMut,
    pool: WlShmPool,
    buffer: WlBuffer,
}

impl Drop for ReusableShmBuffer {
    fn drop(&mut self) {
        self.buffer.destroy();
        self.pool.destroy();
    }
}

impl ReusableShmBuffer {
    fn new(shm: &WlShm, qh: &QueueHandle<PreviewState>, spec: ShmSpec) -> Result<Self> {
        let size = (spec.stride as usize)
            .checked_mul(spec.height as usize)
            .context("SHM buffer size overflow")?;
        let file = create_memfd(size)?;
        let mmap = unsafe { MmapMut::map_mut(&file)? };
        let pool = shm.create_pool(file.as_fd(), size as i32, qh, ());
        let buffer = pool.create_buffer(
            0,
            spec.width as i32,
            spec.height as i32,
            spec.stride as i32,
            spec.format,
            qh,
            (),
        );
        Ok(Self {
            spec,
            _file: file,
            mmap,
            pool,
            buffer,
        })
    }
}

fn create_memfd(size: usize) -> Result<File> {
    let name = CString::new("wl-screenrec-preview").unwrap();
    let fd = unsafe { libc::memfd_create(name.as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error()).context("memfd_create failed");
    }
    let file = unsafe { File::from_raw_fd(fd) };
    file.set_len(size as u64)?;
    Ok(file)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FrameOutcome {
    Pending,
    Ready,
    Failed,
}

struct PreviewState {
    shm: WlShm,
    outputs: HashMap<ObjectId, TrackedOutput>,
    selected_spec: Option<ShmSpec>,
    buffer_done: bool,
    y_invert: bool,
    outcome: FrameOutcome,
    shm_buf: Option<ReusableShmBuffer>,
    copy_queued: bool,
    screencopy_version: u32,
    ext_size: Option<(u32, u32)>,
    ext_format: Option<ShmFormat>,
    ext_pending_size: Option<(u32, u32)>,
    ext_pending_format: Option<ShmFormat>,
    ext_ready: bool,
    ext_stopped: bool,
}

impl PreviewState {
    fn ensure_copy_queued(
        &mut self,
        frame: &ZwlrScreencopyFrameV1,
        qh: &QueueHandle<Self>,
    ) {
        if self.copy_queued {
            return;
        }
        let Some(spec) = self.selected_spec else {
            self.outcome = FrameOutcome::Failed;
            return;
        };
        let needs_realloc = self
            .shm_buf
            .as_ref()
            .map(|b| b.spec != spec)
            .unwrap_or(true);
        if needs_realloc {
            self.shm_buf = None;
            match ReusableShmBuffer::new(&self.shm, qh, spec) {
                Ok(buf) => self.shm_buf = Some(buf),
                Err(_) => {
                    self.outcome = FrameOutcome::Failed;
                    return;
                }
            }
        }
        if let Some(buf) = &self.shm_buf {
            frame.copy(&buf.buffer);
            self.copy_queued = true;
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for PreviewState {
    fn event(
        _state: &mut Self,
        _proxy: &WlRegistry,
        _event: <WlRegistry as Proxy>::Event,
        _data: &GlobalListContents,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlRegistry, ()> for PreviewState {
    fn event(
        _state: &mut Self,
        _proxy: &WlRegistry,
        _event: <WlRegistry as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlShm, ()> for PreviewState {
    fn event(
        _state: &mut Self,
        _proxy: &WlShm,
        _event: <WlShm as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlShmPool, ()> for PreviewState {
    fn event(
        _state: &mut Self,
        _proxy: &WlShmPool,
        _event: <WlShmPool as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlBuffer, ()> for PreviewState {
    fn event(
        _state: &mut Self,
        _proxy: &WlBuffer,
        _event: <WlBuffer as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZxdgOutputManagerV1, ()> for PreviewState {
    fn event(
        _state: &mut Self,
        _proxy: &ZxdgOutputManagerV1,
        _event: <ZxdgOutputManagerV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrScreencopyManagerV1, ()> for PreviewState {
    fn event(
        _state: &mut Self,
        _proxy: &ZwlrScreencopyManagerV1,
        _event: <ZwlrScreencopyManagerV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlOutput, ()> for PreviewState {
    fn event(
        state: &mut Self,
        proxy: &WlOutput,
        event: <WlOutput as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let Some(entry) = state.outputs.get_mut(&proxy.id()) {
            match event {
                wl_output::Event::Mode {
                    flags: WEnum::Value(flags),
                    width,
                    height,
                    ..
                } if flags.contains(Mode::Current) => {
                    entry.pixel_w = width;
                    entry.pixel_h = height;
                    if entry.logical_w == 0 {
                        entry.logical_w = width;
                        entry.logical_h = height;
                    }
                }
                wl_output::Event::Name { name } if entry.name.is_none() => {
                    entry.name = Some(name);
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<ZxdgOutputV1, ObjectId> for PreviewState {
    fn event(
        state: &mut Self,
        _proxy: &ZxdgOutputV1,
        event: <ZxdgOutputV1 as Proxy>::Event,
        out_id: &ObjectId,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let Some(entry) = state.outputs.get_mut(out_id) {
            match event {
                zxdg_output_v1::Event::Name { name } => entry.name = Some(name),
                zxdg_output_v1::Event::LogicalPosition { x, y } => {
                    entry.x = x;
                    entry.y = y;
                }
                zxdg_output_v1::Event::LogicalSize { width, height } => {
                    entry.logical_w = width;
                    entry.logical_h = height;
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<ZwlrScreencopyFrameV1, ()> for PreviewState {
    fn event(
        state: &mut Self,
        frame: &ZwlrScreencopyFrameV1,
        event: <ZwlrScreencopyFrameV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_screencopy_frame_v1::Event::Buffer {
                format: WEnum::Value(fmt),
                width,
                height,
                stride,
            } => {
                let is_8bit = matches!(
                    fmt,
                    ShmFormat::Xrgb8888
                        | ShmFormat::Argb8888
                        | ShmFormat::Xbgr8888
                        | ShmFormat::Abgr8888
                );
                let is_10bit = matches!(
                    fmt,
                    ShmFormat::Xrgb2101010
                        | ShmFormat::Argb2101010
                        | ShmFormat::Xbgr2101010
                        | ShmFormat::Abgr2101010
                );
                let prev_is_10bit = state.selected_spec.is_some_and(|s| {
                    matches!(
                        s.format,
                        ShmFormat::Xrgb2101010
                            | ShmFormat::Argb2101010
                            | ShmFormat::Xbgr2101010
                            | ShmFormat::Abgr2101010
                    )
                });
                if (is_8bit && (state.selected_spec.is_none() || prev_is_10bit))
                    || (is_10bit && state.selected_spec.is_none())
                {
                    state.selected_spec = Some(ShmSpec {
                        format: fmt,
                        width,
                        height,
                        stride,
                    });
                    if state.screencopy_version < 3 && is_8bit {
                        state.ensure_copy_queued(frame, qh);
                    }
                }
            }
            zwlr_screencopy_frame_v1::Event::Flags {
                flags: WEnum::Value(flags),
            } => {
                state.y_invert = flags.contains(FrameFlags::YInvert);
            }
            zwlr_screencopy_frame_v1::Event::BufferDone => {
                state.buffer_done = true;
                state.ensure_copy_queued(frame, qh);
            }
            zwlr_screencopy_frame_v1::Event::Ready { .. } => {
                state.outcome = FrameOutcome::Ready;
            }
            zwlr_screencopy_frame_v1::Event::Failed => {
                state.outcome = FrameOutcome::Failed;
            }
            _ => {}
        }
    }
}

fn prefer_shm_format(current: Option<ShmFormat>, candidate: ShmFormat) -> Option<ShmFormat> {
    let is_8bit = matches!(
        candidate,
        ShmFormat::Xrgb8888 | ShmFormat::Argb8888 | ShmFormat::Xbgr8888 | ShmFormat::Abgr8888
    );
    let is_10bit = matches!(
        candidate,
        ShmFormat::Xrgb2101010
            | ShmFormat::Argb2101010
            | ShmFormat::Xbgr2101010
            | ShmFormat::Abgr2101010
    );
    let prev_is_10bit = current.is_some_and(|f| {
        matches!(
            f,
            ShmFormat::Xrgb2101010
                | ShmFormat::Argb2101010
                | ShmFormat::Xbgr2101010
                | ShmFormat::Abgr2101010
        )
    });
    if (is_8bit && (current.is_none() || prev_is_10bit)) || (is_10bit && current.is_none()) {
        Some(candidate)
    } else {
        current
    }
}

impl Dispatch<ExtOutputImageCaptureSourceManagerV1, ()> for PreviewState {
    fn event(
        _state: &mut Self,
        _proxy: &ExtOutputImageCaptureSourceManagerV1,
        _event: <ExtOutputImageCaptureSourceManagerV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtImageCaptureSourceV1, ()> for PreviewState {
    fn event(
        _state: &mut Self,
        _proxy: &ExtImageCaptureSourceV1,
        _event: <ExtImageCaptureSourceV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtImageCopyCaptureManagerV1, ()> for PreviewState {
    fn event(
        _state: &mut Self,
        _proxy: &ExtImageCopyCaptureManagerV1,
        _event: <ExtImageCopyCaptureManagerV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtImageCopyCaptureSessionV1, ()> for PreviewState {
    fn event(
        state: &mut Self,
        _proxy: &ExtImageCopyCaptureSessionV1,
        event: <ExtImageCopyCaptureSessionV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        match event {
            ext_image_copy_capture_session_v1::Event::BufferSize { width, height } => {
                state.ext_pending_size = Some((width, height));
            }
            ext_image_copy_capture_session_v1::Event::ShmFormat {
                format: WEnum::Value(fmt),
            } => {
                state.ext_pending_format = prefer_shm_format(state.ext_pending_format, fmt);
            }
            ext_image_copy_capture_session_v1::Event::Done => {
                // Commit constraint batch atomically so mid-session updates stay consistent.
                if let Some(sz) = state.ext_pending_size.take() {
                    state.ext_size = Some(sz);
                }
                if let Some(fmt) = state.ext_pending_format.take() {
                    state.ext_format = Some(fmt);
                }
                state.ext_ready = true;
            }
            ext_image_copy_capture_session_v1::Event::Stopped => {
                state.ext_stopped = true;
                state.outcome = FrameOutcome::Failed;
            }
            _ => {}
        }
    }
}

impl Dispatch<ExtImageCopyCaptureFrameV1, ()> for PreviewState {
    fn event(
        state: &mut Self,
        _proxy: &ExtImageCopyCaptureFrameV1,
        event: <ExtImageCopyCaptureFrameV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        match event {
            ext_image_copy_capture_frame_v1::Event::Ready => {
                state.outcome = FrameOutcome::Ready;
            }
            ext_image_copy_capture_frame_v1::Event::Failed { reason } => {
                if matches!(reason, WEnum::Value(FailureReason::Stopped)) {
                    state.ext_stopped = true;
                }
                state.outcome = FrameOutcome::Failed;
            }
            _ => {}
        }
    }
}

enum PreviewProtocol {
    Wlr(ZwlrScreencopyManagerV1),
    Ext {
        src_mgr: ExtOutputImageCaptureSourceManagerV1,
        copy_mgr: ExtImageCopyCaptureManagerV1,
    },
}

fn preview_loop(
    target_arc: Arc<Mutex<PreviewTarget>>,
    slot_arc: Arc<Mutex<SharedFrameSlot>>,
    stop_flag: Arc<AtomicBool>,
) -> Result<()> {
    let Ok(conn) = Connection::connect_to_env() else {
        if let Ok(mut s) = slot_arc.lock() {
            s.protocol_unsupported = true;
            s.error = Some("Live preview requires an active Wayland session.".into());
        }
        return Ok(());
    };
    let (gm, mut queue) =
        registry_queue_init::<PreviewState>(&conn).context("Wayland registry init failed")?;
    let qh = queue.handle();

    let shm: WlShm = gm
        .bind(&qh, 1..=WlShm::interface().version, ())
        .context("Compositor missing wl_shm")?;
    let xdg_mgr: Option<ZxdgOutputManagerV1> = gm
        .bind(&qh, 1..=ZxdgOutputManagerV1::interface().version, ())
        .ok();

    let protocol = if let Ok(wlr) =
        gm.bind::<ZwlrScreencopyManagerV1, _, _>(&qh, 1..=ZwlrScreencopyManagerV1::interface().version, ())
    {
        PreviewProtocol::Wlr(wlr)
    } else if let (Ok(src_mgr), Ok(copy_mgr)) = (
        gm.bind::<ExtOutputImageCaptureSourceManagerV1, _, _>(
            &qh,
            1..=ExtOutputImageCaptureSourceManagerV1::interface().version,
            (),
        ),
        gm.bind::<ExtImageCopyCaptureManagerV1, _, _>(
            &qh,
            1..=ExtImageCopyCaptureManagerV1::interface().version,
            (),
        ),
    ) {
        PreviewProtocol::Ext { src_mgr, copy_mgr }
    } else {
        if let Ok(mut s) = slot_arc.lock() {
            s.protocol_unsupported = true;
            s.error = Some(
                "Compositor does not expose wlr-screencopy or ext-image-copy-capture.".into(),
            );
        }
        return Ok(());
    };

    let sc_ver = match &protocol {
        PreviewProtocol::Wlr(m) => m.version(),
        PreviewProtocol::Ext { .. } => 0,
    };

    let registry = conn.display().get_registry(&qh, ());
    let mut state = PreviewState {
        shm,
        outputs: HashMap::new(),
        selected_spec: None,
        buffer_done: false,
        y_invert: false,
        outcome: FrameOutcome::Pending,
        shm_buf: None,
        copy_queued: false,
        screencopy_version: sc_ver,
        ext_size: None,
        ext_format: None,
        ext_pending_size: None,
        ext_pending_format: None,
        ext_ready: false,
        ext_stopped: false,
    };

    let mut _xdg_holders = Vec::new();
    for g in gm.contents().clone_list() {
        if g.interface == WlOutput::interface().name {
            let ver = g.version.min(WlOutput::interface().version);
            let wl_output: WlOutput = registry.bind(g.name, ver, &qh, ());
            let id = wl_output.id();
            if let Some(ref mgr) = xdg_mgr {
                let xdg = mgr.get_xdg_output(&wl_output, &qh, id.clone());
                _xdg_holders.push(xdg);
            }
            state.outputs.insert(
                id,
                TrackedOutput {
                    wl_output,
                    name: None,
                    x: 0,
                    y: 0,
                    logical_w: 0,
                    logical_h: 0,
                    pixel_w: 0,
                    pixel_h: 0,
                },
            );
        }
    }

    queue.roundtrip(&mut state)?;
    queue.roundtrip(&mut state)?;

    for (idx, out) in state.outputs.values_mut().enumerate() {
        if out.name.is_none() {
            out.name = Some(format!("Output-{}", idx + 1));
        }
    }

    let mut ext_session: Option<(ObjectId, bool, ExtImageCaptureSourceV1, ExtImageCopyCaptureSessionV1)> =
        None;

    while !stop_flag.load(Ordering::Relaxed) {
        let target = target_arc
            .lock()
            .map(|t| t.clone())
            .unwrap_or_default();

        if !target.enabled {
            // Release ext capture session when paused so compositor drops capture state.
            if let Some((_, _, old_src, old_sess)) = ext_session.take() {
                old_sess.destroy();
                old_src.destroy();
                let _ = queue.flush();
            }
            thread::sleep(Duration::from_millis(120));
            continue;
        }

        let Some(output) = select_output(&state.outputs, &target) else {
            thread::sleep(Duration::from_millis(250));
            continue;
        };

        let frame_start = Instant::now();
        state.selected_spec = None;
        state.buffer_done = false;
        state.y_invert = false;
        state.outcome = FrameOutcome::Pending;
        state.copy_queued = false;

        match &protocol {
            PreviewProtocol::Wlr(screencopy_mgr) => {
                let overlay_cursor = i32::from(target.cap_cursor);
                let frame =
                    screencopy_mgr.capture_output(overlay_cursor, &output.wl_output, &qh, ());

                while state.outcome == FrameOutcome::Pending && !stop_flag.load(Ordering::Relaxed) {
                    if queue.blocking_dispatch(&mut state).is_err() {
                        state.outcome = FrameOutcome::Failed;
                        break;
                    }
                }
                frame.destroy();
            }
            PreviewProtocol::Ext { src_mgr, copy_mgr } => {
                let out_id = output.wl_output.id();
                let need_new = state.ext_stopped
                    || ext_session
                        .as_ref()
                        .is_none_or(|(id, cur, _, _)| *id != out_id || *cur != target.cap_cursor);

                if need_new {
                    if let Some((_, _, old_src, old_sess)) = ext_session.take() {
                        old_sess.destroy();
                        old_src.destroy();
                    }
                    state.ext_size = None;
                    state.ext_format = None;
                    state.ext_pending_size = None;
                    state.ext_pending_format = None;
                    state.ext_ready = false;
                    state.ext_stopped = false;
                    let src = src_mgr.create_source(&output.wl_output, &qh, ());
                    let opts = if target.cap_cursor {
                        ExtOptions::PaintCursors
                    } else {
                        ExtOptions::empty()
                    };
                    let sess = copy_mgr.create_session(&src, opts, &qh, ());
                    ext_session = Some((out_id, target.cap_cursor, src, sess));

                    while !state.ext_ready && !state.ext_stopped && !stop_flag.load(Ordering::Relaxed)
                    {
                        if queue.blocking_dispatch(&mut state).is_err() {
                            state.ext_stopped = true;
                            break;
                        }
                    }
                }

                if let (Some((w, h)), Some(fmt), Some((_, _, _, sess))) =
                    (state.ext_size, state.ext_format, ext_session.as_ref())
                    && w > 0
                    && h > 0
                    && !state.ext_stopped
                    && let Some(stride) = w.checked_mul(4)
                {
                    let spec = ShmSpec {
                        format: fmt,
                        width: w,
                        height: h,
                        stride,
                    };
                    let needs_realloc = state
                        .shm_buf
                        .as_ref()
                        .map(|b| b.spec != spec)
                        .unwrap_or(true);
                    if needs_realloc {
                        state.shm_buf = ReusableShmBuffer::new(&state.shm, &qh, spec).ok();
                    }
                    if let Some(buf) = &state.shm_buf {
                        let frame = sess.create_frame(&qh, ());
                        frame.attach_buffer(&buf.buffer);
                        frame.damage_buffer(0, 0, w as i32, h as i32);
                        frame.capture();
                        while state.outcome == FrameOutcome::Pending
                            && !stop_flag.load(Ordering::Relaxed)
                        {
                            if queue.blocking_dispatch(&mut state).is_err() {
                                state.outcome = FrameOutcome::Failed;
                                break;
                            }
                        }
                        frame.destroy();
                    } else {
                        state.outcome = FrameOutcome::Failed;
                    }
                } else {
                    state.outcome = FrameOutcome::Failed;
                }
            }
        }

        if state.outcome == FrameOutcome::Ready
            && let Some(buf) = &state.shm_buf
        {
            let spec = buf.spec;
            let plan = compute_crop(&output, spec.width, spec.height, &target);

            let (dst_w, dst_h, bgra) = downsample_to_bgra(
                &buf.mmap,
                spec,
                state.y_invert,
                plan.crop_x,
                plan.crop_y,
                plan.crop_w,
                plan.crop_h,
                plan.overlay_box,
                target.accent_rgb,
            );

            if let Ok(mut slot) = slot_arc.lock() {
                slot.generation = slot.generation.wrapping_add(1).max(1);
                slot.width = dst_w;
                slot.height = dst_h;
                slot.bgra = bgra;
                slot.source_label = plan.source_label;
                slot.error = None;
                slot.protocol_unsupported = false;
            }
        }

        let _ = queue.flush();

        if state.outcome == FrameOutcome::Failed {
            thread::sleep(Duration::from_millis(250));
            continue;
        }

        let interval = Duration::from_millis(target.interval_ms.clamp(33, 500));
        let elapsed = frame_start.elapsed();
        if elapsed < interval {
            thread::sleep(interval - elapsed);
        }
    }

    if let Some((_, _, src, sess)) = ext_session {
        sess.destroy();
        src.destroy();
    }

    Ok(())
}

#[allow(clippy::mutable_key_type)]
fn select_output(
    outputs: &HashMap<ObjectId, TrackedOutput>,
    target: &PreviewTarget,
) -> Option<TrackedOutput> {
    let mut list: Vec<&TrackedOutput> = outputs
        .values()
        .filter(|o| o.logical_w > 0 && o.logical_h > 0)
        .collect();
    list.sort_by(|a, b| a.x.cmp(&b.x).then(a.name.cmp(&b.name)));

    if let Some((rx, ry, rw, rh)) = target.crop_region
        && let Some(found) = list.iter().find(|o| {
            rx >= o.x
                && rx + rw as i32 <= o.x + o.logical_w
                && ry >= o.y
                && ry + rh as i32 <= o.y + o.logical_h
        })
    {
        return Some((*found).clone());
    }

    if !target.output_name.is_empty()
        && let Some(found) = list
            .iter()
            .find(|o| o.name.as_deref() == Some(target.output_name.as_str()))
    {
        return Some((*found).clone());
    }

    list.first().map(|o| (*o).clone())
}

struct CropPlan {
    crop_x: u32,
    crop_y: u32,
    crop_w: u32,
    crop_h: u32,
    overlay_box: Option<(u32, u32, u32, u32)>,
    source_label: String,
}

fn compute_crop(
    output: &TrackedOutput,
    buf_w: u32,
    buf_h: u32,
    target: &PreviewTarget,
) -> CropPlan {
    let out_name = output.name.clone().unwrap_or_else(|| "Display".into());
    if let Some((rx, ry, rw, rh)) = target.crop_region
        && output.logical_w > 0
        && output.logical_h > 0
    {
        let scale_x = buf_w as f64 / output.logical_w as f64;
        let scale_y = buf_h as f64 / output.logical_h as f64;
        let px_x = (((rx - output.x) as f64) * scale_x)
            .round()
            .clamp(0.0, (buf_w.saturating_sub(1)) as f64) as u32;
        let px_y = (((ry - output.y) as f64) * scale_y)
            .round()
            .clamp(0.0, (buf_h.saturating_sub(1)) as f64) as u32;
        let px_w = ((rw as f64) * scale_x)
            .round()
            .clamp(1.0, (buf_w - px_x).max(1) as f64) as u32;
        let px_h = ((rh as f64) * scale_y)
            .round()
            .clamp(1.0, (buf_h - px_y).max(1) as f64) as u32;

        if target.crop_to_area {
            return CropPlan {
                crop_x: px_x,
                crop_y: px_y,
                crop_w: px_w,
                crop_h: px_h,
                overlay_box: None,
                source_label: format!("Area {rw}x{rh} on {out_name}"),
            };
        }
        return CropPlan {
            crop_x: 0,
            crop_y: 0,
            crop_w: buf_w,
            crop_h: buf_h,
            overlay_box: Some((px_x, px_y, px_w, px_h)),
            source_label: format!("{out_name} (Area {rw}x{rh})"),
        };
    }

    CropPlan {
        crop_x: 0,
        crop_y: 0,
        crop_w: buf_w,
        crop_h: buf_h,
        overlay_box: None,
        source_label: format!("{out_name} ({buf_w}x{buf_h})"),
    }
}

#[allow(clippy::too_many_arguments)]
fn downsample_to_bgra(
    src: &[u8],
    spec: ShmSpec,
    y_invert: bool,
    crop_x: u32,
    crop_y: u32,
    crop_w: u32,
    crop_h: u32,
    overlay_box: Option<(u32, u32, u32, u32)>,
    accent_rgb: (u8, u8, u8),
) -> (u32, u32, Vec<u8>) {
    let scale = (MAX_PREVIEW_W as f64 / crop_w.max(1) as f64)
        .min(MAX_PREVIEW_H as f64 / crop_h.max(1) as f64)
        .min(1.0);
    let dst_w = ((crop_w as f64 * scale).round() as u32).max(1);
    let dst_h = ((crop_h as f64 * scale).round() as u32).max(1);

    let dst_box = overlay_box.map(|(bx, by, bw, bh)| {
        let x0 = ((bx as f64 * dst_w as f64) / crop_w.max(1) as f64).round() as u32;
        let y0 = ((by as f64 * dst_h as f64) / crop_h.max(1) as f64).round() as u32;
        let x1 = (((bx + bw) as f64 * dst_w as f64) / crop_w.max(1) as f64)
            .round()
            .min(dst_w as f64) as u32;
        let y1 = (((by + bh) as f64 * dst_h as f64) / crop_h.max(1) as f64)
            .round()
            .min(dst_h as f64) as u32;
        (x0, y0, x1.max(x0 + 1).min(dst_w), y1.max(y0 + 1).min(dst_h))
    });

    let stride = spec.stride as usize;
    let mut out = vec![0u8; (dst_w * dst_h * 4) as usize];

    for dy in 0..dst_h {
        let rel_y = ((dy as u64 * crop_h as u64) / dst_h as u64) as u32;
        let mut sy = crop_y + rel_y;
        if y_invert {
            sy = spec.height.saturating_sub(1).saturating_sub(sy);
        }
        let row_off = (sy as usize) * stride;
        let dst_row = (dy * dst_w * 4) as usize;

        for dx in 0..dst_w {
            let rel_x = ((dx as u64 * crop_w as u64) / dst_w as u64) as u32;
            let sx = crop_x + rel_x;
            let s_off = row_off + (sx as usize) * 4;
            let d_off = dst_row + (dx * 4) as usize;
            if s_off + 3 < src.len() {
                let (mut b, mut g, mut r) = decode_pixel_bgr(src, s_off, spec.format);

                if let Some((x0, y0, x1, y1)) = dst_box {
                    let inside = dx >= x0 && dx < x1 && dy >= y0 && dy < y1;
                    let on_border = inside
                        && (dx < x0 + 2
                            || dx + 2 >= x1
                            || dy < y0 + 2
                            || dy + 2 >= y1);
                    if on_border {
                        r = accent_rgb.0;
                        g = accent_rgb.1;
                        b = accent_rgb.2;
                    } else if !inside {
                        b = (b as u16 * 130 / 255) as u8;
                        g = (g as u16 * 130 / 255) as u8;
                        r = (r as u16 * 130 / 255) as u8;
                    }
                }

                out[d_off] = b;
                out[d_off + 1] = g;
                out[d_off + 2] = r;
                out[d_off + 3] = 0xff;
            }
        }
    }

    (dst_w, dst_h, out)
}

#[inline]
fn decode_pixel_bgr(src: &[u8], off: usize, fmt: ShmFormat) -> (u8, u8, u8) {
    match fmt {
        ShmFormat::Xbgr8888 | ShmFormat::Abgr8888 => {
            // Little-endian in memory: [R, G, B, A]
            (src[off + 2], src[off + 1], src[off])
        }
        ShmFormat::Xrgb2101010 | ShmFormat::Argb2101010 => {
            let word = u32::from_le_bytes([src[off], src[off + 1], src[off + 2], src[off + 3]]);
            let r = ((word >> 20) & 0x3ff) >> 2;
            let g = ((word >> 10) & 0x3ff) >> 2;
            let b = (word & 0x3ff) >> 2;
            (b as u8, g as u8, r as u8)
        }
        ShmFormat::Xbgr2101010 | ShmFormat::Abgr2101010 => {
            let word = u32::from_le_bytes([src[off], src[off + 1], src[off + 2], src[off + 3]]);
            let b = ((word >> 20) & 0x3ff) >> 2;
            let g = ((word >> 10) & 0x3ff) >> 2;
            let r = (word & 0x3ff) >> 2;
            (b as u8, g as u8, r as u8)
        }
        _ => {
            // Xrgb8888 / Argb8888 little-endian in memory: [B, G, R, A]
            (src[off], src[off + 1], src[off + 2])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downsample_xrgb_and_xbgr_channel_order() {
        let mut src = vec![0u8; 2 * 2 * 4];
        for px in src.as_chunks_mut::<4>().0 {
            px[0] = 250;
            px[1] = 100;
            px[2] = 20;
            px[3] = 0;
        }
        let spec = ShmSpec {
            format: ShmFormat::Xbgr8888,
            width: 2,
            height: 2,
            stride: 8,
        };
        let (w, h, out) =
            downsample_to_bgra(&src, spec, false, 0, 0, 2, 2, None, (0xa8, 0xc7, 0xfa));
        assert_eq!((w, h), (2, 2));
        assert_eq!(&out[0..4], &[20, 100, 250, 255]);

        let spec_xrgb = ShmSpec {
            format: ShmFormat::Xrgb8888,
            width: 2,
            height: 2,
            stride: 8,
        };
        let (_, _, out2) =
            downsample_to_bgra(&src, spec_xrgb, false, 0, 0, 2, 2, None, (0xa8, 0xc7, 0xfa));
        assert_eq!(&out2[0..4], &[250, 100, 20, 255]);
    }

    #[test]
    fn downsample_y_invert_and_overlay_box() {
        let mut src = vec![0u8; 4 * 4 * 4];
        for x in 0..4 {
            src[x * 4] = 255;
            let off = (3 * 4 + x) * 4;
            src[off + 1] = 255;
        }
        let spec = ShmSpec {
            format: ShmFormat::Xrgb8888,
            width: 4,
            height: 4,
            stride: 16,
        };
        let (_, _, out) =
            downsample_to_bgra(&src, spec, true, 0, 0, 4, 4, None, (0xa8, 0xc7, 0xfa));
        assert_eq!(&out[0..4], &[0, 255, 0, 255]);

        let (_, _, out_box) = downsample_to_bgra(
            &src,
            spec,
            false,
            0,
            0,
            4,
            4,
            Some((1, 1, 2, 2)),
            (0xa8, 0xc7, 0xfa),
        );
        let border_off = 5 * 4;
        assert_eq!(&out_box[border_off..border_off + 4], &[0xfa, 0xc7, 0xa8, 0xff]);
    }

    #[test]
    fn decode_10bit_xrgb2101010() {
        let word: u32 = (1023 << 20) | (512 << 10);
        let bytes = word.to_le_bytes();
        let (b, g, r) = decode_pixel_bgr(&bytes, 0, ShmFormat::Xrgb2101010);
        assert_eq!((b, g, r), (0, 128, 255));
    }

    #[test]
    fn prefer_shm_format_ranks_8bit_above_10bit_and_skips_unsupported() {
        let mut chosen = None;
        chosen = prefer_shm_format(chosen, ShmFormat::Nv12);
        assert_eq!(chosen, None);
        chosen = prefer_shm_format(chosen, ShmFormat::Xrgb2101010);
        assert_eq!(chosen, Some(ShmFormat::Xrgb2101010));
        chosen = prefer_shm_format(chosen, ShmFormat::Xrgb8888);
        assert_eq!(chosen, Some(ShmFormat::Xrgb8888));
        chosen = prefer_shm_format(chosen, ShmFormat::Xbgr8888);
        assert_eq!(chosen, Some(ShmFormat::Xrgb8888));
    }
}
