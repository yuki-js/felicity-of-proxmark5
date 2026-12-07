#![no_std]
#![no_main]

use panic_halt as _;

mod app;

pm5_system::entry!(app::run);
