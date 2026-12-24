//! SECTOR 12: an arcade air traffic control game on a TOTEMui console.

// Without this, Windows opens a terminal next to the game.
#![cfg_attr(
    all(windows, not(debug_assertions), not(feature = "screenshot")),
    windows_subsystem = "windows"
)]

mod airport;
mod career;
mod crt;
#[cfg(feature = "screenshot")]
mod film;
mod game;
mod map;
mod motion;
mod pilot;
#[cfg(feature = "screenshot")]
mod screenshot;
mod sound;
mod sprite;
mod view;

use gpui::{AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};

use crate::career::Career;
use crate::view::Console;

fn main() {
    #[cfg(feature = "screenshot")]
    if let [_, folder, clip] = &std::env::args().collect::<Vec<_>>()[..] {
        film::shoot(folder, clip).expect("the clip should be filmed");
        return;
    }
    #[cfg(feature = "screenshot")]
    if let Some(folder) = std::env::args().nth(1) {
        screenshot::draw(&folder).expect("the pictures should be drawn");
        return;
    }
    crt::install();
    gpui_platform::application().run(|cx| {
        totemui::init(cx);
        // Tab is a key of the game, and there is nothing to focus.
        cx.clear_key_bindings();
        let [side, chin] = view::CASING;
        let (width, height) = (side * 2.0, side * 2.0 + chin);
        let bounds = Bounds::centered(
            None,
            size(px(view::ROOM[0] + width), px(view::ROOM[1] + height)),
            cx,
        );
        let mut options = WindowOptions {
            // Linux finds the icon by this name.
            app_id: Some("sector-12".into()),
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(860.0 + width), px(700.0 + height))),
            ..WindowOptions::default()
        };
        if side > 0.0 {
            // The game draws the whole window.
            options.titlebar = Some(TitlebarOptions {
                appears_transparent: true,
                ..TitlebarOptions::default()
            });
            options.app_owns_titlebar_drag = true;
        }
        let window = cx.open_window(options, |window, cx| {
            window.set_window_title("SECTOR 12");
            #[cfg(target_os = "macos")]
            window.set_native_titlebar_visibility(false);
            cx.new(|cx| Console::new(Career::path(), window, cx))
        });
        cx.spawn(async move |cx| {
            if let Err(error) = window.await {
                eprintln!("Could not open a window: {error}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
