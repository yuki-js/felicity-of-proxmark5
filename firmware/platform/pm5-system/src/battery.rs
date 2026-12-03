//! Battery telemetry over the PM5 software I2C bus.
//!
//! The BQ27427 fuel gauge (7-bit address 0x55) and the AW32001E charger
//! (0x49) share the bit-banged I2C bus on PC6 (SCL) and PC7 (SDA). The reads
//! follow the upstream `bwm_charger.c` register map so the numbers match the
//! original firmware.

use at32_spl_sys::{
    CRM_GPIOC_PERIPH_CLOCK, GPIO_C, GPIO_PULL_UP, crm_periph_clock_enable, spl_gpio_output_init,
    spl_gpio_read, spl_gpio_reset, spl_gpio_set,
};
use bitfield::bitfield;
use core::sync::atomic::{AtomicBool, Ordering};
use pm5_platform_api::BatteryStatus;

static CHARGER_READY: AtomicBool = AtomicBool::new(false);

const SCL_PIN: u32 = 1 << 6;
const SDA_PIN: u32 = 1 << 7;

const GAUGE_ADDRESS: u8 = 0x55;
const CHARGER_ADDRESS: u8 = 0x49;

const GAUGE_TEMP: u8 = 0x02;
const GAUGE_VOLTAGE: u8 = 0x04;
const GAUGE_REMAINING: u8 = 0x0c;
const GAUGE_FULL_CHARGE: u8 = 0x0e;
const GAUGE_CURRENT: u8 = 0x10;
const GAUGE_SOC: u8 = 0x1c;

const CHARGER_VCHG: u8 = 0x04;
const CHARGER_MAINCTL: u8 = 0x06;
const CHARGER_SYSSTAT: u8 = 0x08;
const CHARGER_FAULT: u8 = 0x09;

bitfield! {
    struct ChargerMainControl(pub [u8]);
    bool, fet_dis, set_fet_dis: 5;
}

bitfield! {
    struct ChargerSystemStatus([u8]);
    bool, thermal, _: 0;
    bool, power_good, _: 1;
    u8, charge_status, _: 4, 3;
}

bitfield! {
    struct ChargerFault([u8]);
    u8, fault, _: 5, 0;
}

bitfield! {
    struct ChargerVoltage([u8]);
    u8, vbat_reg, _: 7, 2;
}

fn delay_us(us: u32) {
    // The firmware runs at 288 MHz.
    cortex_m::asm::delay(us.saturating_mul(288));
}

fn scl_high() {
    unsafe { spl_gpio_set(GPIO_C, SCL_PIN) }
}

fn scl_low() {
    unsafe { spl_gpio_reset(GPIO_C, SCL_PIN) }
}

fn sda_high() {
    unsafe { spl_gpio_set(GPIO_C, SDA_PIN) }
}

fn sda_low() {
    unsafe { spl_gpio_reset(GPIO_C, SDA_PIN) }
}

fn sda_read() -> bool {
    unsafe { spl_gpio_read(GPIO_C) & SDA_PIN != 0 }
}

fn scl_read() -> bool {
    unsafe { spl_gpio_read(GPIO_C) & SCL_PIN != 0 }
}

/// Waits for a slave to release SCL after the master drives it high.
///
/// The AW32001E stretches SCL during register writes; without this wait the
/// bus is left mid-byte and the following gauge reads all NACK.
fn wait_scl_high() -> bool {
    for _ in 0..1_000_000 {
        if scl_read() {
            return true;
        }
    }
    false
}

fn bus_init() {
    unsafe {
        crm_periph_clock_enable(CRM_GPIOC_PERIPH_CLOCK, 1);
        spl_gpio_output_init(GPIO_C, SCL_PIN | SDA_PIN, 1, GPIO_PULL_UP);
        spl_gpio_set(GPIO_C, SCL_PIN | SDA_PIN);
    }
}

fn bus_recover() {
    if sda_read() {
        return;
    }
    for _ in 0..9 {
        scl_low();
        delay_us(5);
        scl_high();
        delay_us(5);
    }
    i2c_stop();
}

fn i2c_start() -> bool {
    sda_high();
    delay_us(2);
    scl_high();
    if !wait_scl_high() {
        return false;
    }
    delay_us(2);
    sda_low();
    delay_us(2);
    scl_low();
    delay_us(2);
    true
}

fn i2c_stop() {
    sda_low();
    delay_us(2);
    scl_high();
    let _ = wait_scl_high();
    delay_us(2);
    sda_high();
    delay_us(2);
}

