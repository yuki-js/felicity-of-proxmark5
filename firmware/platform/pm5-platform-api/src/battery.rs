//! Battery and charger telemetry.

/// One battery telemetry snapshot.
#[derive(Clone, Copy, Default)]
pub struct BatteryStatus {
    /// bit0 = the fuel gauge answered, bit1 = the charger answered,
    /// bit2 = FET_DIS was set, bit3 = the gauge answered before charger init,
    /// bit4 = power good, bit5 = thermal regulation.
    pub flags: u8,
    /// AW32001E charge state: 0 not charging, 1 pre-charge, 2 charging, 3 done.
    pub charge_status: u8,
    /// AW32001E REG09 fault bits, masked to `0x3f`.
    pub charger_fault: u8,
    /// FullChargeCapacity divided by the design capacity, or 0 when unknown.
    pub health_pct: u8,
    /// AW32001E REG08 system status.
    pub sysstat: u8,
    /// Gauge probe stage: 0 address NACK, 1 command NACK, 2 read-address NACK,
    /// 3 read completed.
    pub gauge_stage: u8,
    /// State of charge in percent.
    pub soc_pct: u16,
    /// Battery voltage in mV.
    pub voltage_mv: u16,
    /// Signed current in mA; positive is charging.
    pub current_ma: i16,
    /// Remaining capacity in mAh.
    pub remaining_mah: u16,
    /// Full charge capacity in mAh.
    pub full_charge_mah: u16,
    /// Temperature in tenths of a degree Celsius.
    pub temp_c10: i16,
    /// Charge voltage limit in mV.
    pub vchg_mv: u16,
}

/// Battery and charger telemetry.
pub trait Battery {
    /// Reads one snapshot. A missing device leaves its flag at 0.
    fn battery_status(&mut self) -> BatteryStatus;
}
