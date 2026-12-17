mod camera;
mod config;
mod icons;
mod instance;
mod live_preview;
mod probe;
mod process;
mod theme;
mod tray;
mod ui;

use std::{
    cell::RefCell,
    path::PathBuf,
    process::{Command, Stdio},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

use gpui::{
    App, AppContext, Bounds, Entity, QuitMode, TitlebarOptions, WindowBounds, WindowHandle,
    WindowOptions, px, size,
};
use gpui_platform::application;

use crate::{
    instance::{InstanceInit, acquire_or_signal, default_socket_path, parse_cli_command},
    process::RecordingState,
    tray::TrayHandle,
    ui::StudioView,
};

pub const APP_LOGO_PNG: &[u8] = include_bytes!("../assets/wl-screenrec-gui.png");
const APP_LOGO_512_PNG: &[u8] =
    include_bytes!("../assets/hicolor/512x512/apps/wl-screenrec-gui.png");
const APP_LOGO_256_PNG: &[u8] =
    include_bytes!("../assets/hicolor/256x256/apps/wl-screenrec-gui.png");
pub const APP_LOGO_128_PNG: &[u8] =
    include_bytes!("../assets/hicolor/128x128/apps/wl-screenrec-gui.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppCommand {
    ShowWindow,
    HideWindow,
    ToggleWindow,
    ToggleRecord,
    StartReplay,
    SaveReplay,
    StartVirtualCam,
    StopRecording,
    OpenFolder,
    Quit,
}

pub fn installed_logo_path() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("wl-screenrec-gui").join("wl-screenrec-gui.png"))
}

fn write_if_changed(path: &PathBuf, bytes: &[u8]) -> bool {
    if std::fs::read(path).ok().as_deref() == Some(bytes) {
        return false;
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path, bytes).is_ok()
}

