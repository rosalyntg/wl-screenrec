use std::{
    collections::HashMap,
    ffi::CString,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, bail};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    backend::ObjectId,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{
        wl_output::{self, Mode, Transform, WlOutput},
        wl_registry::WlRegistry,
    },
};
use wayland_protocols::xdg::xdg_output::zv1::client::{
    zxdg_output_manager_v1::ZxdgOutputManagerV1,
    zxdg_output_v1::{self, ZxdgOutputV1},
};

#[derive(Debug, Clone)]
pub struct DisplayInfo {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub logical_width: i32,
    pub logical_height: i32,
    pub pixel_width: i32,
    pub pixel_height: i32,
    pub refresh_hz: f64,
    pub transform_name: String,
    pub is_transformed: bool,
}

impl DisplayInfo {
    pub fn summary(&self) -> String {
        let mut s = format!(
            "{}x{} @ {:.0}Hz (pos {},{}, logical {}x{})",
            self.pixel_width,
            self.pixel_height,
            self.refresh_hz,
            self.x,
            self.y,
            self.logical_width,
            self.logical_height,
        );
        if self.is_transformed {
            s.push_str(&format!(" [{}]", self.transform_name));
        }
        s
    }
}

#[derive(Debug, Clone)]
pub struct AudioSourceInfo {
    pub name: String,
    pub description: String,
    pub is_monitor: bool,
    pub is_default: bool,
    pub is_running: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveAudioApp {
    pub app_name: String,
    pub binary: String,
    pub media_name: String,
    pub node_name: String,
    pub sink_input_ids: Vec<String>,
    pub original_sink: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraDeviceInfo {
    pub path: String,
    pub name: String,
    pub driver: String,
}

#[derive(Debug, Clone, Default)]
pub struct SystemProbe {
    pub desktop_env: String,
    pub is_wayland: bool,
    pub has_wlr_screencopy: bool,
    pub has_ext_image_copy: bool,
    pub has_linux_dmabuf: bool,
    pub displays: Vec<DisplayInfo>,
    pub display_error: Option<String>,
    pub audio_sources: Vec<AudioSourceInfo>,
    pub active_audio_apps: Vec<ActiveAudioApp>,
    pub dri_devices: Vec<String>,
    /// True v4l2loopback / video-output nodes usable with `--ffmpeg-muxer v4l2`.
    pub video_devices: Vec<String>,
    /// True V4L2 video-capture webcams usable for the OBS-style Camera Overlay.
    pub camera_devices: Vec<CameraDeviceInfo>,
    pub has_slurp: bool,
    pub has_ffmpeg: bool,
    pub resolved_binary: Option<PathBuf>,
}

impl SystemProbe {
    pub fn has_capture_protocol(&self) -> bool {
        self.has_wlr_screencopy || self.has_ext_image_copy
    }

    pub fn run(custom_binary: &str) -> Self {
        let desktop_env = detect_desktop_env();
        let env_wayland = std::env::var("WAYLAND_DISPLAY")
            .is_ok_and(|v| !v.trim().is_empty())
            || std::env::var("XDG_SESSION_TYPE")
                .is_ok_and(|v| v.trim().eq_ignore_ascii_case("wayland"));
        let (displays, caps, display_error, is_wayland) = match probe_wayland_environment() {
            Ok((d, caps)) => (d, caps, None, true),
            Err(e) => (Vec::new(), WaylandCaps::default(), Some(e.to_string()), env_wayland),
        };
        let audio_sources = probe_pactl_sources();
        let active_audio_apps = probe_active_audio_apps();
        let dri_devices = probe_dri_devices();
        let (camera_devices, video_devices) = probe_v4l2_devices();
        let has_slurp = which_exists("slurp");
        let has_ffmpeg = which_exists("ffmpeg");
        let resolved_binary = resolve_wl_screenrec_binary(custom_binary);

        Self {
            desktop_env,
            is_wayland,
            has_wlr_screencopy: caps.wlr_screencopy,
            has_ext_image_copy: caps.ext_image_copy,
            has_linux_dmabuf: caps.linux_dmabuf,
            displays,
            display_error,
            audio_sources,
            active_audio_apps,
            dri_devices,
            video_devices,
            camera_devices,
            has_slurp,
            has_ffmpeg,
            resolved_binary,
        }
    }
}

pub fn detect_desktop_env() -> String {
    let xdg = std::env::var("XDG_CURRENT_DESKTOP").ok();
    let sess = std::env::var("DESKTOP_SESSION").ok();
    let has_wl = std::env::var("WAYLAND_DISPLAY").is_ok_and(|v| !v.trim().is_empty());
    let has_x11 = std::env::var("DISPLAY").is_ok_and(|v| !v.trim().is_empty());
    normalize_desktop_env(xdg.as_deref(), sess.as_deref(), has_wl, has_x11)
}

fn normalize_desktop_env(
    xdg_current: Option<&str>,
    desktop_session: Option<&str>,
    has_wayland: bool,
    has_x11: bool,
) -> String {
    if let Some(xdg) = xdg_current {
        let parts: Vec<&str> = xdg
            .split(':')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if !parts.is_empty() {
            const KNOWN: &[&str] = &[
                "GNOME",
                "KDE",
                "COSMIC",
                "Hyprland",
                "sway",
                "SwayFX",
                "niri",
                "labwc",
                "wayfire",
                "river",
                "miracle",
                "XFCE",
                "X-Cinnamon",
                "Budgie",
                "Pantheon",
                "Deepin",
                "MATE",
                "LXQt",
                "Enlightenment",
            ];
            for &known in KNOWN {
                if parts.iter().any(|p| p.eq_ignore_ascii_case(known)) {
                    return known.to_string();
                }
            }
            return parts[0].to_string();
        }
    }
    if let Some(sess) = desktop_session {
        let trimmed = sess.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if has_wayland {
        "Wayland".into()
    } else if has_x11 {
        "X11".into()
    } else {
        "Linux".into()
    }
}

pub fn default_recordings_dir() -> PathBuf {
    dirs::video_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn abbreviate_home(path: &Path) -> String {
    if let Some(home) = dirs::home_dir()
        && let Ok(rel) = path.strip_prefix(&home)
    {
        if rel.as_os_str().is_empty() {
            return "~".into();
        }
        return format!("~/{}", rel.display());
    }
    path.display().to_string()
}

/// Walks up to the nearest existing ancestor if `dir` does not exist yet.
pub fn free_disk_bytes(dir: &Path) -> Option<u64> {
    let mut probe_dir = dir;
    while !probe_dir.exists() {
        probe_dir = probe_dir.parent()?;
    }
    let c_path = CString::new(probe_dir.as_os_str().as_bytes()).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    let ret = unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) };
    if ret == 0 {
        Some((stat.f_bavail as u64).saturating_mul(stat.f_frsize as u64))
    } else {
        None
    }
}

pub fn resolve_wl_screenrec_binary(custom_binary: &str) -> Option<PathBuf> {
    let trimmed = custom_binary.trim();
    if !trimmed.is_empty() {
        let p = PathBuf::from(trimmed);
        if p.exists() {
            return Some(p);
        }
        if let Some(found) = find_in_path(trimmed) {
            return Some(found);
        }
        return None;
    }

    if let Ok(mut exe) = std::env::current_exe() {
        exe.pop();
        let sibling = exe.join("wl-screenrec");
        if sibling.exists() {
            return Some(sibling);
        }
    }

    find_in_path("wl-screenrec")
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn which_exists(name: &str) -> bool {
    find_in_path(name).is_some()
}

pub fn run_slurp() -> Result<(i32, i32, u32, u32)> {
    let output = Command::new("slurp")
        .output()
        .context("Failed to execute slurp (is slurp installed?)")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).to_ascii_lowercase();
        if stderr.contains("layer") || stderr.contains("compositor") || stderr.contains("protocol") {
            bail!(
                "slurp is not supported by this compositor; enter X/Y/W/H coordinates in Settings -> Capture"
            );
        }
        bail!("Region selection cancelled");
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    parse_slurp_geometry(&text)
}

pub fn parse_slurp_geometry(s: &str) -> Result<(i32, i32, u32, u32)> {
    let mut parts = s.split_whitespace();
    let loc = parts.next().context("Missing coordinates from slurp")?;
    let size = parts.next().context("Missing dimensions from slurp")?;
    let mut loc_it = loc.split(',');
    let x: i32 = loc_it.next().context("Missing x")?.parse()?;
    let y: i32 = loc_it.next().context("Missing y")?.parse()?;
    let mut size_it = size.split('x');
    let w: u32 = size_it.next().context("Missing width")?.parse()?;
    let h: u32 = size_it.next().context("Missing height")?.parse()?;
    Ok((x, y, w, h))
}

fn probe_dri_devices() -> Vec<String> {
    let mut devices = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/dev/dri") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("renderD") {
                devices.push(format!("/dev/dri/{name}"));
            }
        }
    }
    devices.sort();
    devices
}

