#ifndef PM5_FPGA_SSC_H
#define PM5_FPGA_SSC_H

/* The FPGA SSC command, DMA capture, and HF field sequencing moved to Rust in
 * src/lib.rs. The remaining C in fpga_ssc.c only checks the vendor register
 * layout that the Rust volatile MMIO depends on. */

#endif
