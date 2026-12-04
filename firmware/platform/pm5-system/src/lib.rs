#![no_std]
//! PM5 system layer: reset entry, boot, board, clock, power, USB, and recovery.
//!
//! The application only sees [`Services`] after [`boot`]. It does not see the
//! board init, the boot window, USB enumeration, or the bootrom mechanism.

mod battery;
mod board;
mod bwm;
mod profile_flash;
mod vector;

use core::sync::atomic::{AtomicBool, Ordering};
use panic_halt as _;
use pm5_platform_api::{
    Battery, BatteryStatus, Button, Bwm, Clock, FelicaTarget, Fpga, FpgaInfo, Iso18092, Led, Leds,
    Platform, Power, ProfileFlash, Reboot, SscCapture, Usb,
};

pub use cortex_m_rt;

/// Default PM5 BOOST PWM low-count (12 bits), not a voltage.
///
/// The 4096-step PWMOUT PWM sets the BOOST ratio; on this board a smaller
/// low-count gives a stronger field. Bench sweep with the student card on
/// the HF antenna:
/// 0x000..0x600: 5/5, 0x700: 4/5, 0x800: 0/10 (FPGA default), 0x400: 20/20.
/// 0x400 leaves margin and avoids the maximum drive at 0x000.
pub const DEFAULT_HF_PWM: u16 = 0x400;

static PWM_READY: AtomicBool = AtomicBool::new(false);

fn ensure_pwm() -> bool {
    if PWM_READY.load(Ordering::Relaxed) {
        return true;
    }
    if !pm5_fpga_sys::hf_set_pwm(DEFAULT_HF_PWM) {
        return false;
    }
    PWM_READY.store(true, Ordering::Relaxed);
    true
}

/// The PM5 board and its hardware services.
pub struct System {
    usb_ok: bool,
    bwm: bwm::Bwm,
}

impl System {
    fn init_board() -> Self {
        board::init();
        Self {
            usb_ok: false,
            bwm: bwm::Bwm::new(),
        }
    }

    fn init_usb(&mut self) {
        self.usb_ok = unsafe { at32_usb_sys::usb_cdc_init() == 0 };
    }

    fn init_bwm(&mut self) -> bool {
        self.bwm.init()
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
        board::led_set(led, on);
    }
}

impl Clock for System {
    fn delay_ms(&mut self, ms: u32) {
        board::delay_ms(ms);
    }
}

impl Reboot for System {
    fn reboot_to_bootloader(&mut self) -> ! {
        board::reboot_to_bootloader()
    }
}

impl Power for System {
    fn power_off(&mut self) -> ! {
        self.all_off();
        board::power_off()
    }
}

impl Button for System {
    fn pressed(&mut self) -> bool {
        board::button_pressed()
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
        if !ensure_pwm() {
            return None;
        }
        let mut sample = [0u8; 32];
        pm5_fpga_sys::ssc_test(mode, &mut sample).map(|(captured, remaining)| SscCapture {
            captured,
            remaining,
            sample,
        })
    }

    fn set_pwm(&mut self, duty: u16) -> bool {
        let ok = pm5_fpga_sys::hf_set_pwm(duty);
        if ok {
            PWM_READY.store(true, Ordering::Relaxed);
        }
        ok
    }
}

impl Iso18092 for System {
    fn field_on(&mut self) -> bool {
        if !ensure_pwm() {
            return false;
        }
        pm5_fpga_sys::hf_field_on()
    }

    fn field_off(&mut self) {
        pm5_fpga_sys::hf_field_off();
    }

    fn transceive(&mut self, tx: &[u8], rx: &mut [u8]) -> Option<usize> {
        pm5_fpga_sys::hf_transceive(tx, rx)
    }
}

impl FelicaTarget for System {
    fn target_start(&mut self) -> bool {
        pm5_fpga_sys::target_start()
    }

    fn target_read(&mut self) -> Option<(u8, u32)> {
        pm5_fpga_sys::target_read()
    }

    fn target_clock(&mut self) -> u32 {
        pm5_fpga_sys::target_clock()
    }

    fn target_send_at(&mut self, start_clock: u32, tx: &[u8]) -> bool {
        pm5_fpga_sys::target_send_at(start_clock, tx)
    }

    fn target_stop(&mut self) {
        pm5_fpga_sys::target_stop();
    }
}

/// Services exposed to the application.
///
/// The application can read the button, drive all four LEDs, use the USB byte
/// pipe, wait, request the bootrom, and power off. Holding the button for one
/// second starts the power-off indication; releasing it powers off.
pub struct Services {
    system: System,
    held_ms: u32,
}

impl Services {
    fn new(system: System) -> Self {
        Self { system, held_ms: 0 }
    }

