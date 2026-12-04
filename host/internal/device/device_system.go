package device

import (
	"errors"
	"fmt"
	"io"
	"time"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/protocol"
)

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

// PowerOff asks the firmware to release the PM5 power latch.
//
// The firmware acknowledges first, waits 100 ms, then powers off. The USB
// device disappears after the acknowledgement, so a connection that closes
// after the request was written is also treated as success.
func (d *Device) PowerOff() error {
	d.seq++
	req := protocol.Frame{
		Version:  protocol.Version,
		Command:  protocol.CmdPowerOff,
		Sequence: d.seq,
	}

	if err := protocol.WriteFrame(d.t, req); err != nil {
		return fmt.Errorf("write power off command: %w", err)
	}

	if setter, ok := d.t.(interface{ SetReadDeadline(time.Time) error }); ok {
		_ = setter.SetReadDeadline(time.Now().Add(2 * time.Second))
		defer setter.SetReadDeadline(time.Time{})
	}

	resp, err := protocol.ReadFrame(d.t)
	if err != nil {
		if errors.Is(err, io.EOF) || errors.Is(err, io.ErrUnexpectedEOF) {
			return nil
		}
		return fmt.Errorf("read power off response: %w", err)
	}
	if resp.Sequence != req.Sequence {
		return fmt.Errorf("sequence mismatch: got %d want %d", resp.Sequence, req.Sequence)
	}
	if resp.Command != req.Command.Response() {
		return fmt.Errorf("command mismatch: got 0x%02x want 0x%02x", byte(resp.Command), byte(req.Command.Response()))
	}
	if len(resp.Payload) != 0 {
		return fmt.Errorf("power off: unexpected payload %x", resp.Payload)
	}
	return nil
}

// RebootBootloader asks the firmware to reset into the PM5 bootrom.
//
// The firmware acknowledges before resetting, but the CDC device disappears
// immediately afterwards. A connection that closes after the request was
// written is therefore treated as success.
func (d *Device) RebootBootloader() error {
	d.seq++
	req := protocol.Frame{
		Version:  protocol.Version,
		Command:  protocol.CmdRebootBootloader,
		Sequence: d.seq,
	}

	if err := protocol.WriteFrame(d.t, req); err != nil {
		return fmt.Errorf("write reboot command: %w", err)
	}

	if setter, ok := d.t.(interface{ SetReadDeadline(time.Time) error }); ok {
		_ = setter.SetReadDeadline(time.Now().Add(2 * time.Second))
		defer setter.SetReadDeadline(time.Time{})
	}

	resp, err := protocol.ReadFrame(d.t)
	if err != nil {
		if errors.Is(err, io.EOF) || errors.Is(err, io.ErrUnexpectedEOF) {
			return nil
		}
		return fmt.Errorf("read reboot response: %w", err)
	}
	if resp.Sequence != req.Sequence {
		return fmt.Errorf("sequence mismatch: got %d want %d", resp.Sequence, req.Sequence)
	}
	if resp.Command != req.Command.Response() {
		return fmt.Errorf("command mismatch: got 0x%02x want 0x%02x", byte(resp.Command), byte(req.Command.Response()))
	}
	return nil
}
