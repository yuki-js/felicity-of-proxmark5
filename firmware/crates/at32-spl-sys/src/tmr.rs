//! Timer setup from `at32f435_437_tmr.h`.

use core::ffi::c_void;

/// Layout of `tmr_input_config_type` from `at32f435_437_tmr.h`, in field
/// order. Every field is one byte: three short enums and the filter value.
/// `shim/spl_glue.c` checks this layout against the vendor header.
#[repr(C)]
pub struct TmrInputConfigType {
    /// Input channel (`tmr_channel_select_type`).
    pub input_channel_select: u8,
    /// Input polarity (`tmr_input_polarity_type`).
    pub input_polarity_select: u8,
    /// Direct or indirect mapping (`tmr_input_direction_mapped_type`).
    pub input_mapped_select: u8,
    /// Input filter value.
    pub input_filter_value: u8,
}

const _: () = assert!(core::mem::size_of::<TmrInputConfigType>() == 4);
const _: () = assert!(core::mem::align_of::<TmrInputConfigType>() == 1);
const _: () = assert!(core::mem::offset_of!(TmrInputConfigType, input_polarity_select) == 1);
const _: () = assert!(core::mem::offset_of!(TmrInputConfigType, input_mapped_select) == 2);
const _: () = assert!(core::mem::offset_of!(TmrInputConfigType, input_filter_value) == 3);

unsafe extern "C" {
    /// `void tmr_input_channel_init(tmr_type *tmr_x, tmr_input_config_type
    /// *input_struct, tmr_channel_input_divider_type divider_factor)` in
    /// at32f435_437_tmr.c.
    pub fn tmr_input_channel_init(tmr: *mut c_void, input: *mut TmrInputConfigType, divider: u32);

    /// `void tmr_trigger_input_select(tmr_type *tmr_x, sub_tmr_input_sel_type
    /// trigger_select)` in at32f435_437_tmr.c.
    pub fn tmr_trigger_input_select(tmr: *mut c_void, trigger: u32);

    /// `void tmr_sub_mode_select(tmr_type *tmr_x, tmr_sub_mode_select_type
    /// sub_mode)` in at32f435_437_tmr.c.
    pub fn tmr_sub_mode_select(tmr: *mut c_void, mode: u32);

    /// `void tmr_32_bit_function_enable(tmr_type *tmr_x, confirm_state
    /// new_state)` in at32f435_437_tmr.c.
    pub fn tmr_32_bit_function_enable(tmr: *mut c_void, state: u32);

    /// `void tmr_base_init(tmr_type *tmr_x, uint32_t tmr_pr, uint32_t
    /// tmr_div)` in at32f435_437_tmr.c.
    pub fn tmr_base_init(tmr: *mut c_void, pr: u32, div: u32);

    /// `void tmr_cnt_dir_set(tmr_type *tmr_x, tmr_count_mode_type
    /// tmr_cnt_dir)` in at32f435_437_tmr.c.
    pub fn tmr_cnt_dir_set(tmr: *mut c_void, dir: u32);

    /// `void tmr_counter_enable(tmr_type *tmr_x, confirm_state new_state)` in
    /// at32f435_437_tmr.c.
    pub fn tmr_counter_enable(tmr: *mut c_void, state: u32);
}
