//! Glyphra for macOS, Linux and Windows.
// Release builds on Windows are GUI programs: no console window behind the app.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod menu;

use dioxus::desktop::{Config, LogicalSize, WindowBuilder};

/// The narrowest window: every item of the widest ribbon tab (References) is visible at this width. The window is
/// never lower than the screen format 16:10 makes of it.
const MIN_WIDTH: f64 = 1300.0;

/// The window of Glyphra: the first one, and every one that a file opens in.
fn window_config() -> Config {
    let window = WindowBuilder::new()
        .with_title("Glyphra")
        .with_inner_size(LogicalSize::new(MIN_WIDTH * 1.1, MIN_WIDTH * 1.1 * 10.0 / 16.0))
        .with_min_inner_size(LogicalSize::new(MIN_WIDTH, MIN_WIDTH * 10.0 / 16.0));
    Config::new()
        .with_window(platform(window))
        .with_menu(menu::build())
        .with_asynchronous_custom_protocol(gl_ui::EDITOR_PROTOCOL, |_, request, responder| gl_ui::serve_editor(request, responder))
        // the colour behind the web view, so there is no white flash before the first paint
        .with_background_color((228, 228, 228, 255))
}

/// `glyphra --install-templates [folder]`: `scripts/install-system-templates.sh` uses it to put the
/// templates that come with the app in the shared templates folder (or in `folder`). No window is opened.
fn install_templates(args: &[String]) -> i32 {
    let dir = args.first().map(std::path::PathBuf::from).unwrap_or_else(gl_core::files::builtin_templates_dir);
    let result = gl_core::files::install_builtin_templates(&dir).map(|n| (n, dir.display().to_string()));
    match result {
        Ok((n, dir)) => {
            println!("{n} templates installed in {dir}");
            0
        }
        Err(e) => {
            eprintln!("The templates could not be installed: {e}");
            1
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--install-templates") {
        std::process::exit(install_templates(&args[1..]));
    }
    // the language comes first: the native menu is built from it
    gl_core::init_language(&gl_store::Store::platform());
    gl_ui::set_window_config(window_config);
    dioxus::LaunchBuilder::desktop()
        .with_cfg(window_config().with_custom_event_handler(|event, _| {
            use dioxus::desktop::tao::event::{Event, WindowEvent};
            match event {
                Event::Opened { urls } => gl_ui::system_opened(urls.iter().filter_map(|u| u.to_file_path().ok()).collect()),
                // closing a window or quitting: the hidden recovery copies of what is saved go
                Event::WindowEvent { window_id, event: WindowEvent::CloseRequested, .. } => gl_ui::window_closing(*window_id),
                Event::LoopDestroyed => gl_ui::all_closing(),
                _ => {}
            }
        }))
        .launch(|| gl_ui::Root(gl_ui::RootProps { open: None, create: None, bare: false, go: None }));
}

/// macOS: no native title bar; the tab strip of the page sits next to the traffic lights.
#[cfg(target_os = "macos")]
fn platform(w: WindowBuilder) -> WindowBuilder {
    use dioxus::desktop::tao::platform::macos::WindowBuilderExtMacOS;
    w.with_titlebar_transparent(true).with_fullsize_content_view(true).with_title_hidden(true)
}

#[cfg(not(target_os = "macos"))]
fn platform(w: WindowBuilder) -> WindowBuilder {
    w
}
