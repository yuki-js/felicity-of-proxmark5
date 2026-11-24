//! FPGA SSC diagnostics: one DMA capture window in a selected FPGA mode and
//! the sample extraction that the host command reports.

use at32_spl_sys::{
    DmaInitType, crm_periph_clock_enable, dma_init, dma_reset, dmamux_enable, dmamux_init,
};
use core::ffi::c_void;
use core::sync::atomic::{AtomicU16, Ordering};

use crate::bitstream::load;
use crate::board::{board_fpga_pins_init, board_fpga_spi_init};
use crate::transport::{
    FPGA_CMD_SET_CONFREG, FPGA_HF_ISO18092_FLAG_NOMOD, FPGA_HF_ISO18092_FLAG_PROBE,
    FPGA_HF_ISO18092_FLAG_READER, FPGA_MAJOR_MODE_HF_ISO18092, FPGA_MAJOR_MODE_HF_SNIFF,
    FPGA_MAJOR_MODE_OFF, cmd_send,
};
use crate::vendor::{
    CRM_DMA1_PERIPH_CLOCK, DMA_CHANNEL_CTRL, DMA_CHANNEL_CTRL_CHEN, DMA_CHANNEL_DTCNT, DMA_CLR,
    DMA_DATA_WIDTH_BYTE, DMA_DATA_WIDTH_HALFWORD, DMA_PRIORITY_HIGH, DMA_STS, DMA1_BASE,
    DMA1_CHANNEL1_BASE, DMA1_FDT1_FLAG, DMA1MUX_CHANNEL1_BASE, DMAMUX_DMAREQ_ID_SPI4_RX, SPL_TRUE,
    SSC_DT, reg_read, reg_write,
};

/// `PM5_FPGA_SSC_*` mode numbers: 0 is HF reader, 1 sniff, 2 probe, 3 listen.
const PM5_FPGA_SSC_SNIFF: u8 = 1;
const PM5_FPGA_SSC_PROBE: u8 = 2;
const PM5_FPGA_SSC_LISTEN: u8 = 3;

const SSC_CAPTURE_BYTES: usize = 4096;

static SSC_DMA_TOTAL_UNITS: AtomicU16 = AtomicU16::new(0);

// `void board_delay_ms(uint32_t ms)` from `shim/board.h`, implemented in
// pm5-system.
unsafe extern "C" {
    fn board_delay_ms(ms: u32);
}

/// Configures DMA1 channel 1 to receive SSC words into `buf`.
///
/// `width` is the SSC word width in bytes; the DMA unit counter and the
/// transfer widths follow it.
fn dma_rx_start(buf: *mut u8, len_bytes: u16, width: u8) {
    let units = len_bytes / u16::from(width);

    unsafe {
        crm_periph_clock_enable(CRM_DMA1_PERIPH_CLOCK, SPL_TRUE);
        dmamux_enable(DMA1_BASE as *mut c_void, SPL_TRUE);
        dma_reset(DMA1_CHANNEL1_BASE as *mut c_void);
    }

    /* Every `dma_init_type` field is set below, so the vendor
     * `dma_default_para_init` call has nothing left to do. */
    let mut init = DmaInitType {
        peripheral_base_addr: SSC_DT as u32,
        memory_base_addr: buf as u32,
        direction: 0, /* DMA_DIR_PERIPHERAL_TO_MEMORY */
        buffer_size: units,
        peripheral_inc_enable: 0,
        memory_inc_enable: SPL_TRUE as u8,
        peripheral_data_width: if width == 2 {
            DMA_DATA_WIDTH_HALFWORD
        } else {
            DMA_DATA_WIDTH_BYTE
        },
        memory_data_width: if width == 2 {
            DMA_DATA_WIDTH_HALFWORD
        } else {
            DMA_DATA_WIDTH_BYTE
        },
        loop_mode_enable: 0,
        priority: DMA_PRIORITY_HIGH,
    };

    SSC_DMA_TOTAL_UNITS.store(units, Ordering::Relaxed);

    unsafe {
        dma_init(DMA1_CHANNEL1_BASE as *mut c_void, &mut init);
        dmamux_init(
            DMA1MUX_CHANNEL1_BASE as *mut c_void,
            DMAMUX_DMAREQ_ID_SPI4_RX,
        );
    }

    reg_write(DMA_CLR, DMA1_FDT1_FLAG);
    let ctrl = reg_read(DMA_CHANNEL_CTRL);
    reg_write(DMA_CHANNEL_CTRL, ctrl | DMA_CHANNEL_CTRL_CHEN);
}

