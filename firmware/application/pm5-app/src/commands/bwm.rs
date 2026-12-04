use pm5_platform_api::Platform;
use pm5_protocol::Command;

use super::{Link, reply};

pub(super) fn bwm_status<P: Platform>(
    services: &mut P,
    link: Link,
    output: &mut [u8; 1024],
    sequence: u8,
) {
    let mut payload = [0u8; 6];
    payload[0] = services.bwm_available() as u8;
    payload[1] = services.bwm_connected() as u8;
    payload[2..6].copy_from_slice(&services.bwm_baud().to_le_bytes());
    reply(
        services,
        link,
        output,
        Command::BwmStatus,
        sequence,
        &payload,
    );
}

pub(super) fn battery_status<P: Platform>(
    services: &mut P,
    link: Link,
    output: &mut [u8; 1024],
    sequence: u8,
) {
    let status = services.battery_status();
    let mut payload = [0u8; 20];
    payload[0] = status.flags;
    payload[1] = status.charge_status;
    payload[2] = status.charger_fault;
    payload[3] = status.health_pct;
    payload[4] = status.sysstat;
    payload[5] = status.gauge_stage;
    payload[6..8].copy_from_slice(&status.soc_pct.to_le_bytes());
    payload[8..10].copy_from_slice(&status.voltage_mv.to_le_bytes());
    payload[10..12].copy_from_slice(&status.current_ma.to_le_bytes());
    payload[12..14].copy_from_slice(&status.remaining_mah.to_le_bytes());
    payload[14..16].copy_from_slice(&status.full_charge_mah.to_le_bytes());
    payload[16..18].copy_from_slice(&status.temp_c10.to_le_bytes());
    payload[18..20].copy_from_slice(&status.vchg_mv.to_le_bytes());
    reply(
        services,
        link,
        output,
        Command::BatteryStatus,
        sequence,
        &payload,
    );
}