fn i2c_write_byte(byte: u8) -> bool {
    for bit in 0..8 {
        if byte & (0x80 >> bit) != 0 {
            sda_high();
        } else {
            sda_low();
        }
        delay_us(2);
        scl_high();
        if !wait_scl_high() {
            scl_low();
            return false;
        }
        delay_us(5);
        scl_low();
        delay_us(2);
    }
    sda_high();
    delay_us(2);
    scl_high();
    if !wait_scl_high() {
        scl_low();
        return false;
    }
    delay_us(5);
    let ack = !sda_read();
    scl_low();
    delay_us(2);
    ack
}

fn i2c_read_byte(ack: bool) -> Option<u8> {
    sda_high();
    let mut value = 0u8;
    for _ in 0..8 {
        delay_us(2);
        scl_high();
        if !wait_scl_high() {
            return None;
        }
        delay_us(5);
        value = (value << 1) | sda_read() as u8;
        scl_low();
        delay_us(2);
    }
    if ack {
        sda_low();
    } else {
        sda_high();
    }
    delay_us(2);
    scl_high();
    if !wait_scl_high() {
        return None;
    }
    delay_us(5);
    scl_low();
    delay_us(2);
    sda_high();
    Some(value)
}

fn write_then_read(address: u8, command: u8, out: &mut [u8]) -> bool {
    /* The BQ27427 needs a settle time after the command byte before the
     * repeated start; the upstream I2C_BufferRead waits 600 us here. */
    delay_us(600);
    if !i2c_start() {
        return false;
    }
    if !i2c_write_byte(address << 1) {
        i2c_stop();
        return false;
    }
    if !i2c_write_byte(command) {
        i2c_stop();
        return false;
    }
    if !i2c_start() {
        i2c_stop();
        return false;
    }
    if !i2c_write_byte((address << 1) | 1) {
        i2c_stop();
        return false;
    }
    for index in 0..out.len() {
        let Some(byte) = i2c_read_byte(index + 1 < out.len()) else {
            i2c_stop();
            return false;
        };
        out[index] = byte;
    }
    i2c_stop();
    true
}

fn write_reg(address: u8, register: u8, value: u8) -> bool {
    delay_us(600);
    if !i2c_start() {
        return false;
    }
    if !i2c_write_byte(address << 1) {
        i2c_stop();
        return false;
    }
    if !i2c_write_byte(register) {
        i2c_stop();
        return false;
    }
    if !i2c_write_byte(value) {
        i2c_stop();
        return false;
    }
    i2c_stop();
    true
}

/// Applies the upstream charger profile and enables charging.
///
/// The AW32001E can come up with CEB set (charging disabled). The gauge is
/// powered from the pack, so a flat pack also means a silent gauge. The
/// register values match `bwm_detect_and_init()` in the reference firmware.
fn charger_init() {
    let Some(reg01) = charger_read(0x01) else {
        return;
    };
    let mut enabled = false;
    if reg01 & (1 << 3) != 0 {
        enabled = write_reg(CHARGER_ADDRESS, 0x01, reg01 & !(1 << 3));
    }
    let _ = write_reg(CHARGER_ADDRESS, 0x02, 0x1f); // 256 mA charge current
    let _ = write_reg(CHARGER_ADDRESS, 0x03, 0xe1); // 3 A discharge current
    let _ = write_reg(CHARGER_ADDRESS, 0x05, 0x1a); // safety timer disabled
    let _ = write_reg(CHARGER_ADDRESS, 0x0b, 0x6b); // 11 mA pre-charge
    if enabled {
        crate::board::delay_ms(200);
    }
    crate::board::delay_ms(500);
}

fn gauge_probe() -> bool {
    delay_us(600);
    if !i2c_start() {
        return false;
    }
    let ack = i2c_write_byte(GAUGE_ADDRESS << 1);
    i2c_stop();
    ack
}

fn gauge_read16_stage(command: u8) -> (Option<u16>, u8) {
    delay_us(600);
    if !i2c_start() {
        return (None, 0);
    }
    if !i2c_write_byte(GAUGE_ADDRESS << 1) {
        i2c_stop();
        return (None, 0);
    }
    if !i2c_write_byte(command) {
        i2c_stop();
        return (None, 1);
    }
    if !i2c_start() {
        i2c_stop();
        return (None, 2);
    }
    if !i2c_write_byte((GAUGE_ADDRESS << 1) | 1) {
        i2c_stop();
        return (None, 2);
    }
    let Some(low) = i2c_read_byte(true) else {
        i2c_stop();
        return (None, 2);
    };
    let Some(high) = i2c_read_byte(false) else {
        i2c_stop();
        return (None, 2);
    };
    i2c_stop();
    (Some(u16::from_le_bytes([low, high])), 3)
}

