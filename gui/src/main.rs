mod config;
mod icons;
mod probe;
mod process;
mod theme;
mod ui;

use gpui::{App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;

use crate::ui::StudioView;

fn main() {
    application().run(|cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(1060.0), px(760.0)), cx);
        let open_task = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("wl-screenrec".into()),
                    ..Default::default()
                }),
                app_id: Some("wl-screenrec-gui".into()),
                ..Default::default()
            },
            |window, cx| {
                cx.new(|cx| {
                    let view = StudioView::new(cx);
                    window.focus(&view.focus_handle, cx);
                    view
                })
            },
        );

        cx.spawn(async move |cx| {
            if let Err(err) = open_task.await {
                eprintln!("wl-screenrec-gui: failed to open window: {err:#}");
                let _ = cx.update(|cx| cx.quit());
            }
        })
        .detach();

        cx.activate(true);
    });
}
