#![no_std]
//! PM5 system layer: reset entry, boot, board, clock, power, USB, and recovery.
//!
//! The application only sees [`Services`] after [`boot`]. It does not see the
//! board init, the boot window, USB enumeration, or the bootrom mechanism.

use at32f4xx_pac as _;
use panic_halt as _;
use pm5_hal::{Button, Clock, Felica, Fpga, FpgaInfo, Led, Leds, Reboot, SscCapture, Usb};

pub use cortex_m_rt;

/// The PM5 board and its hardware services.
pub struct System {
    usb_ok: bool,
}

impl System {
    fn init_board() -> Self {
        unsafe {
            at32_spl_sys::board_init();
        }
        pm5_fpga_sys::init();
        Self { usb_ok: false }
    }

    fn init_usb(&mut self) {
        self.usb_ok = unsafe { at32_usb_sys::usb_cdc_init() == 0 };
    }

    fn usb_ready(&self) -> bool {
        self.usb_ok
    }

    fn usb_status(&self) -> i32 {
        unsafe { at32_usb_sys::usb_cdc_status_get() }
    }

    /// Three-second recovery window before USB is initialised. Holding the
    /// button for one second returns to the bootrom.
    fn boot_window(&mut self) {
        let mut held_ms = 0u32;
        for _ in 0..150 {
            self.set(Led::A, true);
            self.delay_ms(10);
            self.set(Led::A, false);
            self.delay_ms(10);
            if self.pressed() {
                held_ms += 20;
                if held_ms >= 1000 {
                    self.reboot_to_bootloader();
                }
            } else {
                held_ms = 0;
            }
        }
    }

    /// USB initialisation failed. Blink the usbd_init status and keep the
    /// button escape alive. The application is never started.
    fn usb_error_loop(&mut self) -> ! {
        let blinks = (self.usb_status().clamp(0, 8) + 1) as u32;
        loop {
            for _ in 0..blinks {
                self.set(Led::A, true);
                self.delay_ms(200);
                self.set(Led::A, false);
                self.delay_ms(200);
            }

            let mut held_ms = 0u32;
            for _ in 0..20 {
                if self.pressed() {
                    held_ms += 100;
                    if held_ms >= 2000 {
                        self.reboot_to_bootloader();
                    }
                } else {
                    held_ms = 0;
                }
                self.delay_ms(100);
            }
        }
    }
}

impl Leds for System {
    fn set(&mut self, led: Led, on: bool) {
        unsafe {
            at32_spl_sys::board_led_set(led as i32, on as i32);
        }
    }
}

impl Clock for System {
    fn delay_ms(&mut self, ms: u32) {
        unsafe {
            at32_spl_sys::board_delay_ms(ms);
        }
    }
}

impl Reboot for System {
    fn reboot_to_bootloader(&mut self) -> ! {
        unsafe { at32_spl_sys::board_reboot_to_bootloader() }
    }
}

impl Button for System {
    fn pressed(&mut self) -> bool {
        unsafe { at32_spl_sys::board_button_pressed() != 0 }
    }
}

impl Usb for System {
    fn read(&mut self, buf: &mut [u8]) -> usize {
        if buf.is_empty() || buf.len() > u16::MAX as usize {
            return 0;
        }
        let n = unsafe { at32_usb_sys::usb_cdc_read(buf.as_mut_ptr(), buf.len() as u16) };
        if n > 0 {
            (n as usize).min(buf.len())
        } else {
            0
        }
    }

    fn write(&mut self, data: &[u8]) -> bool {
        if data.len() > u16::MAX as usize {
            return false;
        }
        unsafe { at32_usb_sys::usb_cdc_write(data.as_ptr(), data.len() as u16) == 0 }
    }

    fn connected(&mut self) -> bool {
        unsafe { at32_usb_sys::usb_cdc_connected() != 0 }
    }
}