#[repr(C)]
struct V4l2Capability {
    driver: [u8; 16],
    card: [u8; 32],
    bus_info: [u8; 32],
    version: u32,
    capabilities: u32,
    device_caps: u32,
    reserved: [u32; 3],
}

const VIDIOC_QUERYCAP: libc::c_ulong = 0x8068_5600;
const V4L2_CAP_VIDEO_CAPTURE: u32 = 0x0000_0001;
const V4L2_CAP_VIDEO_OUTPUT: u32 = 0x0000_0002;
const V4L2_CAP_DEVICE_CAPS: u32 = 0x8000_0000;

fn c_bytes_to_string(buf: &[u8]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).trim().to_string()
}

fn clean_camera_card_name(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return fallback.to_string();
    }
    // USB UVC devices often repeat their name after ": " (e.g. "HP TrueVision HD Camera: HP Tru")
    if let Some((left, right)) = trimmed.split_once(": ") {
        let l = left.trim();
        let r = right.trim();
        if !l.is_empty() && !r.is_empty() && l.starts_with(r) {
            return l.to_string();
        }
    }
    trimmed.to_string()
}

fn probe_v4l2_devices() -> (Vec<CameraDeviceInfo>, Vec<String>) {
    use std::os::fd::AsRawFd;

    let mut raw_paths = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/dev") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if let Some(num_str) = name.strip_prefix("video")
                && let Ok(num) = num_str.parse::<u32>()
            {
                raw_paths.push((num, format!("/dev/{name}")));
            }
        }
    }
    raw_paths.sort_by_key(|(num, _)| *num);

    let mut cameras = Vec::new();
    let mut loopback_outputs = Vec::new();

    for (_, path) in raw_paths {
        let Ok(file) = std::fs::OpenOptions::new().read(true).open(&path) else {
            continue;
        };
        let mut cap = V4l2Capability {
            driver: [0; 16],
            card: [0; 32],
            bus_info: [0; 32],
            version: 0,
            capabilities: 0,
            device_caps: 0,
            reserved: [0; 3],
        };
        let ret = unsafe { libc::ioctl(file.as_raw_fd(), VIDIOC_QUERYCAP as _, &mut cap) };
        if ret != 0 {
            continue;
        }

        let driver = c_bytes_to_string(&cap.driver);
        let card = c_bytes_to_string(&cap.card);
        let eff_caps = if cap.capabilities & V4L2_CAP_DEVICE_CAPS != 0 {
            cap.device_caps
        } else {
            cap.capabilities
        };

        let is_output = (eff_caps & V4L2_CAP_VIDEO_OUTPUT) != 0
            || driver.to_ascii_lowercase().contains("loopback");
        let is_capture = (eff_caps & V4L2_CAP_VIDEO_CAPTURE) != 0;

        if is_output {
            loopback_outputs.push(path);
        } else if is_capture {
            let name = clean_camera_card_name(&card, &path);
            cameras.push(CameraDeviceInfo { path, name, driver });
        }
    }

    (cameras, loopback_outputs)
}

