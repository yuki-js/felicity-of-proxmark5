package device

import (
	"testing"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/transport"
)

func TestPingFake(t *testing.T) {
	tconn := transport.NewFake()
	defer tconn.Close()

	d := New(tconn)
	if err := d.Ping(); err != nil {
		t.Fatalf("Ping: %v", err)
	}
}

func TestFelicaPollFake(t *testing.T) {
	tconn := transport.NewFake()
	defer tconn.Close()

	d := New(tconn)
	poll, err := d.FelicaPoll(0xffff)
	if err != nil {
		t.Fatalf("FelicaPoll: %v", err)
	}
	if poll.Status != 0 {
		t.Fatalf("Status = %d", poll.Status)
	}
	if poll.State != 5 || poll.Len != 22 || !poll.CRCOK {
		t.Fatalf("diagnostics = state %d len %d crc %t", poll.State, poll.Len, poll.CRCOK)
	}
	if len(poll.Raw) != 4 || poll.Raw[0] != 0xde {
		t.Fatalf("Raw = % x", poll.Raw)
	}
	if poll.IDm[0] != 0x01 || poll.IDm[7] != 0x08 {
		t.Fatalf("IDm = % x", poll.IDm)
	}
	if poll.PMm[0] != 0x11 || poll.PMm[7] != 0x18 {
		t.Fatalf("PMm = % x", poll.PMm)
	}
}

func TestFPGAInfoFake(t *testing.T) {
	tconn := transport.NewFake()
	defer tconn.Close()

	d := New(tconn)
	info, err := d.FPGAInfo()
	if err != nil {
		t.Fatalf("FPGAInfo: %v", err)
	}
	if info.IDCode != 0x0900281b {
		t.Fatalf("IDCode = 0x%08x", info.IDCode)
	}
	if info.UserCode != 0x12345678 {
		t.Fatalf("UserCode = 0x%08x", info.UserCode)
	}
	if info.Status != 1 {
		t.Fatalf("Status = 0x%08x", info.Status)
	}
}

func TestFPGASSCFake(t *testing.T) {
	tconn := transport.NewFake()
	defer tconn.Close()

	d := New(tconn)
	ssc, err := d.FPGASSC(1)
	if err != nil {
		t.Fatalf("FPGASSC: %v", err)
	}
	if ssc.Captured != 0x0102 || ssc.Remaining != 0x0304 {
		t.Fatalf("counts = %d/%d", ssc.Captured, ssc.Remaining)
	}
	if ssc.Sample[0] != 0xde || ssc.Sample[3] != 0xef {
		t.Fatalf("sample = % x", ssc.Sample)
	}
}

func TestRebootBootloaderFake(t *testing.T) {
	tconn := transport.NewFake()
	defer tconn.Close()

	d := New(tconn)
	if err := d.RebootBootloader(); err != nil {
		t.Fatalf("RebootBootloader: %v", err)
	}
}

func TestGetInfoFake(t *testing.T) {
	tconn := transport.NewFake()
	defer tconn.Close()

	d := New(tconn)
	info, err := d.GetInfo()
	if err != nil {
		t.Fatalf("GetInfo: %v", err)
	}
	if info.Name != "fake-pm5" {
		t.Fatalf("Name = %q, want fake-pm5", info.Name)
	}
	if !info.Felica || !info.NFCB {
		t.Fatalf("capabilities = %+v, want Felica and NFCB", info)
	}
}
