#![no_std]
//! felicity-pm5 application logic.
//!
//! This crate is a library. The board image crate (`pm5-firmware`) owns the
//! reset entry, the linker script, and the final flashable binary.

mod app;
mod commands;
mod default_profile;
mod felica;
mod profile;

pub use app::FelicityApp;
