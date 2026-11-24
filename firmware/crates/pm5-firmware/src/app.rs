//! Application value used by the PM5 firmware image.

use pm5_app::FelicityApp;

/// Creates the application value passed to the reset entry.
pub fn create() -> FelicityApp {
    FelicityApp::new()
}