pub fn probe_active_audio_apps() -> Vec<ActiveAudioApp> {
    let Ok(out) = Command::new("pactl").args(["list", "sink-inputs"]).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_pactl_sink_inputs(&text)
}

pub fn parse_pactl_sink_inputs(text: &str) -> Vec<ActiveAudioApp> {
    let mut grouped: Vec<ActiveAudioApp> = Vec::new();
    let mut cur_id: Option<String> = None;
    let mut cur_sink = String::new();
    let mut cur_app = String::new();
    let mut cur_bin = String::new();
    let mut cur_media = String::new();
    let mut cur_node = String::new();

    let flush = |grouped: &mut Vec<ActiveAudioApp>,
                 id: Option<String>,
                 sink: &mut String,
                 app: &mut String,
                 bin: &mut String,
                 media: &mut String,
                 node: &mut String| {
        let Some(id) = id else { return };
        let app_label = if !app.is_empty() {
            app.clone()
        } else if !bin.is_empty() {
            bin.clone()
        } else if !node.is_empty() {
            node.clone()
        } else {
            format!("App #{id}")
        };
        // Exclude our own loopback and mix streams.
        let lower = app_label.to_ascii_lowercase();
        if lower.contains("wl-screenrec") || lower.contains("wl_screenrec") || lower.contains("loopback") {
            sink.clear();
            app.clear();
            bin.clear();
            media.clear();
            node.clear();
            return;
        }
        if let Some(existing) = grouped
            .iter_mut()
            .find(|g| g.app_name.eq_ignore_ascii_case(&app_label))
        {
            if !existing.sink_input_ids.contains(&id) {
                existing.sink_input_ids.push(id);
            }
            if existing.media_name.is_empty() && !media.is_empty() {
                existing.media_name = media.clone();
            }
            if existing.node_name.is_empty() && !node.is_empty() {
                existing.node_name = node.clone();
            }
        } else {
            grouped.push(ActiveAudioApp {
                app_name: app_label,
                binary: bin.clone(),
                media_name: media.clone(),
                node_name: node.clone(),
                sink_input_ids: vec![id],
                original_sink: sink.clone(),
            });
        }
        sink.clear();
        app.clear();
        bin.clear();
        media.clear();
        node.clear();
    };

    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Sink Input #") {
            flush(
                &mut grouped,
                cur_id.take(),
                &mut cur_sink,
                &mut cur_app,
                &mut cur_bin,
                &mut cur_media,
                &mut cur_node,
            );
            cur_id = Some(rest.trim().to_string());
        } else if let Some(rest) = trimmed.strip_prefix("Sink:") {
            cur_sink = rest.trim().to_string();
        } else if let Some(val) = extract_quoted_prop(trimmed, "application.name =") {
            cur_app = val;
        } else if let Some(val) = extract_quoted_prop(trimmed, "application.process.binary =") {
            cur_bin = val;
        } else if let Some(val) = extract_quoted_prop(trimmed, "media.name =") {
            cur_media = val;
        } else if let Some(val) = extract_quoted_prop(trimmed, "node.name =") {
            cur_node = val;
        }
    }
    flush(
        &mut grouped,
        cur_id.take(),
        &mut cur_sink,
        &mut cur_app,
        &mut cur_bin,
        &mut cur_media,
        &mut cur_node,
    );
    grouped.sort_by_key(|a| a.app_name.to_lowercase());
    grouped
}

