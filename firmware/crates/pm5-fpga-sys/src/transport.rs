//! The FPGA command channel and the HF reader transport: field on/off, the
//! SSC transmit and capture path, and the PWM low-count.

use at32_spl_sys::{
    GPIO_A, GPIO_B, GPIO_PULL_NONE, TmrInputConfigType, crm_periph_clock_enable, spl_gpio_mux,
    spl_gpio_mux_init, spl_gpio_reset, spl_gpio_set, tmr_32_bit_function_enable, tmr_base_init,
    tmr_cnt_dir_set, tmr_counter_enable, tmr_input_channel_init, tmr_sub_mode_select,
    tmr_trigger_input_select,
};
use core::ffi::c_void;
use core::sync::atomic::{AtomicU16, Ordering};

use crate::bitstream::load;
use crate::board::{CMD_CS, board_fpga_pins_init, board_fpga_spi_init};
use crate::vendor::{
    CRM_GPIOB_PERIPH_CLOCK, CRM_TMR2_PERIPH_CLOCK, SPI_CTRL1_SPIEN, SPI_STS_BF, SPI_STS_RDBF,
    SPI_STS_TDBE, SPI3_DT, SPI3_STS, SPL_TRUE, SSC_CTRL1, SSC_DT, SSC_STS,
    TMR_CC_CHANNEL_MAPPED_DIRECT, TMR_CHANNEL_INPUT_DIV_1, TMR_COUNT_UP, TMR_INPUT_RISING_EDGE,
    TMR_SELECT_CHANNEL_2, TMR_SUB_EXTERNAL_CLOCK_MODE_A, TMR_SUB_INPUT_SEL_C2DF2, TMR2_BASE,
    TMR2_CVAL, reg_read, reg_write,
};

pub(crate) const FPGA_CMD_SET_CONFREG: u16 = 1 << 12;
pub(crate) const FPGA_CMD_SET_PWR_PWM_LOW_COUNT: u16 = 4 << 12;
pub(crate) const FPGA_MAJOR_MODE_HF_SNIFF: u16 = 3 << 6;
pub(crate) const FPGA_MAJOR_MODE_HF_ISO18092: u16 = 4 << 6;
pub(crate) const FPGA_MAJOR_MODE_OFF: u16 = 7 << 6;
pub(crate) const FPGA_HF_ISO18092_FLAG_NOMOD: u16 = 1;
pub(crate) const FPGA_HF_ISO18092_FLAG_READER: u16 = 4;
pub(crate) const FPGA_HF_ISO18092_FLAG_PROBE: u16 = 8;

/// Upper bound for the byte-at-a-time transceive capture loop. The caller's
/// buffer length decides when the RF response window ends; this cap only
/// stops the loop if the SSC stops clocking.
const SSC_TRANSCEIVE_TIMEOUT_ITERS: u32 = 50_000_000;

/// Cached PM5 BOOST PWM low-count (12 bits). The Rust system owns the policy
/// default and runtime calibration; 0x800 is the FPGA reset value.
static HF_PWM_DUTY: AtomicU16 = AtomicU16::new(0x800);

/// Writes one 16-bit command/data word to the SPI3 command master.
///
/// The command SPI shares its pins with the JTAG loader, so the SSC is
/// disabled while the word goes out. The chip select is PA15.
pub(crate) fn cmd_send(command: u16, value: u16) {
    let ctrl1 = reg_read(SSC_CTRL1);
    reg_write(SSC_CTRL1, ctrl1 & !SPI_CTRL1_SPIEN);

    unsafe { spl_gpio_reset(GPIO_A, CMD_CS) };
    while reg_read(SPI3_STS) & SPI_STS_TDBE == 0 {}
    reg_write(SPI3_DT, u32::from(command | value));
    while reg_read(SPI3_STS) & SPI_STS_BF != 0 {}
    unsafe { spl_gpio_set(GPIO_A, CMD_CS) };

    let ctrl1 = reg_read(SSC_CTRL1);
    reg_write(SSC_CTRL1, ctrl1 | SPI_CTRL1_SPIEN);
}

