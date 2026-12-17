use std::{
    collections::HashMap,
    path::PathBuf,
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
}

#[derive(Debug, Clone, Default)]
pub struct SystemProbe {
    pub displays: Vec<DisplayInfo>,
    pub display_error: Option<String>,
    pub audio_sources: Vec<AudioSourceInfo>,
    pub dri_devices: Vec<String>,
    pub video_devices: Vec<String>,
    pub has_slurp: bool,
    pub resolved_binary: Option<PathBuf>,
}

impl SystemProbe {
    pub fn run(custom_binary: &str) -> Self {
        let (displays, display_error) = match probe_wayland_displays() {
            Ok(d) => (d, None),
            Err(e) => (Vec::new(), Some(e.to_string())),
        };
        let audio_sources = probe_pactl_sources();
        let dri_devices = probe_dri_devices();
        let video_devices = probe_video_devices();
        let has_slurp = which_exists("slurp");
        let resolved_binary = resolve_wl_screenrec_binary(custom_binary);

        Self {
            displays,
            display_error,
            audio_sources,
            dri_devices,
            video_devices,
            has_slurp,
            resolved_binary,
        }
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

    // 1. Sibling binary in target/ directory (same dir as current exe)
    if let Ok(mut exe) = std::env::current_exe() {
        exe.pop();
        let sibling = exe.join("wl-screenrec");
        if sibling.exists() {
            return Some(sibling);
        }
    }

    // 2. PATH lookup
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

fn probe_video_devices() -> Vec<String> {
    let mut devices = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/dev") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("video") {
                devices.push(format!("/dev/{name}"));
            }
        }
    }
    devices.sort();
    devices
}

fn probe_pactl_sources() -> Vec<AudioSourceInfo> {
    let Ok(out) = Command::new("pactl").args(["list", "sources"]).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut sources = Vec::new();
    let mut current_name: Option<String> = None;
    let mut current_desc: Option<String> = None;

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Source #") {
            if let Some(name) = current_name.take() {
                let desc = current_desc.take().unwrap_or_else(|| name.clone());
                let is_monitor = name.ends_with(".monitor");
                sources.push(AudioSourceInfo {
                    name,
                    description: desc,
                    is_monitor,
                });
            }
        } else if let Some(rest) = trimmed.strip_prefix("Name:") {
            current_name = Some(rest.trim().to_string());
        } else if let Some(rest) = trimmed.strip_prefix("Description:") {
            current_desc = Some(rest.trim().to_string());
        }
    }
    if let Some(name) = current_name.take() {
        let desc = current_desc.take().unwrap_or_else(|| name.clone());
        let is_monitor = name.ends_with(".monitor");
        sources.push(AudioSourceInfo {
            name,
            description: desc,
            is_monitor,
        });
    }
    sources
}

#[derive(Default)]
struct PartialDisplay {
    name: Option<String>,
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

pub fn probe_wayland_displays() -> Result<Vec<DisplayInfo>> {
    let conn = Connection::connect_to_env()
        .context("Cannot connect to Wayland compositor (WAYLAND_DISPLAY not set)")?;
    let (gm, mut queue) =
        registry_queue_init::<WaylandProbeState>(&conn).context("Failed to init Wayland registry")?;
    let qh = queue.handle();

    let xdg_mgr: ZxdgOutputManagerV1 = gm
        .bind(&qh, 1..=ZxdgOutputManagerV1::interface().version, ())
        .context("Compositor does not expose zxdg_output_manager_v1")?;

    let registry = conn.display().get_registry(&qh, ());
    let mut state = WaylandProbeState {
        outputs: HashMap::new(),
    };

    let mut bound_outputs = Vec::new();
    let mut bound_xdg = Vec::new();
    for g in gm.contents().clone_list() {
        if g.interface == WlOutput::interface().name {
            let ver = g.version.min(WlOutput::interface().version);
            let output: WlOutput = registry.bind(g.name, ver, &qh, ());
            let id = output.id();
            let xdg = xdg_mgr.get_xdg_output(&output, &qh, id.clone());
            state.outputs.insert(id, PartialDisplay::default());
            bound_outputs.push(output);
            bound_xdg.push(xdg);
        }
    }

    queue.roundtrip(&mut state)?;
    queue.roundtrip(&mut state)?;

    let mut displays = Vec::new();
    for partial in state.outputs.into_values() {
        if let (
            Some(name),
            Some((x, y)),
            Some((lw, lh)),
            Some((pw, ph)),
            Some(refresh_mhz),
        ) = (
            partial.name,
            partial.loc,
            partial.logical_size,
            partial.pixel_size,
            partial.refresh_mhz,
        ) {
            let (t_name, is_transformed) =
                transform_label(partial.transform.unwrap_or(Transform::Normal));
            displays.push(DisplayInfo {
                name,
                x,
                y,
                logical_width: lw,
                logical_height: lh,
                pixel_width: pw,
                pixel_height: ph,
                refresh_hz: f64::from(refresh_mhz) / 1000.0,
                transform_name: t_name.into(),
                is_transformed,
            });
        }
    }

    displays.sort_by(|a, b| a.x.cmp(&b.x).then(a.name.cmp(&b.name)));
    Ok(displays)
}
