use adw::prelude::*;
use adw::Application;
use glib::ExitCode;
use gtk::gio;

use crate::state::AppState;
use crate::ui::main_window::MainWindow;

pub struct AnkiGtkApplication {
    app: Application,
}

impl AnkiGtkApplication {
    pub fn new() -> Self {
        let app = Application::builder()
            .application_id("net.anki.AnkiGtk4")
            .flags(gio::ApplicationFlags::HANDLES_OPEN)
            .build();
        Self { app }
    }

    pub fn run(self) -> ExitCode {
        let state = AppState::default();
        let shared_state = state.clone();

        self.app.connect_open(move |app, files, _| {
            if let Some(file) = files.first() {
                if let Some(path) = file.path() {
                    if let Err(err) = shared_state.open_collection(path) {
                        tracing::error!(?err, "failed to open collection from file open event");
                        MainWindow::present_error(app, &err.to_string());
                    }
                }
            }
        });

        let state_for_activate = state.clone();
        self.app.connect_activate(move |app| {
            if MainWindow::find_existing(app).is_some() {
                return;
            }

            let window = MainWindow::new(app, state_for_activate.clone());
            window.present();
        });

        self.app.run()
    }
}
