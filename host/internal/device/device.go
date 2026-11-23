// Package device implements the host-side PM5 command set.
package device

import (
	"encoding/json"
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

// Ping checks that the device answers.
func (d *Device) Ping() error {
	resp, err := d.roundTrip(protocol.CmdPing, nil)
	if err != nil {
		return err
	}
	if len(resp.Payload) != 0 {
		return fmt.Errorf("ping: unexpected payload %x", resp.Payload)
	}
	return nil
}

// Info describes the running firmware.
type Info struct {
	Name   string `json:"name"`
	Felica bool   `json:"felica"`
	NFCB   bool   `json:"nfcb"`
}

// GetInfo asks the firmware what it supports.
func (d *Device) GetInfo() (Info, error) {
	resp, err := d.roundTrip(protocol.CmdGetInfo, nil)
	if err != nil {
		return Info{}, err
	}

	var info Info
	if err := json.Unmarshal(resp.Payload, &info); err != nil {
		return Info{}, fmt.Errorf("info: %w", err)
	}
	return info, nil
}
