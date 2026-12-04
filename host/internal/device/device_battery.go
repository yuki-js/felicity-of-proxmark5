package device

import (
	"fmt"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/protocol"
)

// BatteryStatus is the battery and charger telemetry snapshot.
type BatteryStatus struct {
	Flags         uint8
	ChargeStatus  uint8
	ChargerFault  uint8
	HealthPct     uint8
	SysStat       uint8
	GaugeStage    uint8
	SOCPct        uint16
	VoltageMV     uint16
	CurrentMA     int16
	RemainingMAH  uint16
	FullChargeMAH uint16
	TempC10       int16
	VChgMV        uint16
}

// BatteryStatus asks the firmware for the battery and charger telemetry.
func (d *Device) BatteryStatus() (BatteryStatus, error) {
	resp, err := d.roundTrip(protocol.CmdBatteryStatus, nil)
	if err != nil {
		return BatteryStatus{}, err
	}
	if len(resp.Payload) != 20 {
		return BatteryStatus{}, fmt.Errorf("battery status: payload length = %d, want 20", len(resp.Payload))
	}
	le16 := func(p []byte) uint16 {
		return uint16(p[0]) | uint16(p[1])<<8
	}
	return BatteryStatus{
		Flags:         resp.Payload[0],
		ChargeStatus:  resp.Payload[1],
		ChargerFault:  resp.Payload[2],
		HealthPct:     resp.Payload[3],
		SysStat:       resp.Payload[4],
		GaugeStage:    resp.Payload[5],
		SOCPct:        le16(resp.Payload[6:8]),
		VoltageMV:     le16(resp.Payload[8:10]),
		CurrentMA:     int16(le16(resp.Payload[10:12])),
		RemainingMAH:  le16(resp.Payload[12:14]),
		FullChargeMAH: le16(resp.Payload[14:16]),
		TempC10:       int16(le16(resp.Payload[16:18])),
		VChgMV:        le16(resp.Payload[18:20]),
	}, nil
}
