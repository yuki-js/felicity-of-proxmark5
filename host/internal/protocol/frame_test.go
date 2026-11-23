package protocol

import (
	"bytes"
	"reflect"
	"testing"
)

func TestFrameRoundTrip(t *testing.T) {
	want := Frame{
		Version:  Version,
		Command:  CmdFelicaPoll,
		Sequence: 7,
		Payload:  []byte{0x01, 0x02, 0x03},
	}

	var buf bytes.Buffer
	if err := WriteFrame(&buf, want); err != nil {
		t.Fatalf("WriteFrame: %v", err)
	}

	got, err := ReadFrame(&buf)
	if err != nil {
		t.Fatalf("ReadFrame: %v", err)
	}
	if !reflect.DeepEqual(got, want) {
		t.Fatalf("round trip mismatch: got %+v want %+v", got, want)
	}
}

func TestFrameBadCRC(t *testing.T) {
	f := Frame{Version: Version, Command: CmdPing, Sequence: 1}
	b, err := f.Encode()
	if err != nil {
		t.Fatalf("Encode: %v", err)
	}
	b[len(b)-1] ^= 0xFF

	if _, err := ReadFrame(bytes.NewReader(b)); err == nil {
		t.Fatal("ReadFrame accepted a bad CRC")
	}
}

func TestFrameBadMagic(t *testing.T) {
	f := Frame{Version: Version, Command: CmdPing, Sequence: 1}
	b, err := f.Encode()
	if err != nil {
		t.Fatalf("Encode: %v", err)
	}
	b[0] = 0x00

	if _, err := ReadFrame(bytes.NewReader(b)); err == nil {
		t.Fatal("ReadFrame accepted bad magic")
	}
}

func TestFramePayloadTooLarge(t *testing.T) {
	f := Frame{Version: Version, Command: CmdPing, Payload: make([]byte, MaxPayload+1)}
	if _, err := f.Encode(); err == nil {
		t.Fatal("Encode accepted an oversized payload")
	}
}
