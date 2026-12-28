// A screen saver has no console window.
#![windows_subsystem = "windows"]

mod about;
mod args;
mod options;
mod savers;
mod settings;
mod win;

use args::Mode;
use options::Options;
use windows_sys::Win32::UI::HiDpi::*;

fn main() {
    std::panic::set_hook(Box::new(|info| {
        win::error_box(&format!("FATAL ERROR!\nError: {info}"));
    }));

    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let mode = match args::parse(&args) {
        Ok(mode) => mode,
        Err(message) => return win::error_box(&message),
    };

    let result = match mode {
        Mode::Settings => {
            // The dialogs are only laid out for one scale.
            // SAFETY: Takes one of the constants Windows defines.
            unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE) };
            settings::show(&Options::load());
            Ok(())
        }
        Mode::Run => savers::run(&Options::load(), &["/s".to_string()]),
        Mode::Preview(parent) => {
            savers::run(&Options::load(), &["/p".to_string(), parent.to_string()])
        }
    };
    if let Err(message) = result {
        win::error_box(&format!("Failed to show a screen saver!\nError: {message}"));
    }
}
