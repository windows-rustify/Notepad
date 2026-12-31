#![forbid(unsafe_code)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod reactor_ui;

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    windows_reactor::App::run_component::<reactor_ui::NotepadWindow>(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Winova Notepad is native WinUI 3. Run it on Windows; domain tests are platform independent.");
}
