package device

import (
	"fmt"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/protocol"
)

// FPGAInfo is the result of reading the Gowin FPGA over JTAG.
type FPGAInfo struct {
	IDCode   uint32
	UserCode uint32
	Status   uint32
}

// FPGAInfo asks the firmware to load the PM5 FPGA bitstream if needed and
// read the Gowin IDCODE, USERCODE, and status register.
func (d *Device) FPGAInfo() (FPGAInfo, error) {
	resp, err := d.roundTrip(protocol.CmdFPGAInfo, nil)
	if err != nil {
		return FPGAInfo{}, err
	}
	if len(resp.Payload) != 12 {
		return FPGAInfo{}, fmt.Errorf("fpga info: payload length = %d, want 12", len(resp.Payload))
	}
	le := func(p []byte) uint32 {
		return uint32(p[0]) | uint32(p[1])<<8 | uint32(p[2])<<16 | uint32(p[3])<<24
	}
	return FPGAInfo{
		IDCode:   le(resp.Payload[0:4]),
		UserCode: le(resp.Payload[4:8]),
		Status:   le(resp.Payload[8:12]),
	}, nil
}

// SetPWM sets the PM5 BOOST PWM low-count (12 bits).
func (d *Device) SetPWM(duty uint16) (bool, error) {
	resp, err := d.roundTrip(protocol.CmdFPGASetPWM, []byte{byte(duty), byte(duty >> 8)})
	if err != nil {
		return false, err
	}
	if len(resp.Payload) != 1 {
		return false, fmt.Errorf("fpga set pwm: payload length = %d, want 1", len(resp.Payload))
	}
	return resp.Payload[0] != 0, nil
}

// FPGASSC is a short raw capture from the FPGA SSC link.
type FPGASSC struct {
	Captured  uint16
	Remaining uint16
	Sample    [32]byte
}

// FPGASSC asks the firmware to configure the FPGA for ISO18092 listening,
// capture a short SSC window, and return the received bytes.
func (d *Device) FPGASSC(mode uint8) (FPGASSC, error) {
	resp, err := d.roundTrip(protocol.CmdFPGASSC, []byte{mode})
	if err != nil {
		return FPGASSC{}, err
	}
	if len(resp.Payload) != 36 {
		return FPGASSC{}, fmt.Errorf("fpga ssc: payload length = %d, want 36", len(resp.Payload))
	}
	le16 := func(p []byte) uint16 {
		return uint16(p[0]) | uint16(p[1])<<8
	}
	var out FPGASSC
	out.Captured = le16(resp.Payload[0:2])
	out.Remaining = le16(resp.Payload[2:4])
	copy(out.Sample[:], resp.Payload[4:36])
	return out, nil
}