fn gauge_read16_retry(command: u8) -> (Option<u16>, u8) {
    let mut stage = 0;
    for _ in 0..3 {
        let (value, current) = gauge_read16_stage(command);
        stage = current;
        if value.is_some() {
            return (value, stage);
        }
        crate::board::delay_ms(10);
    }
    (None, stage)
}

fn charger_read(register: u8) -> Option<u8> {
    let mut data = [0u8; 1];
    if write_then_read(CHARGER_ADDRESS, register, &mut data) {
        Some(data[0])
    } else {
        None
    }
}

/// Reads one battery snapshot from the gauge and the charger.
pub fn read_status() -> BatteryStatus {
    bus_init();
    bus_recover();
    crate::board::delay_ms(2);

    let mut status = BatteryStatus::default();
    if gauge_probe() {
        status.flags |= 0x08;
    }
    if !CHARGER_READY.load(Ordering::Relaxed) {
        charger_init();
        CHARGER_READY.store(true, Ordering::Relaxed);
    }

    /* REG09 is read-on-clear: the first read is the latched history, the
     * second is the live fault state. */
    if let Some(mainctl) = charger_read(CHARGER_MAINCTL) {
        status.flags |= 0x02;
        /* A BWM left in shipping mode keeps the VMIX/charge path off, which
         * also leaves the battery gauge unpowered. Clear FET_DIS and give the
         * gauge time to come up, like the upstream charger kick. */
        let mut control = ChargerMainControl([mainctl]);
        if control.fet_dis() {
            status.flags |= 0x04;
            control.set_fet_dis(false);
            if write_reg(CHARGER_ADDRESS, CHARGER_MAINCTL, control.0[0]) {
                crate::board::delay_ms(100);
            }
        }
        if charger_read(CHARGER_FAULT).is_some() {
            if let Some(fault) = charger_read(CHARGER_FAULT) {
                status.charger_fault = ChargerFault([fault]).fault();
            }
            if let Some(sysstat) = charger_read(CHARGER_SYSSTAT) {
                status.sysstat = sysstat;
                let bits = ChargerSystemStatus([sysstat]);
                status.charge_status = bits.charge_status();
                if bits.power_good() {
                    status.flags |= 0x10;
                }
                if bits.thermal() {
                    status.flags |= 0x20;
                }
            }
            if let Some(reg) = charger_read(CHARGER_VCHG) {
                status.vchg_mv = 3600 + 15 * u16::from(ChargerVoltage([reg]).vbat_reg());
            }
        }
    }

    bus_recover();
    crate::board::delay_ms(10);
    status.gauge_stage = 3;
    let (soc, stage) = gauge_read16_retry(GAUGE_SOC);
    status.gauge_stage = status.gauge_stage.min(stage);
    let (voltage, stage) = gauge_read16_retry(GAUGE_VOLTAGE);
    status.gauge_stage = status.gauge_stage.min(stage);
    if let (Some(soc), Some(voltage)) = (soc, voltage) {
        status.soc_pct = soc;
        status.voltage_mv = voltage;
        let (remaining, stage) = gauge_read16_retry(GAUGE_REMAINING);
        status.gauge_stage = status.gauge_stage.min(stage);
        if let Some(remaining) = remaining {
            status.remaining_mah = remaining;
        }
        let (temp, stage) = gauge_read16_retry(GAUGE_TEMP);
        status.gauge_stage = status.gauge_stage.min(stage);
        if let Some(temp) = temp {
            status.temp_c10 = (temp as i16) - 2732;
        }
        let (current, stage) = gauge_read16_retry(GAUGE_CURRENT);
        status.gauge_stage = status.gauge_stage.min(stage);
        if let Some(current) = current {
            status.current_ma = current as i16;
        }
        let (full, stage) = gauge_read16_retry(GAUGE_FULL_CHARGE);
        status.gauge_stage = status.gauge_stage.min(stage);
        if let Some(full) = full {
            status.full_charge_mah = full;
        }
        status.flags |= 0x01;
    }

    status
}