fn register_desktop_logo() {
    let Some(data_dir) = dirs::data_dir() else {
        return;
    };

    let hd_logo = data_dir
        .join("wl-screenrec-gui")
        .join("wl-screenrec-gui.png");
    let mut icons_changed = write_if_changed(&hd_logo, APP_LOGO_PNG);

    for (dim, bytes) in [
        ("512x512", APP_LOGO_512_PNG),
        ("256x256", APP_LOGO_256_PNG),
        ("128x128", APP_LOGO_128_PNG),
    ] {
        let icon_path = data_dir
            .join("icons")
            .join("hicolor")
            .join(dim)
            .join("apps")
            .join("wl-screenrec-gui.png");
        icons_changed |= write_if_changed(&icon_path, bytes);
    }

    if icons_changed {
        let hicolor_dir = data_dir.join("icons").join("hicolor");
        let _ = Command::new("gtk-update-icon-cache")
            .args(["-f", "-t"])
            .arg(&hicolor_dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    // Respect system-wide desktop entry when installed in /usr.
    let exe_path = std::env::current_exe().ok();
    let is_system_install = exe_path
        .as_deref()
        .is_some_and(|p| p.starts_with("/usr/bin") || p.starts_with("/usr/local/bin"))
        && PathBuf::from("/usr/share/applications/wl-screenrec-gui.desktop").exists();
    if is_system_install {
        return;
    }

    let apps_dir = data_dir.join("applications");
    let desktop_path = apps_dir.join("wl-screenrec-gui.desktop");
    let exe_str = exe_path
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "wl-screenrec-gui".into());
    let desktop_entry = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=WL ScreenRec\n\
         GenericName=Wayland Screen Recorder\n\
         Comment=Hardware-accelerated Wayland screen recorder\n\
         Exec={exe_str}\n\
         Icon={}\n\
         Terminal=false\n\
         SingleMainWindow=true\n\
         Categories=AudioVideo;Video;Recorder;\n\
         Keywords=screen;recorder;wayland;capture;video;replay;\n\
         StartupWMClass=wl-screenrec-gui\n\
         StartupNotify=true\n\
         Actions=ToggleRecord;SaveReplay;OpenFolder;\n\
         \n\
         [Desktop Action ToggleRecord]\n\
         Name=Start / Stop Recording\n\
         Exec={exe_str} --toggle-record\n\
         \n\
         [Desktop Action SaveReplay]\n\
         Name=Save Instant Replay\n\
         Exec={exe_str} --save-replay\n\
         \n\
         [Desktop Action OpenFolder]\n\
         Name=Open Recordings Folder\n\
         Exec={exe_str} --open-folder\n",
        hd_logo.display()
    );
    if write_if_changed(&desktop_path, desktop_entry.as_bytes()) {
        let _ = Command::new("update-desktop-database")
            .arg(&apps_dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

fn load_window_icon() -> Option<Arc<image::RgbaImage>> {
    image::load_from_memory(APP_LOGO_256_PNG)
        .ok()
        .map(|img| Arc::new(img.to_rgba8()))
}

fn clamped_initial_window_size(display_w: f32, display_h: f32) -> (f32, f32) {
    let w = (display_w * 0.90).clamp(660.0, 1100.0);
    let h = (display_h * 0.88).clamp(520.0, 820.0);
    (w.round(), h.round())
}

fn should_keep_running_on_close(
    close_to_tray: bool,
    tray_registered: bool,
    active_capture: bool,
    quit_requested: bool,
) -> bool {
    if quit_requested || !close_to_tray {
        return false;
    }
    tray_registered || active_capture
}

fn open_or_focus_window(
    cx: &mut App,
    studio: &Entity<StudioView>,
    active_window: &Rc<RefCell<Option<WindowHandle<StudioView>>>>,
    tray: &Arc<TrayHandle>,
    quit_requested: &Arc<AtomicBool>,
) {
    let existing = *active_window.borrow();
    if let Some(handle) = existing {
        let ok = handle
            .update(cx, |view, window, cx| {
                window.activate_window();
                window.focus(&view.focus_handle, cx);
                cx.notify();
            })
            .is_ok();
        if ok {
            cx.activate(true);
            return;
        }
        *active_window.borrow_mut() = None;
    }

    let (init_w, init_h) = cx
        .primary_display()
        .map(|d| {
            let b = d.bounds();
            clamped_initial_window_size(f32::from(b.size.width), f32::from(b.size.height))
        })
        .unwrap_or((1100.0, 820.0));
    let bounds = Bounds::centered(None, size(px(init_w), px(init_h)), cx);
    let studio_for_open = studio.clone();
    let studio_for_close = studio.clone();
    let tray_close = Arc::clone(tray);
    let quit_flag = Arc::clone(quit_requested);

    let open_task = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(640.0), px(520.0))),
            titlebar: Some(TitlebarOptions {
                title: Some("WL ScreenRec".into()),
                ..Default::default()
            }),
            app_id: Some("wl-screenrec-gui".into()),
            icon: load_window_icon(),
            ..Default::default()
        },
        move |window, cx| {
            let studio_close = studio_for_close.clone();
            let tray_should_close = Arc::clone(&tray_close);
            let quit_close = Arc::clone(&quit_flag);
            window.on_window_should_close(cx, move |_, cx| {
                let view = studio_close.read(cx);
                let active_capture =
                    view.process.is_running() || view.countdown_remaining.is_some();
                let keep_in_tray = should_keep_running_on_close(
                    view.store.appearance.close_to_tray,
                    tray_should_close.is_registered(),
                    active_capture,
                    quit_close.load(Ordering::Relaxed),
                );
                if !keep_in_tray {
                    quit_close.store(true, Ordering::Relaxed);
                }
                true
            });
            studio_for_open.update(cx, |view, cx| {
                view.attach_window(window, cx);
            });
            studio_for_open
        },
    );

    let active_slot = Rc::clone(active_window);
    cx.spawn(async move |cx| match open_task.await {
        Ok(handle) => {
            *active_slot.borrow_mut() = Some(handle);
            cx.update(|cx| cx.activate(true));
        }
        Err(err) => {
            eprintln!("wl-screenrec-gui: failed to open window: {err:#}");
        }
    })
    .detach();
}

fn hide_window(
    cx: &mut App,
    active_window: &Rc<RefCell<Option<WindowHandle<StudioView>>>>,
    hide_requested: &Arc<AtomicBool>,
) {
    let existing = *active_window.borrow();
    if let Some(handle) = existing {
        hide_requested.store(true, Ordering::Relaxed);
        let _ = handle.update(cx, |_, window, _| {
            window.remove_window();
        });
    }
}