impl Fpga for System {
    fn fpga_info(&mut self) -> Option<FpgaInfo> {
        pm5_fpga_sys::info().map(|(idcode, usercode, status)| FpgaInfo {
            idcode,
            usercode,
            status,
        })
    }

    fn ssc_test(&mut self, mode: u8) -> Option<SscCapture> {
        let mut sample = [0u8; 32];
        pm5_fpga_sys::ssc_test(mode, &mut sample).map(|(captured, remaining)| SscCapture {
            captured,
            remaining,
            sample,
        })
    }
}

impl Felica for System {
    fn felica_capture(&mut self, system_code: u16, raw: &mut [u8]) -> Option<usize> {
        pm5_fpga_sys::felica_capture(system_code, raw)
    }
}

/// The application runs after the system has brought up the board and USB.
pub trait Application {
    /// Runs the application. The system never returns from this call.
    fn run(&mut self, services: &mut Services) -> !;
}

/// Services exposed to the application.
///
/// The application can read the button, drive all four LEDs, use the USB byte
/// pipe, wait, and request the bootrom. Holding the button for two seconds
/// still returns to the bootrom; [`Services::poll`] checks that.
pub struct Services {
    system: System,
    held_ms: u32,
}

impl Services {
    fn new(system: System) -> Self {
        Self { system, held_ms: 0 }
    }

    /// Services the bootrom button. Call this once per main-loop iteration.
    ///
    /// The application may also read the button with [`Button::pressed`].
    pub fn poll(&mut self) {
        if self.system.pressed() {
            self.held_ms += 10;
            if self.held_ms >= 2000 {
                self.system.reboot_to_bootloader();
            }
        } else {
            self.held_ms = 0;
        }
    }
}

impl Usb for Services {
    fn read(&mut self, buf: &mut [u8]) -> usize {
        self.system.read(buf)
    }

    fn write(&mut self, data: &[u8]) -> bool {
        self.system.write(data)
    }

    fn connected(&mut self) -> bool {
        self.system.connected()
    }
}

impl Leds for Services {
    fn set(&mut self, led: Led, on: bool) {
        self.system.set(led, on);
    }
}

impl Button for Services {
    fn pressed(&mut self) -> bool {
        self.system.pressed()
    }
}

impl Fpga for Services {
    fn fpga_info(&mut self) -> Option<FpgaInfo> {
        self.system.fpga_info()
    }

    fn ssc_test(&mut self, mode: u8) -> Option<SscCapture> {
        self.system.ssc_test(mode)
    }
}

impl Felica for Services {
    fn felica_capture(&mut self, system_code: u16, raw: &mut [u8]) -> Option<usize> {
        self.system.felica_capture(system_code, raw)
    }
}

impl Clock for Services {
    fn delay_ms(&mut self, ms: u32) {
        self.system.delay_ms(ms);
    }
}

impl Reboot for Services {
    fn reboot_to_bootloader(&mut self) -> ! {
        self.system.reboot_to_bootloader()
    }
}

/// Boots the board, runs the recovery window, initialises USB, and starts the
/// application. The application is not started if USB fails.
pub fn boot(app: &mut impl Application) -> ! {
    unsafe {
        cortex_m::interrupt::enable();
    }

    let mut system = System::init_board();
    system.boot_window();
    system.init_usb();
    if !system.usb_ready() {
        system.usb_error_loop();
    }

    let mut services = Services::new(system);
    app.run(&mut services)
}

/// Defines the reset entry point and starts the application.
///
/// The system owns the reset vector and the boot sequence. The final binary
/// only names the application value:
///
/// ```ignore
/// pm5_system::entry!(FelicityApp::new());
/// ```
#[macro_export]
macro_rules! entry {
    ($app:expr) => {
        #[$crate::cortex_m_rt::entry]
        fn main() -> ! {
            let mut app = $app;
            $crate::boot(&mut app)
        }
    };
}