fn extract_quoted_prop(line: &str, prefix: &str) -> Option<String> {
    let rest = line.strip_prefix(prefix)?.trim();
    Some(rest.trim_matches('"').to_string())
}

fn pactl_query_default(subcmd: &str, info_prefix: &str) -> Option<String> {
    if let Ok(out) = Command::new("pactl").arg(subcmd).output()
        && out.status.success()
    {
        let val = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !val.is_empty() && !val.starts_with('@') {
            return Some(val);
        }
    }
    let out = Command::new("pactl").arg("info").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix(info_prefix) {
            let val = rest.trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

pub fn preferred_mic_source<'a>(
    sources: &'a [AudioSourceInfo],
    pinned: &str,
) -> Option<&'a AudioSourceInfo> {
    let trimmed = pinned.trim();
    if !trimmed.is_empty()
        && trimmed != "default"
        && let Some(exact) = sources
            .iter()
            .find(|s| !s.is_monitor && s.name == trimmed)
    {
        return Some(exact);
    }
    sources
        .iter()
        .find(|s| !s.is_monitor && s.is_default)
        .or_else(|| sources.iter().find(|s| !s.is_monitor && s.is_running))
        .or_else(|| sources.iter().find(|s| !s.is_monitor))
}

/// Resolves the live microphone source right before recording starts.
/// Returns `(resolved_source_name, fell_back_from_missing_pin)`.
pub fn resolve_live_mic_source(pinned: &str) -> (String, bool) {
    let sources = probe_pactl_sources();
    let trimmed = pinned.trim();
    if !trimmed.is_empty() && trimmed != "default" {
        if let Some(exact) = sources.iter().find(|s| !s.is_monitor && s.name == trimmed) {
            return (exact.name.clone(), false);
        }
        if let Some(best) = preferred_mic_source(&sources, "") {
            return (best.name.clone(), true);
        }
        return ("default".into(), true);
    }
    if let Some(best) = preferred_mic_source(&sources, "") {
        return (best.name.clone(), false);
    }
    ("default".into(), false)
}

