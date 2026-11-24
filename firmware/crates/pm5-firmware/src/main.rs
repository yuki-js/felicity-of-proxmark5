#![no_std]
#![no_main]

mod app;

pm5_system::entry!(app::create());
