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
