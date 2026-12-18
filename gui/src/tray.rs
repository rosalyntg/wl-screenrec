use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use zbus::{
    blocking::Connection,
    interface,
    object_server::SignalEmitter,
    zvariant::{OwnedObjectPath, OwnedValue, Value},
};

use crate::{APP_LOGO_128_PNG, AppCommand, process::RecordingState};

const WATCHER_SERVICE: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const WATCHER_IFACE: &str = "org.kde.StatusNotifierWatcher";
const ITEM_PATH: &str = "/StatusNotifierItem";
const MENU_PATH: &str = "/MenuBar";

const ID_STATUS: i32 = 1;
const ID_SEP_1: i32 = 2;
const ID_TOGGLE_WINDOW: i32 = 3;
const ID_SEP_2: i32 = 4;
const ID_START_RECORD: i32 = 10;
const ID_START_REPLAY: i32 = 11;
const ID_START_VCAM: i32 = 12;
const ID_CANCEL_COUNTDOWN: i32 = 13;
const ID_SAVE_REPLAY: i32 = 14;
const ID_STOP_ACTIVE: i32 = 15;
const ID_BUSY_STATUS: i32 = 16;
const ID_SEP_3: i32 = 20;
const ID_OPEN_FOLDER: i32 = 21;
const ID_SEP_4: i32 = 22;
const ID_QUIT: i32 = 30;

type IconPixmap = (i32, i32, Vec<u8>);
type ToolTip = (String, Vec<IconPixmap>, String, String);
type MenuLayoutNode = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);
type MenuLayout = (u32, MenuLayoutNode);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraySnapshot {
    pub window_visible: bool,
    pub state: RecordingState,
    pub is_vcam: bool,
    pub has_vcam_device: bool,
    pub countdown_remaining: Option<u8>,
    pub elapsed_secs: u64,
    pub replay_mode_enabled: bool,
}

impl Default for TraySnapshot {
    fn default() -> Self {
        Self {
            window_visible: true,
            state: RecordingState::Idle,
            is_vcam: false,
            has_vcam_device: false,
            countdown_remaining: None,
            elapsed_secs: 0,
            replay_mode_enabled: false,
        }
    }
}

impl TraySnapshot {
    pub fn is_active_capture(&self) -> bool {
        self.countdown_remaining.is_some() || self.state != RecordingState::Idle
    }

    pub fn status_line(&self) -> String {
        if let Some(cd) = self.countdown_remaining {
            return format!("WL ScreenRec - Starting in {cd}s");
        }
        match self.state {
            RecordingState::Idle => "WL ScreenRec - Idle".into(),
            RecordingState::Recording if self.is_vcam => {
                format!("WL ScreenRec - Virtual Camera ({})", fmt_mmss(self.elapsed_secs))
            }
            RecordingState::Recording => {
                format!("WL ScreenRec - Recording ({})", fmt_mmss(self.elapsed_secs))
            }
            RecordingState::BufferingHistory => {
                format!("WL ScreenRec - Replay Buffer ({})", fmt_mmss(self.elapsed_secs))
            }
            RecordingState::Stopping => "WL ScreenRec - Finalizing...".into(),
            RecordingState::Compositing => "WL ScreenRec - Compositing camera...".into(),
        }
    }
}

fn fmt_mmss(secs: u64) -> String {
    let mins = secs / 60;
    let rem = secs % 60;
    format!("{mins:02}:{rem:02}")
}

#[derive(Clone)]
struct MenuSpec {
    id: i32,
    label: String,
    enabled: bool,
    separator: bool,
}

fn owned_str(s: impl Into<String>) -> OwnedValue {
    OwnedValue::try_from(Value::from(s.into())).expect("string converts to OwnedValue")
}

impl MenuSpec {
    fn item(id: i32, label: impl Into<String>, enabled: bool) -> Self {
        Self {
            id,
            label: label.into(),
            enabled,
            separator: false,
        }
    }

    fn sep(id: i32) -> Self {
        Self {
            id,
            label: String::new(),
            enabled: true,
            separator: true,
        }
    }

