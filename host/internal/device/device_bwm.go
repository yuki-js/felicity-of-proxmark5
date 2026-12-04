package device

import (
	"fmt"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/protocol"
)

// BwmStatus is the BWM transport state.
type BwmStatus struct {
	Available bool
	Connected bool
	Baud      uint32
}

// BwmStatus asks the firmware for the BWM transport state.
func (d *Device) BwmStatus() (BwmStatus, error) {
	resp, err := d.roundTrip(protocol.CmdBwmStatus, nil)
	if err != nil {
		return BwmStatus{}, err
	}
	if len(resp.Payload) != 6 {
		return BwmStatus{}, fmt.Errorf("bwm status: payload length = %d, want 6", len(resp.Payload))
	}
	le := func(p []byte) uint32 {
		return uint32(p[0]) | uint32(p[1])<<8 | uint32(p[2])<<16 | uint32(p[3])<<24
	}
	return BwmStatus{
		Available: resp.Payload[0] != 0,
		Connected: resp.Payload[1] != 0,
		Baud:      le(resp.Payload[2:6]),
	}, nil
}
