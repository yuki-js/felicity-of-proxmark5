//! Composition root for the PM5 firmware image.

use pm5_app::FelicityApp;
use pm5_system::Services;

/// Runs the application against the platform services.
pub fn run(services: &mut Services) -> ! {
    let mut app = FelicityApp::new();
    app.run(services)
}