    fn to_props(&self) -> HashMap<String, OwnedValue> {
        let mut map = HashMap::new();
        if self.separator {
            let _ = map.insert("type".into(), owned_str("separator"));
            let _ = map.insert("visible".into(), OwnedValue::from(true));
        } else {
            let _ = map.insert("label".into(), owned_str(self.label.clone()));
            let _ = map.insert("enabled".into(), OwnedValue::from(self.enabled));
            let _ = map.insert("visible".into(), OwnedValue::from(true));
        }
        map
    }

    fn to_dbus_child(&self) -> OwnedValue {
        let props: HashMap<String, Value<'static>> = if self.separator {
            [
                ("type".to_string(), Value::from("separator")),
                ("visible".to_string(), Value::from(true)),
            ]
            .into_iter()
            .collect()
        } else {
            [
                ("label".to_string(), Value::from(self.label.clone())),
                ("enabled".to_string(), Value::from(self.enabled)),
                ("visible".to_string(), Value::from(true)),
            ]
            .into_iter()
            .collect()
        };
        let empty_children: Vec<Value<'static>> = Vec::new();
        let node = (self.id, props, empty_children);
        OwnedValue::try_from(Value::from(node)).expect("dbusmenu child layout must encode")
    }
}

fn build_menu_specs(snap: &TraySnapshot) -> Vec<MenuSpec> {
    let mut items = vec![
        MenuSpec::item(ID_STATUS, snap.status_line(), false),
        MenuSpec::sep(ID_SEP_1),
        MenuSpec::item(
            ID_TOGGLE_WINDOW,
            if snap.window_visible {
                "Hide to Tray"
            } else {
                "Show WL ScreenRec"
            },
            true,
        ),
        MenuSpec::sep(ID_SEP_2),
    ];

    if let Some(cd) = snap.countdown_remaining {
        items.push(MenuSpec::item(
            ID_CANCEL_COUNTDOWN,
            format!("Cancel Countdown ({cd}s)"),
            true,
        ));
    } else {
        match snap.state {
            RecordingState::Idle => {
                items.push(MenuSpec::item(ID_START_RECORD, "Start Recording", true));
                items.push(MenuSpec::item(ID_START_REPLAY, "Start Replay Buffer", true));
                if snap.has_vcam_device {
                    items.push(MenuSpec::item(ID_START_VCAM, "Start Virtual Camera", true));
                }
            }
            RecordingState::Recording => {
                let stop_label = if snap.is_vcam {
                    "Stop Virtual Camera"
                } else {
                    "Stop Recording"
                };
                items.push(MenuSpec::item(ID_STOP_ACTIVE, stop_label, true));
            }
            RecordingState::BufferingHistory => {
                items.push(MenuSpec::item(ID_SAVE_REPLAY, "Save Instant Replay", true));
                items.push(MenuSpec::item(ID_STOP_ACTIVE, "Stop Replay Buffer", true));
            }
            RecordingState::Stopping => {
                items.push(MenuSpec::item(
                    ID_BUSY_STATUS,
                    "Finalizing recording...",
                    false,
                ));
            }
            RecordingState::Compositing => {
                items.push(MenuSpec::item(
                    ID_BUSY_STATUS,
                    "Compositing camera overlay...",
                    false,
                ));
            }
        }
    }

    items.push(MenuSpec::sep(ID_SEP_3));
    items.push(MenuSpec::item(ID_OPEN_FOLDER, "Open Recordings Folder", true));
    items.push(MenuSpec::sep(ID_SEP_4));
    items.push(MenuSpec::item(ID_QUIT, "Quit WL ScreenRec", true));
    items
}

fn command_for_menu_id(id: i32, snap: &TraySnapshot) -> Option<AppCommand> {
    match id {
        ID_TOGGLE_WINDOW => Some(if snap.window_visible {
            AppCommand::HideWindow
        } else {
            AppCommand::ShowWindow
        }),
        ID_START_RECORD => Some(AppCommand::ToggleRecord),
        ID_START_REPLAY => Some(AppCommand::StartReplay),
        ID_START_VCAM => Some(AppCommand::StartVirtualCam),
        ID_CANCEL_COUNTDOWN | ID_STOP_ACTIVE => Some(AppCommand::StopRecording),
        ID_SAVE_REPLAY => Some(AppCommand::SaveReplay),
        ID_OPEN_FOLDER => Some(AppCommand::OpenFolder),
        ID_QUIT => Some(AppCommand::Quit),
        _ => None,
    }
}