pub fn preferred_desktop_monitor<'a>(
    sources: &'a [AudioSourceInfo],
    pinned: &str,
) -> Option<&'a AudioSourceInfo> {
    let trimmed = pinned.trim();
    if !trimmed.is_empty()
        && let Some(exact) = sources
            .iter()
            .find(|s| s.is_monitor && s.name == trimmed)
    {
        return Some(exact);
    }
    sources
        .iter()
        .find(|s| s.is_monitor && s.is_default)
        .or_else(|| sources.iter().find(|s| s.is_monitor && s.is_running))
        .or_else(|| sources.iter().find(|s| s.is_monitor))
}

/// Resolves the live desktop monitor right before recording starts.
/// Returns `(resolved_source_name, fell_back_from_missing_pin)`.
pub fn resolve_live_desktop_monitor(pinned: &str) -> (Option<String>, bool) {
    let sources = probe_pactl_sources();
    let trimmed = pinned.trim();
    if !trimmed.is_empty()
        && let Some(exact) = sources.iter().find(|s| s.is_monitor && s.name == trimmed)
    {
        return (Some(exact.name.clone()), false);
    }
    if let Some(best) = preferred_desktop_monitor(&sources, "") {
        return (Some(best.name.clone()), !trimmed.is_empty());
    }
    if let Some(sink) = pactl_query_default("get-default-sink", "Default Sink:") {
        return (Some(format!("{sink}.monitor")), !trimmed.is_empty());
    }
    (None, !trimmed.is_empty())
}

pub fn probe_pactl_sources() -> Vec<AudioSourceInfo> {
    let Ok(out) = Command::new("pactl").args(["list", "sources"]).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let default_sink = pactl_query_default("get-default-sink", "Default Sink:");
    let default_source = pactl_query_default("get-default-source", "Default Source:");
    parse_pactl_sources(&text, default_sink.as_deref(), default_source.as_deref())
}

fn parse_pactl_sources(
    text: &str,
    default_sink: Option<&str>,
    default_source: Option<&str>,
) -> Vec<AudioSourceInfo> {
    let default_monitor = default_sink.map(|s| format!("{s}.monitor"));
    let mut sources = Vec::new();
    let mut current_name: Option<String> = None;
    let mut current_desc: Option<String> = None;
    let mut current_running = false;

    let push_entry = |sources: &mut Vec<AudioSourceInfo>,
                      name: Option<String>,
                      desc: Option<String>,
                      is_running: bool| {
        let Some(name) = name else {
            return;
        };
        if name.starts_with("wl_screenrec_mix") {
            return;
        }
        let desc = desc.unwrap_or_else(|| name.clone());
        let is_monitor = name.ends_with(".monitor");
        let is_default = if is_monitor {
            default_monitor.as_deref() == Some(name.as_str())
        } else {
            default_source == Some(name.as_str())
        };
        sources.push(AudioSourceInfo {
            name,
            description: desc,
            is_monitor,
            is_default,
            is_running,
        });
    };

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Source #") {
            push_entry(
                &mut sources,
                current_name.take(),
                current_desc.take(),
                current_running,
            );
            current_running = false;
        } else if let Some(rest) = trimmed.strip_prefix("State:") {
            current_running = rest.trim().eq_ignore_ascii_case("RUNNING");
        } else if let Some(rest) = trimmed.strip_prefix("Name:") {
            current_name = Some(rest.trim().to_string());
        } else if let Some(rest) = trimmed.strip_prefix("Description:") {
            current_desc = Some(rest.trim().to_string());
        }
    }
    push_entry(
        &mut sources,
        current_name.take(),
        current_desc.take(),
        current_running,
    );

    sources.sort_by(|a, b| {
        b.is_monitor
            .cmp(&a.is_monitor)
            .then_with(|| b.is_default.cmp(&a.is_default))
            .then_with(|| b.is_running.cmp(&a.is_running))
    });
    sources
}

