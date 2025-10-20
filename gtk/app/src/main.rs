mod app;
mod state;
mod ui;
mod util;

use adw;
use glib;
use tracing::Level;

use crate::app::AnkiGtkApplication;

fn main() -> glib::ExitCode {
    tracing_subscriber::fmt()
        .with_target(false)
        .without_time()
        .with_max_level(Level::INFO)
        .init();

    if let Err(err) = adw::init() {
        eprintln!("Failed to initialize libadwaita: {err}");
        return glib::ExitCode::FAILURE;
    }

    let application = AnkiGtkApplication::new();
    application.run()
}
