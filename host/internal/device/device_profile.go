package device

import (
	"errors"
	"fmt"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/protocol"
)

// GetProfile reads the stored card profile envelope from the device.
func (d *Device) GetProfile() ([]byte, error) {
	var out []byte
	var total int
	for offset := 0; ; {
		req := []byte{byte(offset), byte(offset >> 8)}
		resp, err := d.roundTrip(protocol.CmdGetProfile, req)
		if err != nil {
			return nil, err
		}
		if len(resp.Payload) < 4 {
			return nil, fmt.Errorf("get profile: payload length = %d, want >= 4", len(resp.Payload))
		}
		t := int(resp.Payload[0]) | int(resp.Payload[1])<<8
		o := int(resp.Payload[2]) | int(resp.Payload[3])<<8
		data := resp.Payload[4:]
		if offset == 0 {
			total = t
			if total == 0 {
				return nil, nil
			}
			out = make([]byte, 0, total)
		}
		if t != total || o != offset {
			return nil, fmt.Errorf("get profile: unexpected chunk total=%d offset=%d", t, o)
		}
		if len(data) > total-offset {
			data = data[:total-offset]
		}
		out = append(out, data...)
		offset += len(data)
		if offset >= total || len(data) == 0 {
			break
		}
	}
	if len(out) != total {
		return nil, fmt.Errorf("get profile: short read %d/%d", len(out), total)
	}
	return out, nil
}

// SetProfile writes a card profile envelope to the device flash.
func (d *Device) SetProfile(envelope []byte) error {
	if len(envelope) == 0 {
		return errors.New("set profile: empty envelope")
	}
	if len(envelope) > 0xffff {
		return errors.New("set profile: envelope too large")
	}
	total := len(envelope)
	const chunkSize = 512
	for offset := 0; offset < total; offset += chunkSize {
		end := offset + chunkSize
		if end > total {
			end = total
		}
		payload := make([]byte, 4+end-offset)
		payload[0] = byte(total)
		payload[1] = byte(total >> 8)
		payload[2] = byte(offset)
		payload[3] = byte(offset >> 8)
		copy(payload[4:], envelope[offset:end])
		resp, err := d.roundTrip(protocol.CmdSetProfile, payload)
		if err != nil {
			return err
		}
		if len(resp.Payload) != 1 {
			return fmt.Errorf("set profile: payload length = %d, want 1", len(resp.Payload))
		}
		status := resp.Payload[0]
		if end == total {
			if status != 1 {
				return fmt.Errorf("set profile: device status %d", status)
			}
		} else if status != 0 {
			return fmt.Errorf("set profile: device status %d at offset %d", status, offset)
		}
	}
	return nil
}