/// Reads one byte that the DMA wrote into the capture buffer.
///
/// The byte is volatile because the DMA engine changes the buffer without a
/// Rust write, so the compiler must not assume the zeroed contents survive.
#[inline(always)]
fn dma_byte(buf: &[u8], index: usize) -> u8 {
    unsafe { core::ptr::read_volatile(buf.as_ptr().add(index)) }
}

/// Picks the first 16-bit sample whose peak is farthest from the window mean
/// and backs up eight samples.
fn sniffer_window_offset(buf: &[u8], units: u16) -> u16 {
    let units = usize::from(units).min(buf.len() / 2);
    if units == 0 {
        return 0;
    }

    let mut sum = 0u32;
    for i in 0..units {
        sum += u32::from(dma_byte(buf, i * 2).max(dma_byte(buf, i * 2 + 1)));
    }
    let average = (sum / units as u32) as u8;

    let mut best = 0usize;
    let mut best_delta = -1i32;
    for i in 0..units {
        let value = i32::from(dma_byte(buf, i * 2).max(dma_byte(buf, i * 2 + 1)));
        let delta = (value - i32::from(average)).abs();
        if delta > best_delta {
            best_delta = delta;
            best = i;
        }
    }

    if best > 8 { ((best - 8) * 2) as u16 } else { 0 }
}

/// Runs one SSC capture. Returns `(captured, remaining)` and fills `sample`.
pub fn ssc_test(mode: u8, sample: &mut [u8; 32]) -> Option<(u16, u16)> {
    let width: u8 = if mode == PM5_FPGA_SSC_SNIFF { 2 } else { 1 };
    let mut buf = [0u8; SSC_CAPTURE_BYTES];

    if !load() {
        return None;
    }

    board_fpga_pins_init();
    board_fpga_spi_init(width);

    let (conf_word, wait_ms) = match mode {
        PM5_FPGA_SSC_SNIFF => (FPGA_MAJOR_MODE_HF_SNIFF, 100u32),
        PM5_FPGA_SSC_PROBE => (
            FPGA_MAJOR_MODE_HF_ISO18092
                | FPGA_HF_ISO18092_FLAG_READER
                | FPGA_HF_ISO18092_FLAG_NOMOD
                | FPGA_HF_ISO18092_FLAG_PROBE,
            100,
        ),
        /* Target mode: no reader field, modulation disabled, demodulate the
         * external reader's field. */
        PM5_FPGA_SSC_LISTEN => (
            FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_NOMOD,
            20,
        ),
        _ => (
            FPGA_MAJOR_MODE_HF_ISO18092
                | FPGA_HF_ISO18092_FLAG_READER
                | FPGA_HF_ISO18092_FLAG_NOMOD,
            20,
        ),
    };

    cmd_send(FPGA_CMD_SET_CONFREG, conf_word);
    unsafe { board_delay_ms(wait_ms) };

    dma_rx_start(buf.as_mut_ptr(), SSC_CAPTURE_BYTES as u16, width);

    for _ in 0..200 {
        if reg_read(DMA_STS) & DMA1_FDT1_FLAG != 0 {
            break;
        }
        unsafe { board_delay_ms(1) };
    }

    let remaining_units = (reg_read(DMA_CHANNEL_DTCNT) & 0xFFFF) as u16;
    let total_units = SSC_DMA_TOTAL_UNITS.load(Ordering::Relaxed);
    let captured = total_units
        .wrapping_sub(remaining_units)
        .wrapping_mul(u16::from(width));
    let remaining = remaining_units.wrapping_mul(u16::from(width));

    let mut sample_offset = 0usize;
    if mode == PM5_FPGA_SSC_SNIFF && total_units > 0 {
        sample_offset = usize::from(sniffer_window_offset(&buf, total_units));
    } else if mode == PM5_FPGA_SSC_LISTEN {
        for i in 0..buf.len() {
            if dma_byte(&buf, i) != 0 {
                sample_offset = i;
                break;
            }
        }
    }
    sample_offset = sample_offset.min(buf.len() - sample.len());
    for (i, slot) in sample.iter_mut().enumerate() {
        *slot = dma_byte(&buf, sample_offset + i);
    }

    let ctrl = reg_read(DMA_CHANNEL_CTRL);
    reg_write(DMA_CHANNEL_CTRL, ctrl & !DMA_CHANNEL_CTRL_CHEN);
    cmd_send(FPGA_CMD_SET_CONFREG, FPGA_MAJOR_MODE_OFF);

    Some((captured, remaining))
}
