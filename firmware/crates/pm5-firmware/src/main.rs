#![no_std]
#![no_main]

use pm5_app::FelicityApp;

pm5_system::entry!(FelicityApp::new());