#[derive(Debug, Clone, Copy, Default)]
struct WaylandCaps {
    wlr_screencopy: bool,
    ext_image_copy: bool,
    linux_dmabuf: bool,
}

#[derive(Default)]
struct PartialDisplay {
    name: Option<String>,
    wl_name: Option<String>,
    loc: Option<(i32, i32)>,
    logical_size: Option<(i32, i32)>,
    pixel_size: Option<(i32, i32)>,
    refresh_mhz: Option<i32>,
    transform: Option<Transform>,
}

struct WaylandProbeState {
    outputs: HashMap<ObjectId, PartialDisplay>,
}

impl Dispatch<WlRegistry, GlobalListContents> for WaylandProbeState {
    fn event(
        _state: &mut Self,
        _proxy: &WlRegistry,
        _event: <WlRegistry as Proxy>::Event,
        _data: &GlobalListContents,
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlRegistry, ()> for WaylandProbeState {
    fn event(
        _state: &mut Self,
        _proxy: &WlRegistry,
        _event: <WlRegistry as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZxdgOutputManagerV1, ()> for WaylandProbeState {
    fn event(
        _state: &mut Self,
        _proxy: &ZxdgOutputManagerV1,
        _event: <ZxdgOutputManagerV1 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlOutput, ()> for WaylandProbeState {
    fn event(
        state: &mut Self,
        proxy: &WlOutput,
        event: <WlOutput as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
        let entry = state.outputs.entry(proxy.id()).or_default();
        match event {
            wl_output::Event::Mode {
                flags: WEnum::Value(flags),
                width,
                height,
                refresh,
            } if flags.contains(Mode::Current) => {
                entry.pixel_size = Some((width, height));
                entry.refresh_mhz = Some(refresh);
            }
            wl_output::Event::Geometry {
                transform: WEnum::Value(t),
                ..
            } => {
                entry.transform = Some(t);
            }
            wl_output::Event::Name { name } => {
                entry.wl_name = Some(name);
            }
            _ => {}
        }
    }
}

impl Dispatch<ZxdgOutputV1, ObjectId> for WaylandProbeState {
    fn event(
        state: &mut Self,
        _proxy: &ZxdgOutputV1,
        event: <ZxdgOutputV1 as Proxy>::Event,
        out_id: &ObjectId,
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
        let entry = state.outputs.entry(out_id.clone()).or_default();
        match event {
            zxdg_output_v1::Event::Name { name } => entry.name = Some(name),
            zxdg_output_v1::Event::LogicalPosition { x, y } => entry.loc = Some((x, y)),
            zxdg_output_v1::Event::LogicalSize { width, height } => {
                entry.logical_size = Some((width, height));
            }
            _ => {}
        }
    }
}

fn transform_label(t: Transform) -> (&'static str, bool) {
    match t {
        Transform::Normal => ("Normal", false),
        Transform::_90 => ("90 deg", true),
        Transform::_180 => ("180 deg", true),
        Transform::_270 => ("270 deg", true),
        Transform::Flipped => ("Flipped", true),
        Transform::Flipped90 => ("Flipped 90", true),
        Transform::Flipped180 => ("Flipped 180", true),
        Transform::Flipped270 => ("Flipped 270", true),
        _ => ("Unknown", true),
    }
}

fn probe_wayland_environment() -> Result<(Vec<DisplayInfo>, WaylandCaps)> {
    let conn = Connection::connect_to_env()
        .context("Cannot connect to Wayland compositor (WAYLAND_DISPLAY not set)")?;
    let (gm, mut queue) =
        registry_queue_init::<WaylandProbeState>(&conn).context("Failed to init Wayland registry")?;
    let qh = queue.handle();

    let globals = gm.contents().clone_list();
    let mut caps = WaylandCaps::default();
    let mut has_ext_source = false;
    let mut has_ext_copy = false;
    for g in &globals {
        match g.interface.as_str() {
            "zwlr_screencopy_manager_v1" => caps.wlr_screencopy = true,
            "ext_image_copy_capture_manager_v1" => has_ext_copy = true,
            "ext_output_image_capture_source_manager_v1" => has_ext_source = true,
            "zwp_linux_dmabuf_v1" => caps.linux_dmabuf = true,
            _ => {}
        }
    }
    caps.ext_image_copy = has_ext_copy && has_ext_source;

    let xdg_mgr: Option<ZxdgOutputManagerV1> = gm
        .bind(&qh, 1..=ZxdgOutputManagerV1::interface().version, ())
        .ok();

    let registry = conn.display().get_registry(&qh, ());
    let mut state = WaylandProbeState {
        outputs: HashMap::new(),
    };

    let mut bound_outputs = Vec::new();
    let mut bound_xdg = Vec::new();
    for g in globals {
        if g.interface == WlOutput::interface().name {
            let ver = g.version.min(WlOutput::interface().version);
            let output: WlOutput = registry.bind(g.name, ver, &qh, ());
            let id = output.id();
            if let Some(ref mgr) = xdg_mgr {
                let xdg = mgr.get_xdg_output(&output, &qh, id.clone());
                bound_xdg.push(xdg);
            }
            state.outputs.insert(id, PartialDisplay::default());
            bound_outputs.push(output);
        }
    }

    queue.roundtrip(&mut state)?;
    queue.roundtrip(&mut state)?;

    let mut displays = Vec::new();
    for (idx, partial) in state.outputs.into_values().enumerate() {
        if let Some((pw, ph)) = partial.pixel_size {
            let name = partial
                .name
                .or(partial.wl_name)
                .unwrap_or_else(|| format!("Output-{}", idx + 1));
            let (x, y) = partial.loc.unwrap_or((0, 0));
            let (lw, lh) = partial.logical_size.unwrap_or((pw, ph));
            let refresh_hz = partial
                .refresh_mhz
                .filter(|&r| r > 0)
                .map(|r| f64::from(r) / 1000.0)
                .unwrap_or(60.0);
            let (t_name, is_transformed) =
                transform_label(partial.transform.unwrap_or(Transform::Normal));
            displays.push(DisplayInfo {
                name,
                x,
                y,
                logical_width: lw.max(1),
                logical_height: lh.max(1),
                pixel_width: pw,
                pixel_height: ph,
                refresh_hz,
                transform_name: t_name.into(),
                is_transformed,
            });
        }
    }

    displays.sort_by(|a, b| a.x.cmp(&b.x).then(a.name.cmp(&b.name)));
    Ok((displays, caps))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_camera_name_deduplicates_uvc_suffix() {
        assert_eq!(
            clean_camera_card_name("HP TrueVision HD Camera: HP Tru", "/dev/video0"),
            "HP TrueVision HD Camera"
        );
        assert_eq!(
            clean_camera_card_name("Logitech C920", "/dev/video0"),
            "Logitech C920"
        );
        assert_eq!(clean_camera_card_name("   ", "/dev/video0"), "/dev/video0");
    }

    #[test]
    fn parse_pactl_sink_inputs_groups_apps_and_skips_loopback() {
        let sample = r#"
Sink Input #42
	Sink: 51
	Properties:
		media.name = "Lofi Beats"
		application.name = "Firefox"
		application.process.binary = "firefox"
		node.name = "Firefox"

Sink Input #43
	Sink: 51
	Properties:
		media.name = "Notification"
		application.name = "Firefox"
		application.process.binary = "firefox"

Sink Input #44
	Sink: 51
	Properties:
		media.name = "Music"
		application.name = "Spotify"
		application.process.binary = "spotify"
		node.name = "spotify"

Sink Input #45
	Sink: 51
	Properties:
		application.name = "wl-screenrec-mix loopback"
"#;
        let apps = parse_pactl_sink_inputs(sample);
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].app_name, "Firefox");
        assert_eq!(apps[0].sink_input_ids, vec!["42", "43"]);
        assert_eq!(apps[1].app_name, "Spotify");
        assert_eq!(apps[1].node_name, "spotify");
    }

    #[test]
    fn normalize_desktop_env_handles_ubuntu_kde_cosmic_and_fallbacks() {
        assert_eq!(normalize_desktop_env(Some("ubuntu:GNOME"), None, true, true), "GNOME");
        assert_eq!(normalize_desktop_env(Some("KDE"), None, true, false), "KDE");
        assert_eq!(normalize_desktop_env(Some("COSMIC"), None, true, false), "COSMIC");
        assert_eq!(normalize_desktop_env(Some("Hyprland"), None, true, false), "Hyprland");
        assert_eq!(normalize_desktop_env(Some(""), Some("sway"), true, false), "sway");
        assert_eq!(normalize_desktop_env(None, None, false, true), "X11");
    }

    #[test]
    fn parse_pactl_sources_prioritizes_active_default_sink_monitor() {
        let sample = r#"
Source #51
	State: SUSPENDED
	Name: alsa_output.pci-0000_03_00.6.HiFi__Speaker__sink.monitor
	Description: Monitor of Ryzen HD Audio Controller Speaker

Source #77
	State: RUNNING
	Name: bluez_output.AA_BB_CC.a2dp-sink.monitor
	Description: Monitor of Rockerz 512 ANC

Source #88
	State: IDLE
	Name: wl_screenrec_mix.monitor
	Description: Monitor of wl-screenrec-mix
"#;
        let sources = parse_pactl_sources(
            sample,
            Some("bluez_output.AA_BB_CC.a2dp-sink"),
            None,
        );
        assert_eq!(sources.len(), 2);
        assert_eq!(sources[0].name, "bluez_output.AA_BB_CC.a2dp-sink.monitor");
        assert!(sources[0].is_default);
        assert!(sources[0].is_running);

        // Auto picks the active default Bluetooth sink instead of the first ALSA speaker.
        assert_eq!(
            preferred_desktop_monitor(&sources, "").map(|s| s.name.as_str()),
            Some("bluez_output.AA_BB_CC.a2dp-sink.monitor")
        );
        // Explicit pin is honored when present.
        assert_eq!(
            preferred_desktop_monitor(
                &sources,
                "alsa_output.pci-0000_03_00.6.HiFi__Speaker__sink.monitor"
            )
            .map(|s| s.name.as_str()),
            Some("alsa_output.pci-0000_03_00.6.HiFi__Speaker__sink.monitor")
        );
        // Disconnected pinned device falls back cleanly to active default sink.
        assert_eq!(
            preferred_desktop_monitor(&sources, "bluez_output.OLD.a2dp-sink.monitor")
                .map(|s| s.name.as_str()),
            Some("bluez_output.AA_BB_CC.a2dp-sink.monitor")
        );
    }

    #[test]
    fn preferred_mic_source_picks_default_and_falls_back_on_disconnect() {
        let sample = r#"
Source #10
	State: IDLE
	Name: alsa_input.pci-0000_03_00.6.HiFi__Mic1__source
	Description: Internal Mic

Source #11
	State: RUNNING
	Name: alsa_input.usb-Blue_Yeti.analog-stereo
	Description: Blue Yeti USB Mic
"#;
        let sources = parse_pactl_sources(
            sample,
            None,
            Some("alsa_input.usb-Blue_Yeti.analog-stereo"),
        );
        assert_eq!(
            preferred_mic_source(&sources, "default").map(|s| s.name.as_str()),
            Some("alsa_input.usb-Blue_Yeti.analog-stereo")
        );
        assert_eq!(
            preferred_mic_source(&sources, "alsa_input.usb-Unplugged.analog-stereo")
                .map(|s| s.name.as_str()),
            Some("alsa_input.usb-Blue_Yeti.analog-stereo")
        );
    }
}
