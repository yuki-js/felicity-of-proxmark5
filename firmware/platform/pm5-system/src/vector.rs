//! AT32F435 external interrupt vector table.
//!
//! `cortex-m-rt`'s `link.x` refers to the `__INTERRUPTS` symbol and places it
//! in `.vector_table.interrupts`. The AT32F435 has 115 external interrupt
//! slots (IRQ 0 to 114). Each slot names a handler symbol; `device.x` in
//! `pm5-firmware` provides every name as a weak alias for `DefaultHandler`,
//! so a handler can be added by defining the same name.
//!
//! The names come from the AT32F435 `IRQn_Type` in
//! `platform/at32-spl-sys/vendor/at32_sys/cmsis/cm4/device_support/at32f435_437.h`
//! and match the vendor `startup_at32f435_437.s`. The AT32F435 has no EMAC,
//! so IRQ 61 and 62 are reserved.

/// One entry in the external interrupt vector table.
///
/// A handler is a plain function pointer. The vendor startup file writes zero
/// into a slot without an interrupt, so a reserved entry keeps a `usize`.
#[allow(dead_code)]
#[repr(C)]
pub union Vector {
    handler: unsafe extern "C" fn(),
    reserved: usize,
}

impl Vector {
    /// A slot that dispatches to the named handler.
    const fn handler(handler: unsafe extern "C" fn()) -> Self {
        Self { handler }
    }

    /// A slot without an interrupt, which the vendor startup file leaves zero.
    const RESERVED: Self = Self { reserved: 0 };
}

unsafe extern "C" {
    fn WWDT_IRQHandler();
    fn PVM_IRQHandler();
    fn TAMP_STAMP_IRQHandler();
    fn ERTC_WKUP_IRQHandler();
    fn FLASH_IRQHandler();
    fn CRM_IRQHandler();
    fn EXINT0_IRQHandler();
    fn EXINT1_IRQHandler();
    fn EXINT2_IRQHandler();
    fn EXINT3_IRQHandler();
    fn EXINT4_IRQHandler();
    fn EDMA_Stream1_IRQHandler();
    fn EDMA_Stream2_IRQHandler();
    fn EDMA_Stream3_IRQHandler();
    fn EDMA_Stream4_IRQHandler();
    fn EDMA_Stream5_IRQHandler();
    fn EDMA_Stream6_IRQHandler();
    fn EDMA_Stream7_IRQHandler();
    fn ADC1_2_3_IRQHandler();
    fn CAN1_TX_IRQHandler();
    fn CAN1_RX0_IRQHandler();
    fn CAN1_RX1_IRQHandler();
    fn CAN1_SE_IRQHandler();
    fn EXINT9_5_IRQHandler();
    fn TMR1_BRK_TMR9_IRQHandler();
    fn TMR1_OVF_TMR10_IRQHandler();
    fn TMR1_TRG_HALL_TMR11_IRQHandler();
    fn TMR1_CH_IRQHandler();
    fn TMR2_GLOBAL_IRQHandler();
    fn TMR3_GLOBAL_IRQHandler();
    fn TMR4_GLOBAL_IRQHandler();
    fn I2C1_EVT_IRQHandler();
    fn I2C1_ERR_IRQHandler();
    fn I2C2_EVT_IRQHandler();
    fn I2C2_ERR_IRQHandler();
    fn SPI1_IRQHandler();
    fn SPI2_I2S2EXT_IRQHandler();
    fn USART1_IRQHandler();
    fn USART2_IRQHandler();
    fn USART3_IRQHandler();
    fn EXINT15_10_IRQHandler();
    fn ERTCAlarm_IRQHandler();
    fn OTGFS1_WKUP_IRQHandler();
    fn TMR8_BRK_TMR12_IRQHandler();
    fn TMR8_OVF_TMR13_IRQHandler();
    fn TMR8_TRG_HALL_TMR14_IRQHandler();
    fn TMR8_CH_IRQHandler();
    fn EDMA_Stream8_IRQHandler();
    fn XMC_IRQHandler();
    fn SDIO1_IRQHandler();
    fn TMR5_GLOBAL_IRQHandler();
    fn SPI3_I2S3EXT_IRQHandler();
    fn UART4_IRQHandler();
    fn UART5_IRQHandler();
    fn TMR6_DAC_GLOBAL_IRQHandler();
    fn TMR7_GLOBAL_IRQHandler();
    fn DMA1_Channel1_IRQHandler();
    fn DMA1_Channel2_IRQHandler();
    fn DMA1_Channel3_IRQHandler();
    fn DMA1_Channel4_IRQHandler();
    fn DMA1_Channel5_IRQHandler();
    fn CAN2_TX_IRQHandler();
    fn CAN2_RX0_IRQHandler();
    fn CAN2_RX1_IRQHandler();
    fn CAN2_SE_IRQHandler();
    fn OTGFS1_IRQHandler();
    fn DMA1_Channel6_IRQHandler();
    fn DMA1_Channel7_IRQHandler();
    fn USART6_IRQHandler();
    fn I2C3_EVT_IRQHandler();
    fn I2C3_ERR_IRQHandler();
    fn OTGFS2_WKUP_IRQHandler();
    fn OTGFS2_IRQHandler();
    fn DVP_IRQHandler();
    fn FPU_IRQHandler();
    fn UART7_IRQHandler();
    fn UART8_IRQHandler();
    fn SPI4_IRQHandler();
    fn QSPI2_IRQHandler();
    fn QSPI1_IRQHandler();
    fn DMAMUX_IRQHandler();
    fn SDIO2_IRQHandler();
    fn ACC_IRQHandler();
    fn TMR20_BRK_IRQHandler();
    fn TMR20_OVF_IRQHandler();
    fn TMR20_TRG_HALL_IRQHandler();
    fn TMR20_CH_IRQHandler();
    fn DMA2_Channel1_IRQHandler();
    fn DMA2_Channel2_IRQHandler();
    fn DMA2_Channel3_IRQHandler();
    fn DMA2_Channel4_IRQHandler();
    fn DMA2_Channel5_IRQHandler();
    fn DMA2_Channel6_IRQHandler();
    fn DMA2_Channel7_IRQHandler();
}

