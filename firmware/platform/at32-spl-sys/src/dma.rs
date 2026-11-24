//! DMA and DMAMUX setup from `at32f435_437_dma.h`.

use core::ffi::c_void;

/// Layout of `dma_init_type` from `at32f435_437_dma.h`, in field order.
///
/// arm-none-eabi-gcc uses short enums, so the vendor enum fields take only as
/// many bytes as their values need: `direction` is a two-byte `dma_dir_type`
/// (it holds `DMA_DIR_MEMORY_TO_MEMORY = 0x4000`), while the `confirm_state`
/// fields, the data widths, and `priority` are one byte each.
/// `shim/spl_glue.c` checks this layout against the vendor header at compile
/// time.
#[repr(C)]
pub struct DmaInitType {
    /// Peripheral base address.
    pub peripheral_base_addr: u32,
    /// Memory base address.
    pub memory_base_addr: u32,
    /// Transfer direction (`dma_dir_type`, two bytes).
    pub direction: u16,
    /// Transfer counter in data units.
    pub buffer_size: u16,
    /// Peripheral address increment.
    pub peripheral_inc_enable: u8,
    /// Memory address increment.
    pub memory_inc_enable: u8,
    /// Peripheral data width (`dma_peripheral_data_size_type`).
    pub peripheral_data_width: u8,
    /// Memory data width (`dma_memory_data_size_type`).
    pub memory_data_width: u8,
    /// Circular mode.
    pub loop_mode_enable: u8,
    /// Channel priority (`dma_priority_level_type`).
    pub priority: u8,
}

const _: () = assert!(core::mem::size_of::<DmaInitType>() == 20);
const _: () = assert!(core::mem::align_of::<DmaInitType>() == 4);
const _: () = assert!(core::mem::offset_of!(DmaInitType, direction) == 8);
const _: () = assert!(core::mem::offset_of!(DmaInitType, buffer_size) == 10);
const _: () = assert!(core::mem::offset_of!(DmaInitType, peripheral_inc_enable) == 12);
const _: () = assert!(core::mem::offset_of!(DmaInitType, memory_inc_enable) == 13);
const _: () = assert!(core::mem::offset_of!(DmaInitType, peripheral_data_width) == 14);
const _: () = assert!(core::mem::offset_of!(DmaInitType, memory_data_width) == 15);
const _: () = assert!(core::mem::offset_of!(DmaInitType, loop_mode_enable) == 16);
const _: () = assert!(core::mem::offset_of!(DmaInitType, priority) == 17);

unsafe extern "C" {
    /// `void dma_reset(dma_channel_type *dmax_channely)` in
    /// at32f435_437_dma.c.
    pub fn dma_reset(channel: *mut c_void);

    /// `void dma_init(dma_channel_type *dmax_channely, dma_init_type
    /// *dma_init_struct)` in at32f435_437_dma.c.
    pub fn dma_init(channel: *mut c_void, init: *mut DmaInitType);

    /// `void dmamux_enable(dma_type *dma_x, confirm_state new_state)` in
    /// at32f435_437_dma.c.
    pub fn dmamux_enable(dma: *mut c_void, state: u32);

    /// `void dmamux_init(dmamux_channel_type *dmamux_channelx,
    /// dmamux_requst_id_sel_type dmamux_req_sel)` in at32f435_437_dma.c.
    pub fn dmamux_init(channel: *mut c_void, request: u32);
}
