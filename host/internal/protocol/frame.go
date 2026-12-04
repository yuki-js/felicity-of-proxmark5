// Package protocol defines the minimal host <-> PM5 wire protocol.
//
// Frame layout (little endian):
//
//	0  2  magic 0xA5 0x5A
//	2  1  version
//	3  1  command
//	4  1  sequence
//	5  2  payload length
//	7  N  payload
//	7+N 2 CRC-16/CCITT-FALSE over the header and payload
package protocol

import (
	"encoding/binary"
	"errors"
	"fmt"
	"io"
)

const (
	Magic0     byte = 0xA5
	Magic1     byte = 0x5A
	Version    byte = 1
	HeaderSize      = 7
	MaxPayload      = 4096
	CRCSize         = 2
)

// Command is the one-byte command field. The high bit marks a response.
type Command uint8

const (
	CmdPing             Command = 0x01
	CmdGetInfo          Command = 0x02
	CmdPowerOff         Command = 0x03
	CmdRebootBootloader Command = 0x0f
	CmdFelicaPoll       Command = 0x10
	CmdFelicaRead       Command = 0x11
	CmdISO14443BReqB    Command = 0x20
	CmdFPGAInfo         Command = 0x30
	CmdFPGASSC          Command = 0x31
	CmdFelicaEmulate    Command = 0x32
	CmdFPGASetPWM       Command = 0x33
	CmdGetProfile       Command = 0x34
	CmdSetProfile       Command = 0x35
	CmdBwmStatus        Command = 0x41
	CmdBatteryStatus    Command = 0x42
	responseFlag        Command = 0x80
)

// Response returns the response command for a request command.
func (c Command) Response() Command {
	return c | responseFlag
}

// IsResponse reports whether the command is a response.
func (c Command) IsResponse() bool {
	return c&responseFlag != 0
}

// Frame is one protocol frame.
type Frame struct {
	Version  byte
	Command  Command
	Sequence uint8
	Payload  []byte
}

// Encode serializes a frame. A zero Version is treated as Version.
func (f Frame) Encode() ([]byte, error) {
	if len(f.Payload) > MaxPayload {
		return nil, fmt.Errorf("payload too large: %d > %d", len(f.Payload), MaxPayload)
	}

	version := f.Version
	if version == 0 {
		version = Version
	}

	b := make([]byte, HeaderSize+len(f.Payload)+CRCSize)
	b[0] = Magic0
	b[1] = Magic1
	b[2] = version
	b[3] = byte(f.Command)
	b[4] = f.Sequence
	binary.LittleEndian.PutUint16(b[5:7], uint16(len(f.Payload)))
	copy(b[HeaderSize:], f.Payload)

	crc := crc16(b[:HeaderSize+len(f.Payload)])
	binary.LittleEndian.PutUint16(b[HeaderSize+len(f.Payload):], crc)
	return b, nil
}

// WriteFrame writes one encoded frame.
func WriteFrame(w io.Writer, f Frame) error {
	b, err := f.Encode()
	if err != nil {
		return err
	}
	for len(b) > 0 {
		n, err := w.Write(b)
		if err != nil {
			return err
		}
		if n == 0 {
			return io.ErrShortWrite
		}
		b = b[n:]
	}
	return nil
}

// ReadFrame reads and validates one frame.
func ReadFrame(r io.Reader) (Frame, error) {
	header := make([]byte, HeaderSize)
	if _, err := io.ReadFull(r, header); err != nil {
		return Frame{}, err
	}
	if header[0] != Magic0 || header[1] != Magic1 {
		return Frame{}, errors.New("protocol: bad magic")
	}
	if header[2] != Version {
		return Frame{}, fmt.Errorf("protocol: unsupported version %d", header[2])
	}

	n := int(binary.LittleEndian.Uint16(header[5:7]))
	if n > MaxPayload {
		return Frame{}, fmt.Errorf("protocol: payload too large: %d", n)
	}

	body := make([]byte, n+CRCSize)
	if _, err := io.ReadFull(r, body); err != nil {
		return Frame{}, err
	}

	got := binary.LittleEndian.Uint16(body[n:])
	want := crc16(append(header, body[:n]...))
	if got != want {
		return Frame{}, fmt.Errorf("protocol: bad crc: got 0x%04x want 0x%04x", got, want)
	}

	return Frame{
		Version:  header[2],
		Command:  Command(header[3]),
		Sequence: header[4],
		Payload:  body[:n],
	}, nil
}