/// External interrupt vectors, IRQ 0 to 114.
#[doc(hidden)]
#[used]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".vector_table.interrupts")]
pub static __INTERRUPTS: [Vector; 115] = [
    Vector::handler(WWDT_IRQHandler),
    Vector::handler(PVM_IRQHandler),
    Vector::handler(TAMP_STAMP_IRQHandler),
    Vector::handler(ERTC_WKUP_IRQHandler),
    Vector::handler(FLASH_IRQHandler),
    Vector::handler(CRM_IRQHandler),
    Vector::handler(EXINT0_IRQHandler),
    Vector::handler(EXINT1_IRQHandler),
    Vector::handler(EXINT2_IRQHandler),
    Vector::handler(EXINT3_IRQHandler),
    Vector::handler(EXINT4_IRQHandler),
    Vector::handler(EDMA_Stream1_IRQHandler),
    Vector::handler(EDMA_Stream2_IRQHandler),
    Vector::handler(EDMA_Stream3_IRQHandler),
    Vector::handler(EDMA_Stream4_IRQHandler),
    Vector::handler(EDMA_Stream5_IRQHandler),
    Vector::handler(EDMA_Stream6_IRQHandler),
    Vector::handler(EDMA_Stream7_IRQHandler),
    Vector::handler(ADC1_2_3_IRQHandler),
    Vector::handler(CAN1_TX_IRQHandler),
    Vector::handler(CAN1_RX0_IRQHandler),
    Vector::handler(CAN1_RX1_IRQHandler),
    Vector::handler(CAN1_SE_IRQHandler),
    Vector::handler(EXINT9_5_IRQHandler),
    Vector::handler(TMR1_BRK_TMR9_IRQHandler),
    Vector::handler(TMR1_OVF_TMR10_IRQHandler),
    Vector::handler(TMR1_TRG_HALL_TMR11_IRQHandler),
    Vector::handler(TMR1_CH_IRQHandler),
    Vector::handler(TMR2_GLOBAL_IRQHandler),
    Vector::handler(TMR3_GLOBAL_IRQHandler),
    Vector::handler(TMR4_GLOBAL_IRQHandler),
    Vector::handler(I2C1_EVT_IRQHandler),
    Vector::handler(I2C1_ERR_IRQHandler),
    Vector::handler(I2C2_EVT_IRQHandler),
    Vector::handler(I2C2_ERR_IRQHandler),
    Vector::handler(SPI1_IRQHandler),
    Vector::handler(SPI2_I2S2EXT_IRQHandler),
    Vector::handler(USART1_IRQHandler),
    Vector::handler(USART2_IRQHandler),
    Vector::handler(USART3_IRQHandler),
    Vector::handler(EXINT15_10_IRQHandler),
    Vector::handler(ERTCAlarm_IRQHandler),
    Vector::handler(OTGFS1_WKUP_IRQHandler),
    Vector::handler(TMR8_BRK_TMR12_IRQHandler),
    Vector::handler(TMR8_OVF_TMR13_IRQHandler),
    Vector::handler(TMR8_TRG_HALL_TMR14_IRQHandler),
    Vector::handler(TMR8_CH_IRQHandler),
    Vector::handler(EDMA_Stream8_IRQHandler),
    Vector::handler(XMC_IRQHandler),
    Vector::handler(SDIO1_IRQHandler),
    Vector::handler(TMR5_GLOBAL_IRQHandler),
    Vector::handler(SPI3_I2S3EXT_IRQHandler),
    Vector::handler(UART4_IRQHandler),
    Vector::handler(UART5_IRQHandler),
    Vector::handler(TMR6_DAC_GLOBAL_IRQHandler),
    Vector::handler(TMR7_GLOBAL_IRQHandler),
    Vector::handler(DMA1_Channel1_IRQHandler),
    Vector::handler(DMA1_Channel2_IRQHandler),
    Vector::handler(DMA1_Channel3_IRQHandler),
    Vector::handler(DMA1_Channel4_IRQHandler),
    Vector::handler(DMA1_Channel5_IRQHandler),
    Vector::RESERVED,
    Vector::RESERVED,
    Vector::handler(CAN2_TX_IRQHandler),
    Vector::handler(CAN2_RX0_IRQHandler),
    Vector::handler(CAN2_RX1_IRQHandler),
    Vector::handler(CAN2_SE_IRQHandler),
    Vector::handler(OTGFS1_IRQHandler),
    Vector::handler(DMA1_Channel6_IRQHandler),
    Vector::handler(DMA1_Channel7_IRQHandler),
    Vector::RESERVED,
    Vector::handler(USART6_IRQHandler),
    Vector::handler(I2C3_EVT_IRQHandler),
    Vector::handler(I2C3_ERR_IRQHandler),
    Vector::RESERVED,
    Vector::RESERVED,
    Vector::handler(OTGFS2_WKUP_IRQHandler),
    Vector::handler(OTGFS2_IRQHandler),
    Vector::handler(DVP_IRQHandler),
    Vector::RESERVED,
    Vector::RESERVED,
    Vector::handler(FPU_IRQHandler),
    Vector::handler(UART7_IRQHandler),
    Vector::handler(UART8_IRQHandler),
    Vector::handler(SPI4_IRQHandler),
    Vector::RESERVED,
    Vector::RESERVED,
    Vector::RESERVED,
    Vector::RESERVED,
    Vector::RESERVED,
    Vector::RESERVED,
    Vector::handler(QSPI2_IRQHandler),
    Vector::handler(QSPI1_IRQHandler),
    Vector::RESERVED,
    Vector::handler(DMAMUX_IRQHandler),
    Vector::RESERVED,
    Vector::RESERVED,
    Vector::RESERVED,
    Vector::RESERVED,
    Vector::RESERVED,
    Vector::RESERVED,
    Vector::RESERVED,
    Vector::handler(SDIO2_IRQHandler),
    Vector::handler(ACC_IRQHandler),
    Vector::handler(TMR20_BRK_IRQHandler),
    Vector::handler(TMR20_OVF_IRQHandler),
    Vector::handler(TMR20_TRG_HALL_IRQHandler),
    Vector::handler(TMR20_CH_IRQHandler),
    Vector::handler(DMA2_Channel1_IRQHandler),
    Vector::handler(DMA2_Channel2_IRQHandler),
    Vector::handler(DMA2_Channel3_IRQHandler),
    Vector::handler(DMA2_Channel4_IRQHandler),
    Vector::handler(DMA2_Channel5_IRQHandler),
    Vector::handler(DMA2_Channel6_IRQHandler),
    Vector::handler(DMA2_Channel7_IRQHandler),
];