/// Clocks TMR2 from PB3, the FPGA SSC clock, in external clock mode A.
pub(crate) fn ssc_clock_start() {
    const PB3: u32 = 1 << 3;

    unsafe {
        crm_periph_clock_enable(CRM_GPIOB_PERIPH_CLOCK, SPL_TRUE);
        crm_periph_clock_enable(CRM_TMR2_PERIPH_CLOCK, SPL_TRUE);

        spl_gpio_mux_init(GPIO_B, PB3, GPIO_PULL_NONE);
        spl_gpio_mux(GPIO_B, 3, 1);

        let mut input = TmrInputConfigType {
            input_channel_select: TMR_SELECT_CHANNEL_2,
            input_polarity_select: TMR_INPUT_RISING_EDGE,
            input_mapped_select: TMR_CC_CHANNEL_MAPPED_DIRECT,
            input_filter_value: 0,
        };
        tmr_input_channel_init(
            TMR2_BASE as *mut c_void,
            &mut input,
            TMR_CHANNEL_INPUT_DIV_1,
        );
        tmr_trigger_input_select(TMR2_BASE as *mut c_void, TMR_SUB_INPUT_SEL_C2DF2);
        tmr_sub_mode_select(TMR2_BASE as *mut c_void, TMR_SUB_EXTERNAL_CLOCK_MODE_A);
        tmr_32_bit_function_enable(TMR2_BASE as *mut c_void, SPL_TRUE);
        tmr_base_init(TMR2_BASE as *mut c_void, u32::MAX - 1, 0);
        tmr_cnt_dir_set(TMR2_BASE as *mut c_void, TMR_COUNT_UP);
        tmr_counter_enable(TMR2_BASE as *mut c_void, SPL_TRUE);
    }
}

/// Returns the current TMR2 count in SSC bit ticks.
fn ssc_clock_get() -> u32 {
    reg_read(TMR2_CVAL)
}

/// Loads the bitstream, configures the pins and SPI, and sends the PWM count.
pub(crate) fn hf_setup() -> bool {
    if !load() {
        return false;
    }

    board_fpga_pins_init();
    board_fpga_spi_init(1);
    cmd_send(
        FPGA_CMD_SET_PWR_PWM_LOW_COUNT,
        HF_PWM_DUTY.load(Ordering::Relaxed),
    );
    true
}

/// Initialises the HF pins, command SPI, and SSC.
pub fn hf_init() -> bool {
    hf_setup()
}

/// Sends one SSC transmit byte, MSB-first on the LSB-first SSC.
///
/// Returns 0 when the byte went out, -1 when the transmit buffer never became
/// empty.
pub(crate) fn ssc_tx_byte(value: u8) -> i32 {
    for _ in 0..1_000_000u32 {
        if reg_read(SSC_STS) & SPI_STS_TDBE != 0 {
            /* The frame is MSB-first while the SSC is configured LSB-first. */
            reg_write(SSC_DT, u32::from(value.reverse_bits()));
            return 0;
        }
    }
    -1
}

/// Turns the HF field on without modulation and starts the SSC clock.
pub fn hf_field_on() -> bool {
    if !hf_setup() {
        return false;
    }

    /* Field on without modulation while the card powers up. The caller waits
     * for the card startup time before starting the transaction. */
    cmd_send(
        FPGA_CMD_SET_CONFREG,
        FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_READER | FPGA_HF_ISO18092_FLAG_NOMOD,
    );
    ssc_clock_start();
    true
}

/// Sends a complete ISO18092 request and captures the raw SSC reply.
///
/// The caller supplies the preamble, the frame, and any trailing bytes. This
/// function only moves the bytes through the SSC. A successful transaction
/// with no card answer returns `Some(0)`.
pub fn hf_transceive(tx: &[u8], rx: &mut [u8]) -> Option<usize> {
    if tx.is_empty()
        || tx.len() > u16::MAX as usize
        || rx.is_empty()
        || rx.len() > u16::MAX as usize
    {
        return None;
    }
    let max_len = rx.len();

    cmd_send(
        FPGA_CMD_SET_CONFREG,
        FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_READER,
    );

    let target = (ssc_clock_get() & !7) + 8;
    for _ in 0..1_000_000u32 {
        if ssc_clock_get() >= target {
            break;
        }
    }

    for &byte in tx {
        if ssc_tx_byte(byte) != 0 {
            cmd_send(FPGA_CMD_SET_CONFREG, FPGA_MAJOR_MODE_OFF);
            return None;
        }
    }

    cmd_send(
        FPGA_CMD_SET_CONFREG,
        FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_READER | FPGA_HF_ISO18092_FLAG_NOMOD,
    );

    if reg_read(SSC_STS) & SPI_STS_RDBF != 0 {
        let _ = reg_read(SSC_DT);
    }

    let mut captured = 0;
    for _ in 0..SSC_TRANSCEIVE_TIMEOUT_ITERS {
        if captured >= max_len {
            break;
        }
        if reg_read(SSC_STS) & SPI_STS_RDBF == 0 {
            continue;
        }
        rx[captured] = reg_read(SSC_DT) as u8;
        captured += 1;
    }

    Some(captured)
}

/// Turns the HF field off.
pub fn hf_field_off() {
    cmd_send(FPGA_CMD_SET_CONFREG, FPGA_MAJOR_MODE_OFF);
}

/// Sets the PM5 BOOST PWM low-count (12 bits).
pub fn hf_set_pwm(duty: u16) -> bool {
    /* Cache the caller's value; hf_setup sends it on every reconfiguration. */
    HF_PWM_DUTY.store(duty & 0x0FFF, Ordering::Relaxed);
    hf_setup()
}
