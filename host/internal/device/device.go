// Package device implements the host-side PM5 command set.
package device

import (
	"errors"
	"fmt"
	"io"
	"time"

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

// Info describes the running firmware.
type Info struct {
	Name      string `json:"name"`
	Felica    bool   `json:"felica"`
	NFCB      bool   `json:"nfcb"`
	Build     string `json:"-"`
	Version   uint32 `json:"-"`
	Protocols []byte `json:"-"`
	Commands  []byte `json:"-"`
}

// GetInfo asks the firmware what it supports.
func (d *Device) GetInfo() (Info, error) {
	resp, err := d.roundTrip(protocol.CmdGetInfo, nil)
	if err != nil {
		return Info{}, err
	}
	return parseInfo(resp.Payload)
}
