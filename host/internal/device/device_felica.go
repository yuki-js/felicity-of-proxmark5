package device

import (
	"fmt"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/protocol"
)

// FelicaPoll is the result of a FeliCa Polling request.
type FelicaPoll struct {
	Status uint8
	State  uint8
	Len    uint16
	CRCOK  bool
	Raw    []byte
	IDm    [8]byte
	PMm    [8]byte
}

// FelicaPoll asks the PM5 to poll a FeliCa card.
func (d *Device) FelicaPoll(systemCode uint16) (FelicaPoll, error) {
	payload := []byte{byte(systemCode), byte(systemCode >> 8)}
	resp, err := d.roundTrip(protocol.CmdFelicaPoll, payload)
	if err != nil {
		return FelicaPoll{}, err
	}
	if len(resp.Payload) != 38 {
		return FelicaPoll{}, fmt.Errorf("felica poll: payload length = %d, want 38", len(resp.Payload))
	}
	var out FelicaPoll
	out.Status = resp.Payload[0]
	out.State = resp.Payload[1]
	out.Len = uint16(resp.Payload[2]) | uint16(resp.Payload[3])<<8
	out.CRCOK = resp.Payload[4] != 0
	rawLen := int(resp.Payload[5])
	if rawLen > 16 {
		rawLen = 16
	}
	out.Raw = append([]byte(nil), resp.Payload[6:6+rawLen]...)
	copy(out.IDm[:], resp.Payload[22:30])
	copy(out.PMm[:], resp.Payload[30:38])
	return out, nil
}

// FelicaRead is the result of a FeliCa Read Without Encryption request.
type FelicaRead struct {
	Status      uint8
	StatusFlag1 uint8
	StatusFlag2 uint8
	Blocks      [][16]byte
}

// FelicaRead asks the PM5 to poll a FeliCa card and read blocks without
// encryption.
func (d *Device) FelicaRead(systemCode, serviceCode uint16, blocks []uint8) (FelicaRead, error) {
	if len(blocks) == 0 || len(blocks) > 8 {
		return FelicaRead{}, fmt.Errorf("felica read: block count %d out of range", len(blocks))
	}
	payload := make([]byte, 5+len(blocks))
	payload[0] = byte(systemCode)
	payload[1] = byte(systemCode >> 8)
	payload[2] = byte(serviceCode)
	payload[3] = byte(serviceCode >> 8)
	payload[4] = byte(len(blocks))
	copy(payload[5:], blocks)
	resp, err := d.roundTrip(protocol.CmdFelicaRead, payload)
	if err != nil {
		return FelicaRead{}, err
	}
	if len(resp.Payload) < 4 {
		return FelicaRead{}, fmt.Errorf("felica read: payload length = %d, want >= 4", len(resp.Payload))
	}
	count := int(resp.Payload[3])
	if count > 8 {
		count = 8
	}
	want := 4 + count*16
	if len(resp.Payload) < want {
		return FelicaRead{}, fmt.Errorf("felica read: payload length = %d, want %d", len(resp.Payload), want)
	}
	out := FelicaRead{
		Status:      resp.Payload[0],
		StatusFlag1: resp.Payload[1],
		StatusFlag2: resp.Payload[2],
		Blocks:      make([][16]byte, count),
	}
	for i := 0; i < count; i++ {
		copy(out.Blocks[i][:], resp.Payload[4+i*16:4+(i+1)*16])
	}
	return out, nil
}

// FelicaEmulate is the result of a target-mode polling emulation.
type FelicaEmulate struct {
	Requests  uint16
	Responses uint16
}

// FelicaEmulate asks the PM5 to listen as a FeliCa target for seconds and
// answer polling requests with a fixed IDm and PMm. slotOffset adjusts the
// slot-0 response start in SSC ticks.
func (d *Device) FelicaEmulate(seconds uint8, slotOffset int16) (FelicaEmulate, error) {
	value := uint16(slotOffset)
	payload := []byte{seconds, byte(value), byte(value >> 8)}
	resp, err := d.roundTrip(protocol.CmdFelicaEmulate, payload)
	if err != nil {
		return FelicaEmulate{}, err
	}
	if len(resp.Payload) != 4 {
		return FelicaEmulate{}, fmt.Errorf("felica emulate: payload length = %d, want 4", len(resp.Payload))
	}
	le16 := func(p []byte) uint16 {
		return uint16(p[0]) | uint16(p[1])<<8
	}
	return FelicaEmulate{
		Requests:  le16(resp.Payload[0:2]),
		Responses: le16(resp.Payload[2:4]),
	}, nil
}
