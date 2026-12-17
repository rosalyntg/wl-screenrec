mod camera;
mod config;
mod icons;
mod live_preview;
mod probe;
mod process;
mod theme;
mod ui;

use std::{path::PathBuf, process::{Command, Stdio}, sync::Arc};

use gpui::{App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;

use crate::ui::StudioView;

pub const APP_LOGO_PNG: &[u8] = include_bytes!("../assets/wl-screenrec-gui.png");
const APP_LOGO_512_PNG: &[u8] =
    include_bytes!("../assets/hicolor/512x512/apps/wl-screenrec-gui.png");
const APP_LOGO_256_PNG: &[u8] =
    include_bytes!("../assets/hicolor/256x256/apps/wl-screenrec-gui.png");
const APP_LOGO_128_PNG: &[u8] =
    include_bytes!("../assets/hicolor/128x128/apps/wl-screenrec-gui.png");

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
         Categories=AudioVideo;Video;Recorder;\n\
         Keywords=screen;recorder;wayland;capture;video;replay;\n\
         StartupWMClass=wl-screenrec-gui\n\
         StartupNotify=true\n",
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

fn main() {
    std::thread::spawn(register_desktop_logo);

    application().run(|cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(1100.0), px(820.0)), cx);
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
            |window, cx| {
                window.on_window_should_close(cx, |_, cx| {
                    cx.quit();
                    true
                });
                cx.new(|cx| {
                    let view = StudioView::new(window, cx);
                    window.set_rem_size(px(16.0 * view.store.appearance.scale.factor()));
                    window.focus(&view.focus_handle, cx);
                    view
                })
            },
        );

        cx.spawn(async move |cx| {
            if let Err(err) = open_task.await {
                eprintln!("wl-screenrec-gui: failed to open window: {err:#}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();

        cx.activate(true);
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
}
