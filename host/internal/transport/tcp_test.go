package transport

import (
	"net"
	"testing"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/protocol"
)

func TestDialTCP(t *testing.T) {
	ln, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatalf("Listen: %v", err)
	}
	defer ln.Close()

	serverDone := make(chan struct{})
	go func() {
		defer close(serverDone)
		conn, err := ln.Accept()
		if err != nil {
			return
		}
		defer conn.Close()

		req, err := protocol.ReadFrame(conn)
		if err != nil {
			return
		}
		resp := protocol.Frame{
			Version:  protocol.Version,
			Command:  req.Command.Response(),
			Sequence: req.Sequence,
			Payload:  []byte("ok"),
		}
		_ = protocol.WriteFrame(conn, resp)
	}()

	tr, err := DialTCP(ln.Addr().String())
	if err != nil {
		t.Fatalf("DialTCP: %v", err)
	}
	defer tr.Close()

	req := protocol.Frame{
		Version:  protocol.Version,
		Command:  protocol.CmdPing,
		Sequence: 3,
	}
	if err := protocol.WriteFrame(tr, req); err != nil {
		t.Fatalf("WriteFrame: %v", err)
	}

	resp, err := protocol.ReadFrame(tr)
	if err != nil {
		t.Fatalf("ReadFrame: %v", err)
	}
	if resp.Command != protocol.CmdPing.Response() {
		t.Fatalf("command = 0x%02x, want 0x%02x", byte(resp.Command), byte(protocol.CmdPing.Response()))
	}
	if string(resp.Payload) != "ok" {
		t.Fatalf("payload = %q, want ok", resp.Payload)
	}

	<-serverDone
}