    /// Services the power button. Call this once per main-loop iteration.
    ///
    /// A hold shorter than one second does nothing. At one second the four
    /// LEDs start blinking. Releasing the button within the next 100 ms powers
    /// off; pressing it again in that window cancels the power-off. There is
    /// no firmware bootrom hold here. Use `REBOOT_BOOTLOADER`, the power-up
    /// button, or the hardware reset to reach the bootrom.
    pub fn poll(&mut self) {
        self.system.bwm.poll();
        if !self.system.pressed() {
            self.held_ms = 0;
            return;
        }

        self.held_ms += 10;
        if self.held_ms < 1000 {
            return;
        }

        /* One second reached. Blink one LED at a time while the button is
         * held, as the original firmware does. */
        self.system.all_off();
        let leds = [Led::A, Led::B, Led::C, Led::D];
        let mut step = 0usize;
        while self.system.pressed() {
            let led = leds[step % leds.len()];
            self.system.set(led, true);
            self.system.delay_ms(50);
            self.system.set(led, false);
            self.system.delay_ms(50);
            step += 1;
        }

        /* Released. Wait 100 ms for switch bounce; a new press cancels. */
        self.system.all_off();
        for _ in 0..10 {
            self.system.delay_ms(10);
            if self.system.pressed() {
                self.held_ms = 0;
                self.restore_status_led();
                return;
            }
        }

        /* Three LED A toggles, then release the power latch. */
        let mut on = false;
        for _ in 0..3 {
            on = !on;
            self.system.set(Led::A, on);
            self.system.delay_ms(100);
        }
        self.power_off();
    }

    fn restore_status_led(&mut self) {
        let connected = self.system.connected();
        self.system.set(Led::A, connected);
    }
}

impl Platform for Services {
    fn poll(&mut self) {
        Services::poll(self);
    }
}

impl Bwm for Services {
    fn bwm_read(&mut self, buf: &mut [u8]) -> usize {
        self.system.bwm.read(buf)
    }

    fn bwm_write(&mut self, data: &[u8]) {
        self.system.bwm.write(data);
    }

    fn bwm_connected(&self) -> bool {
        self.system.bwm.connected()
    }

    fn bwm_available(&self) -> bool {
        self.system.bwm.available()
    }

    fn bwm_baud(&self) -> u32 {
        self.system.bwm.baud()
    }
}

impl Battery for Services {
    fn battery_status(&mut self) -> BatteryStatus {
        battery::read_status()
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

    fn set_pwm(&mut self, duty: u16) -> bool {
        self.system.set_pwm(duty)
    }
}

impl Iso18092 for Services {
    fn field_on(&mut self) -> bool {
        self.system.field_on()
    }

    fn field_off(&mut self) {
        self.system.field_off();
    }

    fn transceive(&mut self, tx: &[u8], rx: &mut [u8]) -> Option<usize> {
        self.system.transceive(tx, rx)
    }
}

impl FelicaTarget for Services {
    fn target_start(&mut self) -> bool {
        self.system.target_start()
    }

    fn target_read(&mut self) -> Option<(u8, u32)> {
        self.system.target_read()
    }

    fn target_clock(&mut self) -> u32 {
        self.system.target_clock()
    }

    fn target_send_at(&mut self, start_clock: u32, tx: &[u8]) -> bool {
        self.system.target_send_at(start_clock, tx)
    }

    fn target_stop(&mut self) {
        self.system.target_stop();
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

impl Power for Services {
    fn power_off(&mut self) -> ! {
        self.system.power_off()
    }
}


impl ProfileFlash for System {
    fn profile_flash_size(&self) -> usize {
        profile_flash::PROFILE_FLASH_SIZE
    }

    fn profile_flash_read(&self, offset: usize, buf: &mut [u8]) -> bool {
        profile_flash::read(offset, buf)
    }

    fn profile_flash_erase(&mut self) -> bool {
        profile_flash::erase()
    }

    fn profile_flash_write(&mut self, offset: usize, data: &[u8]) -> bool {
        profile_flash::write(offset, data)
    }
}

impl ProfileFlash for Services {
    fn profile_flash_size(&self) -> usize {
        self.system.profile_flash_size()
    }

    fn profile_flash_read(&self, offset: usize, buf: &mut [u8]) -> bool {
        self.system.profile_flash_read(offset, buf)
    }

    fn profile_flash_erase(&mut self) -> bool {
        self.system.profile_flash_erase()
    }

    fn profile_flash_write(&mut self, offset: usize, data: &[u8]) -> bool {
        self.system.profile_flash_write(offset, data)
    }
}
/// Boots the board, runs the recovery window, initialises USB, and invokes the
/// supplied application entry. The application is not started if USB fails.
pub fn boot(run: impl FnOnce(&mut Services) -> !) -> ! {
    unsafe {
        cortex_m::interrupt::enable();
    }

    let mut system = System::init_board();
    system.boot_window();
    system.init_usb();
    if !system.usb_ready() {
        system.usb_error_loop();
    }
    system.init_bwm();

    let mut services = Services::new(system);
    run(&mut services)
}

/// Defines the reset entry point and starts the application entry.
///
/// The system owns the reset vector and the boot sequence. The final image
/// supplies a function or closure that receives the platform services:
///
/// ```ignore
/// pm5_system::entry!(app::run);
/// ```
#[macro_export]
macro_rules! entry {
    ($run:expr) => {
        #[$crate::cortex_m_rt::entry]
        fn main() -> ! {
            $crate::boot($run)
        }
    };
}
