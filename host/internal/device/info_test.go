package device

import (
	"reflect"
	"testing"
)

func TestParseInfoTLV(t *testing.T) {
	payload := []byte{
		0x01, 0x0c, 'f', 'e', 'l', 'i', 'c', 'i', 't', 'y', '-', 'p', 'm', '5',
		0x05, 0x01, 0x04, 'r', 'u', 's', 't', 0x02, 0x04, 0x00, 0x01, 0x00, 0x00,
		0x20, 0x01, 0x01, 0x20, 0x01, 0x02, 0x20, 0x01, 0x0f,
	}

	info, err := parseInfo(payload)
	if err != nil {
		t.Fatalf("parseInfo: %v", err)
	}
	if info.Name != "felicity-pm5" {
		t.Fatalf("Name = %q", info.Name)
	}
	if info.Build != "rust" {
		t.Fatalf("Build = %q", info.Build)
	}
	if info.Version != 0x00000100 {
		t.Fatalf("Version = 0x%08x", info.Version)
	}
	if want := []byte{0x01, 0x02, 0x0f}; !reflect.DeepEqual(info.Commands, want) {
		t.Fatalf("Commands = %v, want %v", info.Commands, want)
	}
	if len(info.Protocols) != 0 {
		t.Fatalf("Protocols = %v", info.Protocols)
	}
}

func TestParseInfoJSONFallback(t *testing.T) {
	payload := []byte(`{"name":"pm5-felica-nfcb","felica":false,"nfcb":false}`)
	info, err := parseInfo(payload)
	if err != nil {
		t.Fatalf("parseInfo: %v", err)
	}
	if info.Name != "pm5-felica-nfcb" {
		t.Fatalf("Name = %q", info.Name)
	}
	if info.Felica || info.NFCB {
		t.Fatalf("capabilities = felica %t nfcb %t", info.Felica, info.NFCB)
	}
}

func TestParseInfoTLVProtocols(t *testing.T) {
	payload := []byte{
		0x01, 0x01, 'x',
		0x03,
		0x10, 0x01, 0x01,
		0x10, 0x01, 0x03,
		0x20, 0x01, 0x10,
	}
	info, err := parseInfo(payload)
	if err != nil {
		t.Fatalf("parseInfo: %v", err)
	}
	if !info.Felica || !info.NFCB {
		t.Fatalf("capabilities = felica %t nfcb %t", info.Felica, info.NFCB)
	}
	if want := []byte{0x01, 0x03}; !reflect.DeepEqual(info.Protocols, want) {
		t.Fatalf("Protocols = %v, want %v", info.Protocols, want)
	}
	if want := []byte{0x10}; !reflect.DeepEqual(info.Commands, want) {
		t.Fatalf("Commands = %v, want %v", info.Commands, want)
	}
}

func TestParseInfoRejectsTruncatedTLV(t *testing.T) {
	cases := [][]byte{
		{0x01},
		{0x01, 0x05, 'a'},
		{0x01, 0x01, 'a', 0x01, 0x01, 0x04},
		{0x02, 0x00, 0x00},
	}
	for _, payload := range cases {
		if _, err := parseInfo(payload); err == nil {
			t.Fatalf("parseInfo(% x) did not fail", payload)
		}
	}
}
