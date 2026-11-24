#include "fpga_ssc.h"

#include <stddef.h>

#include "at32f435_437_dma.h"
#include "at32f435_437_spi.h"
#include "at32f435_437_tmr.h"

/* The FPGA SSC and HF sequencing live in Rust (src/lib.rs). The Rust code
 * reaches the SPI, DMA, and TMR registers with volatile MMIO, so this file
 * keeps compile-time checks that the register bases, register offsets, and
 * flag masks it uses still match the vendor headers. */

/* Bases from at32f435_437.h. */
_Static_assert(SPI3_BASE == 0x40003C00u, "SPI3 base");
_Static_assert(SPI4_BASE == 0x40013400u, "SPI4 base");
_Static_assert(TMR2_BASE == 0x40000000u, "TMR2 base");
_Static_assert(DMA1_CHANNEL1_BASE == 0x40026408u, "DMA1 channel 1 base");
_Static_assert(DMA1MUX_CHANNEL1_BASE == 0x40026504u, "DMA1 mux channel 1 base");

/* Register offsets inside the vendor structs. */
_Static_assert(offsetof(spi_type, ctrl1) == 0x00, "spi_type ctrl1 offset");
_Static_assert(offsetof(spi_type, sts) == 0x08, "spi_type sts offset");
_Static_assert(offsetof(spi_type, dt) == 0x0C, "spi_type dt offset");
_Static_assert(offsetof(tmr_type, cval) == 0x24, "tmr_type cval offset");
_Static_assert(offsetof(dma_type, sts) == 0x00, "dma_type sts offset");
_Static_assert(offsetof(dma_type, clr) == 0x04, "dma_type clr offset");
_Static_assert(offsetof(dma_channel_type, ctrl) == 0x00,
               "dma_channel_type ctrl offset");
_Static_assert(offsetof(dma_channel_type, dtcnt) == 0x04,
               "dma_channel_type dtcnt offset");

/* Flag and enum values from the vendor headers. The bit positions of the
 * bitfields (spien at ctrl1 bit 6, chen at ctrl bit 0) are fixed by the
 * vendor struct comments. */
_Static_assert(SPI_I2S_RDBF_FLAG == 0x0001u, "SPI_I2S_RDBF_FLAG");
_Static_assert(SPI_I2S_TDBE_FLAG == 0x0002u, "SPI_I2S_TDBE_FLAG");
_Static_assert(SPI_I2S_BF_FLAG == 0x0080u, "SPI_I2S_BF_FLAG");
_Static_assert(DMA1_FDT1_FLAG == 0x00000002u, "DMA1_FDT1_FLAG");
_Static_assert(DMAMUX_DMAREQ_ID_SPI4_RX == 0x6A, "DMAMUX_DMAREQ_ID_SPI4_RX");
_Static_assert(DMA_DIR_PERIPHERAL_TO_MEMORY == 0x0000,
               "DMA_DIR_PERIPHERAL_TO_MEMORY");
_Static_assert(DMA_PRIORITY_HIGH == 0x02, "DMA_PRIORITY_HIGH");
_Static_assert(DMA_PERIPHERAL_DATA_WIDTH_BYTE == 0x00, "DMA peripheral byte");
_Static_assert(DMA_PERIPHERAL_DATA_WIDTH_HALFWORD == 0x01,
               "DMA peripheral halfword");
_Static_assert(DMA_MEMORY_DATA_WIDTH_BYTE == 0x00, "DMA memory byte");
_Static_assert(DMA_MEMORY_DATA_WIDTH_HALFWORD == 0x01, "DMA memory halfword");
