package flash

import (
	"bytes"
	"net"
	"sync"
	"testing"
)

type writeRecord struct {
	addr uint64
	data []byte
}

func TestFlash(t *testing.T) {
	client, server := net.Pipe()
	defer client.Close()
	defer server.Close()

	var mu sync.Mutex
	var records []writeRecord
	done := make(chan error, 1)

	go func() {
		for {
			f, err := readOldFrame(server)
			if err != nil {
				done <- err
				return
			}
			switch f.Cmd {
			case CmdDeviceInfo:
				_ = writeOldFrame(server, oldFrame{
					Cmd: CmdDeviceInfo,
					Arg: [3]uint64{
						FlagBootromPresent | FlagCurrentBootrom | FlagStartFlash | FlagChipType,
						1,
						2,
					},
				})
			case CmdChipType:
				_ = writeOldFrame(server, oldFrame{Cmd: CmdChipType, Arg: [3]uint64{MainChipTypeAT32}})
			case CmdStartFlash:
				_ = writeOldFrame(server, oldFrame{Cmd: CmdAck})
			case CmdFinishWrite:
				mu.Lock()
				records = append(records, writeRecord{addr: f.Arg[0], data: append([]byte(nil), f.Data[:]...)})
				mu.Unlock()
				_ = writeOldFrame(server, oldFrame{Cmd: CmdAck})
			case CmdHardwareReset:
				done <- nil
				return
			default:
				done <- unexpectedFrame(f)
				return
			}
		}
	}()

	image := []byte{0x01, 0x02, 0x03}
	if err := Flash(client, image, Options{}); err != nil {
		t.Fatalf("Flash: %v", err)
	}
	if err := <-done; err != nil {
		t.Fatalf("fake bootrom: %v", err)
	}

	mu.Lock()
	defer mu.Unlock()
	if len(records) != 4 {
		t.Fatalf("got %d write chunks, want 4", len(records))
	}
	var got []byte
	for _, rec := range records {
		if rec.addr != uint64(DefaultAddr) {
			t.Fatalf("chunk addr = 0x%x, want 0x%x", rec.addr, DefaultAddr)
		}
		got = append(got, rec.data...)
	}
	want := make([]byte, DefaultBlockSize)
	for i := range want {
		want[i] = 0xFF
	}
	copy(want, image)
	if !bytes.Equal(got, want) {
		t.Fatalf("flashed data mismatch: got %x want %x", got[:8], want[:8])
	}
}
