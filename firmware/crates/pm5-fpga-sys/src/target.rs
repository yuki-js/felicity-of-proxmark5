//! ISO18092 target (card) mode: listen, read the demodulated SSC bytes, and
//! answer by load modulation at a chosen TMR2 clock slot.

use crate::transport::{
    FPGA_CMD_SET_CONFREG, FPGA_HF_ISO18092_FLAG_NOMOD, FPGA_MAJOR_MODE_HF_ISO18092,
    FPGA_MAJOR_MODE_OFF, cmd_send, hf_setup, ssc_clock_start, ssc_tx_byte,
};
use crate::vendor::{SPI_STS_RDBF, SSC_DT, SSC_STS, TMR2_CVAL, reg_read};

/// Starts ISO18092 target listen mode without driving our own field.
pub fn target_start() -> bool {
    if !hf_setup() {
        return false;
    }

    /* Listen to the external reader's field without driving our own. */
    cmd_send(
        FPGA_CMD_SET_CONFREG,
        FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_NOMOD,
    );
    ssc_clock_start();

    while reg_read(SSC_STS) & SPI_STS_RDBF != 0 {
        let _ = reg_read(SSC_DT);
    }
    true
}

/// Reads one demodulated SSC byte and the TMR2 clock at the read.
pub fn target_read() -> Option<(u8, u32)> {
    if reg_read(SSC_STS) & SPI_STS_RDBF == 0 {
        return None;
    }
    let value = reg_read(SSC_DT) as u8;
    Some((value, reg_read(TMR2_CVAL)))
}

/// Returns the current TMR2 clock in SSC bit ticks.
pub fn target_clock() -> u32 {
    reg_read(TMR2_CVAL)
}

/// Waits until `start_clock` and sends the target response by load modulation.
pub fn target_send_at(start_clock: u32, tx: &[u8]) -> bool {
    if tx.is_empty() || tx.len() > u16::MAX as usize {
        return false;
    }

    /* Align the first preamble byte to an SSC byte boundary, as the upstream
     * reader does, then wait for the slot. */
    let start_clock = (start_clock & !7) + 8;

    /* Modulation enabled, reader power off: load modulation of the external
     * reader's field. */
    cmd_send(FPGA_CMD_SET_CONFREG, FPGA_MAJOR_MODE_HF_ISO18092);

    for i in 0..20_000_000u32 {
        if (reg_read(TMR2_CVAL).wrapping_sub(start_clock) as i32) >= 0 {
            break;
        }
        if i == 19_999_999 {
            return false;
        }
    }

    for &byte in tx {
        if ssc_tx_byte(byte) != 0 {
            cmd_send(FPGA_CMD_SET_CONFREG, FPGA_MAJOR_MODE_OFF);
            return false;
        }
    }

    cmd_send(
        FPGA_CMD_SET_CONFREG,
        FPGA_MAJOR_MODE_HF_ISO18092 | FPGA_HF_ISO18092_FLAG_NOMOD,
    );

    while reg_read(SSC_STS) & SPI_STS_RDBF != 0 {
        let _ = reg_read(SSC_DT);
    }
    true
}

/// Stops target mode and turns the FPGA off.
pub fn target_stop() {
    cmd_send(FPGA_CMD_SET_CONFREG, FPGA_MAJOR_MODE_OFF);
}