fn perform_clean_quit(
    cx: &mut App,
    studio: &Entity<StudioView>,
    active_window: &Rc<RefCell<Option<WindowHandle<StudioView>>>>,
    tray: &Arc<TrayHandle>,
    quit_requested: &Arc<AtomicBool>,
    hide_requested: &Arc<AtomicBool>,
) {
    quit_requested.store(true, Ordering::Relaxed);
    hide_requested.store(false, Ordering::Relaxed);
    let existing = *active_window.borrow();
    if let Some(handle) = existing {
        let _ = handle.update(cx, |_, window, _| {
            window.remove_window();
        });
    }
    studio.update(cx, |view, _| {
        view.graceful_shutdown();
    });
    tray.shutdown();
    cx.quit();
}

fn main() {
    let cli_cmd = parse_cli_command(std::env::args().skip(1));
    let (cmd_tx, cmd_rx) = mpsc::channel::<AppCommand>();

    let _instance_guard = match acquire_or_signal(default_socket_path(), cmd_tx.clone(), cli_cmd) {
        InstanceInit::ExistingActivated => return,
        InstanceInit::Primary(guard) => guard,
    };

    if cli_cmd == AppCommand::Quit {
        return;
    }

    std::thread::spawn(register_desktop_logo);

    application()
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
        let tray = Arc::new(TrayHandle::start(cmd_tx.clone()));
        let quit_requested = Arc::new(AtomicBool::new(false));
        let hide_requested = Arc::new(AtomicBool::new(false));
        let studio = cx.new(|cx| StudioView::new(cx, Arc::clone(&tray), cmd_tx.clone()));
        let active_window: Rc<RefCell<Option<WindowHandle<StudioView>>>> =
            Rc::new(RefCell::new(None));

        {
            let studio_closed = studio.clone();
            let active_closed = Rc::clone(&active_window);
            let tray_closed = Arc::clone(&tray);
            let quit_closed = Arc::clone(&quit_requested);
            let hide_closed = Arc::clone(&hide_requested);
            cx.on_window_closed(move |cx, _| {
                if cx.windows().is_empty() {
                    *active_closed.borrow_mut() = None;
                    let explicit_hide = hide_closed.swap(false, Ordering::Relaxed);
                    let (close_to_tray, active_capture) = {
                        let view = studio_closed.read(cx);
                        (
                            view.store.appearance.close_to_tray,
                            view.process.is_running() || view.countdown_remaining.is_some(),
                        )
                    };
                    let keep_in_tray = (explicit_hide && !quit_closed.load(Ordering::Relaxed))
                        || should_keep_running_on_close(
                            close_to_tray,
                            tray_closed.is_registered(),
                            active_capture,
                            quit_closed.load(Ordering::Relaxed),
                        );
                    studio_closed.update(cx, |view, cx| {
                        view.detach_window(cx);
                    });
                    if !keep_in_tray {
                        studio_closed.update(cx, |view, _| {
                            view.graceful_shutdown();
                        });
                        tray_closed.shutdown();
                        cx.quit();
                    }
                }
            })
            .detach();
        }

        if cli_cmd != AppCommand::HideWindow {
            open_or_focus_window(cx, &studio, &active_window, &tray, &quit_requested);
            if cli_cmd == AppCommand::ToggleRecord {
                studio.update(cx, |view, cx| {
                    view.start_or_stop_standard_recording();
                    view.sync_tray();
                    cx.notify();
                });
            } else if cli_cmd == AppCommand::StartReplay {
                studio.update(cx, |view, cx| {
                    view.start_replay_buffer();
                    view.sync_tray();
                    cx.notify();
                });
            } else if cli_cmd == AppCommand::OpenFolder {
                studio.update(cx, |view, _| {
                    view.open_recordings_folder();
                });
            }
        }

        let studio_pump = studio.clone();
        let active_pump = Rc::clone(&active_window);
        let tray_pump = Arc::clone(&tray);
        let quit_pump = Arc::clone(&quit_requested);
        let hide_pump = Arc::clone(&hide_requested);
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(60))
                    .await;
                let mut pending = Vec::new();
                while let Ok(cmd) = cmd_rx.try_recv() {
                    pending.push(cmd);
                }
                if pending.is_empty() {
                    continue;
                }
                let stop_loop = cx
                    .update(|cx| {
                        for cmd in pending {
                            match cmd {
                                AppCommand::ShowWindow => {
                                    open_or_focus_window(
                                        cx,
                                        &studio_pump,
                                        &active_pump,
                                        &tray_pump,
                                        &quit_pump,
                                    );
                                }
                                AppCommand::HideWindow => {
                                    hide_window(cx, &active_pump, &hide_pump);
                                }
                                AppCommand::ToggleWindow => {
                                    if active_pump.borrow().is_some() {
                                        hide_window(cx, &active_pump, &hide_pump);
                                    } else {
                                        open_or_focus_window(
                                            cx,
                                            &studio_pump,
                                            &active_pump,
                                            &tray_pump,
                                            &quit_pump,
                                        );
                                    }
                                }
                                AppCommand::ToggleRecord => {
                                    studio_pump.update(cx, |view, cx| {
                                        view.start_or_stop_standard_recording();
                                        cx.notify();
                                    });
                                }
                                AppCommand::StartReplay => {
                                    studio_pump.update(cx, |view, cx| {
                                        view.start_replay_buffer();
                                        cx.notify();
                                    });
                                }
                                AppCommand::SaveReplay => {
                                    studio_pump.update(cx, |view, cx| {
                                        if view.process.state() == RecordingState::BufferingHistory
                                        {
                                            view.flush_history();
                                            view.sync_tray();
                                            cx.notify();
                                        }
                                    });
                                }
                                AppCommand::StartVirtualCam => {
                                    studio_pump.update(cx, |view, cx| {
                                        if !view.process.is_running() {
                                            view.start_virtual_camera();
                                            view.sync_tray();
                                            cx.notify();
                                        }
                                    });
                                }
                                AppCommand::StopRecording => {
                                    studio_pump.update(cx, |view, cx| {
                                        if view.countdown_remaining.is_some() {
                                            view.cancel_countdown();
                                        } else if view.process.is_running() {
                                            view.stop_recording();
                                        }
                                        view.sync_tray();
                                        cx.notify();
                                    });
                                }
                                AppCommand::OpenFolder => {
                                    studio_pump.update(cx, |view, _| {
                                        view.open_recordings_folder();
                                    });
                                }
                                AppCommand::Quit => {
                                    perform_clean_quit(
                                        cx,
                                        &studio_pump,
                                        &active_pump,
                                        &tray_pump,
                                        &quit_pump,
                                        &hide_pump,
                                    );
                                    return true;
                                }
                            }
                        }
                        false
                    });
                if stop_loop {
                    break;
                }
            }
        })
        .detach();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_logo_is_hd_transparent_red_png() {
        for (bytes, dim) in [
            (APP_LOGO_PNG, 1024u32),
            (APP_LOGO_512_PNG, 512u32),
            (APP_LOGO_256_PNG, 256u32),
            (APP_LOGO_128_PNG, 128u32),
        ] {
            let img = image::load_from_memory(bytes)
                .expect("embedded logo must decode as valid PNG")
                .to_rgba8();
            assert_eq!(img.dimensions(), (dim, dim));
            assert_eq!(img.get_pixel(0, 0).0[3], 0);
            assert_eq!(img.get_pixel(dim - 1, 0).0[3], 0);
            assert_eq!(img.get_pixel(0, dim - 1).0[3], 0);
            assert_eq!(img.get_pixel(dim - 1, dim - 1).0[3], 0);
            let center = img.get_pixel(dim / 2, dim / 2).0;
            assert_eq!(center[3], 255);
            assert!(center[0] > 200 && center[1] < 80 && center[2] < 80);
        }
    }

    #[test]
    fn close_to_tray_never_strands_idle_process_without_tray_host() {
        // Tray present + close_to_tray on -> stay in background.
        assert!(should_keep_running_on_close(true, true, false, false));
        // Vanilla GNOME / trayless compositor while idle -> exit cleanly instead of stranding zombie.
        assert!(!should_keep_running_on_close(true, false, false, false));
        // Active recording / replay buffer even without tray -> never kill a live capture.
        assert!(should_keep_running_on_close(true, false, true, false));
        // Explicit Quit or close_to_tray disabled -> always exit cleanly.
        assert!(!should_keep_running_on_close(true, true, true, true));
        assert!(!should_keep_running_on_close(false, true, true, false));
    }

    #[test]
    fn initial_window_size_fits_small_laptops_and_large_displays() {
        assert_eq!(clamped_initial_window_size(1920.0, 1080.0), (1100.0, 820.0));
        assert_eq!(clamped_initial_window_size(3840.0, 2160.0), (1100.0, 820.0));
        let (w768, h768) = clamped_initial_window_size(1366.0, 768.0);
        assert!(w768 <= 1366.0 && h768 < 768.0);
        let (w720, h720) = clamped_initial_window_size(1280.0, 720.0);
        assert!(w720 <= 1280.0 && h720 < 720.0);
    }
}
