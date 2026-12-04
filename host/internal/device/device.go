// Package device implements the host-side PM5 command set.
package device

import (
	"fmt"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/protocol"
	"github.com/yuki-js/felicity-of-proxmark5/host/internal/transport"
)

// Device is a PM5 connection.
type Device struct {
	t   transport.Transport
	seq uint8
}

// New creates a Device over t.
func New(t transport.Transport) *Device {
	return &Device{t: t}
}

// Close closes the underlying transport.
func (d *Device) Close() error {
	return d.t.Close()
}

func (d *Device) roundTrip(cmd protocol.Command, payload []byte) (protocol.Frame, error) {
	d.seq++
	req := protocol.Frame{
		Version:  protocol.Version,
		Command:  cmd,
		Sequence: d.seq,
		Payload:  payload,
	}

	if err := protocol.WriteFrame(d.t, req); err != nil {
		return protocol.Frame{}, fmt.Errorf("write command 0x%02x: %w", byte(cmd), err)
	}

	resp, err := protocol.ReadFrame(d.t)
	if err != nil {
		return protocol.Frame{}, fmt.Errorf("read command 0x%02x: %w", byte(cmd), err)
	}
	if resp.Sequence != req.Sequence {
		return protocol.Frame{}, fmt.Errorf("sequence mismatch: got %d want %d", resp.Sequence, req.Sequence)
	}
	if resp.Command != cmd.Response() {
		return protocol.Frame{}, fmt.Errorf("command mismatch: got 0x%02x want 0x%02x", byte(resp.Command), byte(cmd.Response()))
	}
	return resp, nil
}