struct TrayShared {
    snapshot: Mutex<TraySnapshot>,
    revision: AtomicU32,
    cmd_tx: mpsc::Sender<AppCommand>,
    idle_pixmaps: Vec<IconPixmap>,
    active_pixmaps: Vec<IconPixmap>,
}

struct StatusNotifierItem {
    shared: Arc<TrayShared>,
}

#[interface(name = "org.kde.StatusNotifierItem")]
impl StatusNotifierItem {
    #[zbus(property)]
    fn category(&self) -> &'static str {
        "ApplicationStatus"
    }

    #[zbus(property)]
    fn id(&self) -> &'static str {
        "wl-screenrec-gui"
    }

    #[zbus(property)]
    fn title(&self) -> &'static str {
        "WL ScreenRec"
    }

    #[zbus(property)]
    fn status(&self) -> &'static str {
        "Active"
    }

    #[zbus(property)]
    fn window_id(&self) -> u32 {
        0
    }

    #[zbus(property)]
    fn icon_name(&self) -> &'static str {
        ""
    }

    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<IconPixmap> {
        let active = self
            .shared
            .snapshot
            .lock()
            .map(|s| s.is_active_capture())
            .unwrap_or(false);
        if active {
            self.shared.active_pixmaps.clone()
        } else {
            self.shared.idle_pixmaps.clone()
        }
    }

    #[zbus(property)]
    fn overlay_icon_name(&self) -> &'static str {
        ""
    }

    #[zbus(property)]
    fn overlay_icon_pixmap(&self) -> Vec<IconPixmap> {
        Vec::new()
    }

    #[zbus(property)]
    fn attention_icon_name(&self) -> &'static str {
        ""
    }

    #[zbus(property)]
    fn attention_icon_pixmap(&self) -> Vec<IconPixmap> {
        Vec::new()
    }

    #[zbus(property)]
    fn icon_theme_path(&self) -> &'static str {
        ""
    }

    #[zbus(property)]
    fn menu(&self) -> OwnedObjectPath {
        OwnedObjectPath::try_from(MENU_PATH).expect("valid dbusmenu path")
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn tool_tip(&self) -> ToolTip {
        let subtitle = self
            .shared
            .snapshot
            .lock()
            .map(|s| s.status_line())
            .unwrap_or_else(|_| "WL ScreenRec".into());
        (String::new(), Vec::new(), "WL ScreenRec".into(), subtitle)
    }

    fn activate(&self, _x: i32, _y: i32) {
        let _ = self.shared.cmd_tx.send(AppCommand::ToggleWindow);
    }

    fn secondary_activate(&self, _x: i32, _y: i32) {
        let _ = self.shared.cmd_tx.send(AppCommand::ToggleRecord);
    }

    fn context_menu(&self, _x: i32, _y: i32) {}

    fn scroll(&self, _delta: i32, _orientation: &str) {}

    #[zbus(signal)]
    async fn new_icon(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn new_tool_tip(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn new_status(emitter: &SignalEmitter<'_>, status: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn new_title(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

struct DBusMenu {
    shared: Arc<TrayShared>,
}

#[interface(name = "com.canonical.dbusmenu")]
impl DBusMenu {
    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }

    #[zbus(property)]
    fn text_direction(&self) -> &'static str {
        "ltr"
    }

    #[zbus(property)]
    fn status(&self) -> &'static str {
        "normal"
    }

    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_layout(
        &self,
        parent_id: i32,
        _recursion_depth: i32,
        _property_names: Vec<String>,
    ) -> MenuLayout {
        let rev = self.shared.revision.load(Ordering::Relaxed);
        let snap = self
            .shared
            .snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();
        let specs = build_menu_specs(&snap);

        if parent_id == 0 {
            let mut root_props = HashMap::new();
            let _ = root_props.insert("children-display".into(), owned_str("submenu"));
            let children = specs.iter().map(MenuSpec::to_dbus_child).collect();
            return (rev, (0, root_props, children));
        }

        if let Some(found) = specs.iter().find(|s| s.id == parent_id) {
            return (rev, (found.id, found.to_props(), Vec::new()));
        }

        (rev, (parent_id, HashMap::new(), Vec::new()))
    }

    fn get_group_properties(
        &self,
        ids: Vec<i32>,
        _property_names: Vec<String>,
    ) -> Vec<(i32, HashMap<String, OwnedValue>)> {
        let snap = self
            .shared
            .snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();
        let specs = build_menu_specs(&snap);
        specs
            .into_iter()
            .filter(|s| ids.is_empty() || ids.contains(&s.id))
            .map(|s| (s.id, s.to_props()))
            .collect()
    }

    fn get_property(&self, id: i32, name: String) -> zbus::fdo::Result<OwnedValue> {
        let snap = self
            .shared
            .snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();
        let specs = build_menu_specs(&snap);
        if let Some(found) = specs.into_iter().find(|s| s.id == id)
            && let Some(val) = found.to_props().remove(&name)
        {
            return Ok(val);
        }
        Err(zbus::fdo::Error::Failed("property not found".into()))
    }

    fn event(&self, id: i32, event_id: String, _data: OwnedValue, _timestamp: u32) {
        if event_id != "clicked" {
            return;
        }
        let snap = self
            .shared
            .snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();
        if let Some(cmd) = command_for_menu_id(id, &snap) {
            let _ = self.shared.cmd_tx.send(cmd);
        }
    }

    fn event_group(&self, events: Vec<(i32, String, OwnedValue, u32)>) -> Vec<i32> {
        for (id, event_id, data, ts) in events {
            self.event(id, event_id, data, ts);
        }
        Vec::new()
    }

    fn about_to_show(&self, _id: i32) -> bool {
        false
    }

    fn about_to_show_group(&self, _ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        (Vec::new(), Vec::new())
    }

    #[zbus(signal)]
    async fn layout_updated(
        emitter: &SignalEmitter<'_>,
        revision: u32,
        parent: i32,
    ) -> zbus::Result<()>;
}

enum TrayControl {
    Update(TraySnapshot),
    Shutdown,
}

pub struct TrayHandle {
    ctrl_tx: mpsc::Sender<TrayControl>,
    last_sent: Mutex<Option<TraySnapshot>>,
    shutdown: Arc<AtomicBool>,
    registered: Arc<AtomicBool>,
}

impl TrayHandle {
    pub fn start(cmd_tx: mpsc::Sender<AppCommand>) -> Self {
        let (ctrl_tx, ctrl_rx) = mpsc::channel::<TrayControl>();
        let shutdown = Arc::new(AtomicBool::new(false));
        let registered = Arc::new(AtomicBool::new(false));
        let shutdown_bg = Arc::clone(&shutdown);
        let registered_bg = Arc::clone(&registered);

        let _ = thread::Builder::new()
            .name("wlsr-tray".into())
            .spawn(move || {
                run_tray_service(cmd_tx, ctrl_rx, shutdown_bg, registered_bg);
            });

        Self {
            ctrl_tx,
            last_sent: Mutex::new(None),
            shutdown,
            registered,
        }
    }

    pub fn is_registered(&self) -> bool {
        self.registered.load(Ordering::Relaxed)
    }

    pub fn update(&self, snap: TraySnapshot) {
        if let Ok(mut guard) = self.last_sent.lock() {
            if guard.as_ref() == Some(&snap) {
                return;
            }
            *guard = Some(snap.clone());
        }
        let _ = self.ctrl_tx.send(TrayControl::Update(snap));
    }

    pub fn shutdown(&self) {
        self.shutdown.store(true, Ordering::Relaxed);
        let _ = self.ctrl_tx.send(TrayControl::Shutdown);
    }
}

impl Drop for TrayHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn register_with_watcher(conn: &Connection, service_name: &str, has_well_known: bool) -> bool {
    // Try well-known service name first (KDE, XFCE, LXQt, snixembed, Ayatana), then unique bus
    // name and object path so every StatusNotifierWatcher implementation accepts registration.
    let mut candidates: Vec<&str> = Vec::with_capacity(3);
    if has_well_known {
        candidates.push(service_name);
    }
    if let Some(unique) = conn.unique_name() {
        candidates.push(unique.as_str());
    }
    candidates.push(ITEM_PATH);

    for target in candidates {
        if conn
            .call_method(
                Some(WATCHER_SERVICE),
                WATCHER_PATH,
                Some(WATCHER_IFACE),
                "RegisterStatusNotifierItem",
                &(target,),
            )
            .is_ok()
        {
            return true;
        }
    }
    false
}

fn watcher_owner(conn: &Connection) -> Option<String> {
    conn.call_method(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        Some("org.freedesktop.DBus"),
        "GetNameOwner",
        &(WATCHER_SERVICE,),
    )
    .ok()
    .and_then(|msg| msg.body().deserialize::<String>().ok())
}

fn run_tray_service(
    cmd_tx: mpsc::Sender<AppCommand>,
    ctrl_rx: mpsc::Receiver<TrayControl>,
    shutdown: Arc<AtomicBool>,
    registered: Arc<AtomicBool>,
) {
    let Ok(conn) = Connection::session() else {
        registered.store(false, Ordering::Relaxed);
        return;
    };

    let (idle_pixmaps, active_pixmaps) = build_tray_pixmaps();
    let shared = Arc::new(TrayShared {
        snapshot: Mutex::new(TraySnapshot::default()),
        revision: AtomicU32::new(1),
        cmd_tx,
        idle_pixmaps,
        active_pixmaps,
    });

    let service_name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
    if conn
        .object_server()
        .at(
            ITEM_PATH,
            StatusNotifierItem {
                shared: Arc::clone(&shared),
            },
        )
        .is_err()
    {
        return;
    }
    if conn
        .object_server()
        .at(
            MENU_PATH,
            DBusMenu {
                shared: Arc::clone(&shared),
            },
        )
        .is_err()
    {
        return;
    }
    let has_well_known = conn.request_name(service_name.as_str()).is_ok();

    let mut known_watcher_owner = watcher_owner(&conn);
    if known_watcher_owner.is_some() {
        let ok = register_with_watcher(&conn, &service_name, has_well_known);
        registered.store(ok, Ordering::Relaxed);
    }

    let mut last_active = false;
    let mut poll_ticks: u32 = 0;

    while !shutdown.load(Ordering::Relaxed) {
        match ctrl_rx.recv_timeout(Duration::from_millis(400)) {
            Ok(TrayControl::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(TrayControl::Update(snap)) => {
                let now_active = snap.is_active_capture();
                if let Ok(mut guard) = shared.snapshot.lock() {
                    *guard = snap;
                }
                let rev = shared.revision.fetch_add(1, Ordering::Relaxed) + 1;

                if now_active != last_active {
                    let _ = conn.emit_signal(
                        None::<zbus::names::BusName<'_>>,
                        ITEM_PATH,
                        "org.kde.StatusNotifierItem",
                        "NewIcon",
                        &(),
                    );
                    last_active = now_active;
                }
                let _ = conn.emit_signal(
                    None::<zbus::names::BusName<'_>>,
                    ITEM_PATH,
                    "org.kde.StatusNotifierItem",
                    "NewToolTip",
                    &(),
                );
                let _ = conn.emit_signal(
                    None::<zbus::names::BusName<'_>>,
                    MENU_PATH,
                    "com.canonical.dbusmenu",
                    "LayoutUpdated",
                    &(rev, 0i32),
                );
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                poll_ticks = poll_ticks.wrapping_add(1);
                // Re-register automatically if Waybar / plasmashell / gnome-shell / cosmic-panel restarts.
                if poll_ticks.is_multiple_of(8) {
                    let current_owner = watcher_owner(&conn);
                    if current_owner.is_none() {
                        registered.store(false, Ordering::Relaxed);
                    } else if current_owner != known_watcher_owner
                        || !registered.load(Ordering::Relaxed)
                    {
                        let ok = register_with_watcher(&conn, &service_name, has_well_known);
                        registered.store(ok, Ordering::Relaxed);
                    }
                    known_watcher_owner = current_owner;
                }
            }
        }
    }
    registered.store(false, Ordering::Relaxed);
}

fn overlay_recording_dot(rgba: &mut [u8], dim: u32) {
    let cx = dim as f32 * 0.78;
    let cy = dim as f32 * 0.78;
    let outer_r = dim as f32 * 0.21;
    let inner_r = dim as f32 * 0.145;
    for y in 0..dim {
        for x in 0..dim {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let idx = ((y * dim + x) * 4) as usize;
            if dist <= inner_r {
                rgba[idx] = 0xff;
                rgba[idx + 1] = 0x2a;
                rgba[idx + 2] = 0x3a;
                rgba[idx + 3] = 0xff;
            } else if dist <= outer_r {
                rgba[idx] = 0x10;
                rgba[idx + 1] = 0x0a;
                rgba[idx + 2] = 0x0d;
                rgba[idx + 3] = 0xff;
            }
        }
    }
}

fn rgba_to_argb32_be(rgba: &[u8]) -> Vec<u8> {
    let mut argb = Vec::with_capacity(rgba.len());
    for px in rgba.as_chunks::<4>().0 {
        argb.push(px[3]);
        argb.push(px[0]);
        argb.push(px[1]);
        argb.push(px[2]);
    }
    argb
}

fn build_tray_pixmaps() -> (Vec<IconPixmap>, Vec<IconPixmap>) {
    let Ok(img) = image::load_from_memory(APP_LOGO_128_PNG) else {
        return (Vec::new(), Vec::new());
    };
    let rgba128 = img.to_rgba8();

    let mut idle = Vec::with_capacity(4);
    let mut active = Vec::with_capacity(4);
    for dim in [22u32, 32u32, 48u32, 64u32] {
        let resized = image::imageops::resize(
            &rgba128,
            dim,
            dim,
            image::imageops::FilterType::Lanczos3,
        );
        let base = resized.into_raw();
        let mut with_dot = base.clone();
        overlay_recording_dot(&mut with_dot, dim);
        idle.push((dim as i32, dim as i32, rgba_to_argb32_be(&base)));
        active.push((dim as i32, dim as i32, rgba_to_argb32_be(&with_dot)));
    }
    (idle, active)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_pixmaps_encode_idle_and_active_variants() {
        let (idle, active) = build_tray_pixmaps();
        assert_eq!(idle.len(), 4);
        assert_eq!(active.len(), 4);
        for (idx, dim) in [22usize, 32, 48, 64].into_iter().enumerate() {
            assert_eq!(idle[idx].0, dim as i32);
            assert_eq!(idle[idx].2.len(), dim * dim * 4);
            assert_ne!(
                idle[idx].2, active[idx].2,
                "active icon at {dim}px must add recording dot"
            );
        }
    }

    #[test]
    fn tray_menu_adapts_to_recording_and_replay_states() {
        let idle = TraySnapshot {
            window_visible: false,
            state: RecordingState::Idle,
            has_vcam_device: true,
            ..Default::default()
        };
        let idle_items = build_menu_specs(&idle);
        assert!(idle_items.iter().any(|i| i.label == "Show WL ScreenRec"));
        assert!(idle_items.iter().any(|i| i.label == "Start Recording"));
        assert!(idle_items.iter().any(|i| i.label == "Start Replay Buffer"));
        assert!(idle_items.iter().any(|i| i.label == "Start Virtual Camera"));
        assert_eq!(
            command_for_menu_id(ID_TOGGLE_WINDOW, &idle),
            Some(AppCommand::ShowWindow)
        );

        let replay = TraySnapshot {
            window_visible: true,
            state: RecordingState::BufferingHistory,
            elapsed_secs: 65,
            ..Default::default()
        };
        let replay_items = build_menu_specs(&replay);
        assert!(replay_items.iter().any(|i| i.label == "Hide to Tray"));
        assert!(replay_items.iter().any(|i| i.label == "Save Instant Replay"));
        assert!(replay_items.iter().any(|i| i.label == "Stop Replay Buffer"));
        assert_eq!(
            command_for_menu_id(ID_SAVE_REPLAY, &replay),
            Some(AppCommand::SaveReplay)
        );
    }
}
