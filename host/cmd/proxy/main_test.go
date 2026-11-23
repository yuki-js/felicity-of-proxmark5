package main

import (
	"io"
	"net"
	"testing"
	"time"
)

type fakePort struct {
	r *io.PipeReader
	w *io.PipeWriter
}

func (f *fakePort) Read(p []byte) (int, error)  { return f.r.Read(p) }
func (f *fakePort) Write(p []byte) (int, error) { return f.w.Write(p) }
func (f *fakePort) SetReadTimeout(time.Duration) error {
	return nil
}
func (f *fakePort) Close() error {
	_ = f.r.Close()
	return f.w.Close()
}

func TestProxyConn(t *testing.T) {
	proxySide, clientSide := net.Pipe()
	serialInR, serialInW := io.Pipe()
	serialOutR, serialOutW := io.Pipe()

	fp := &fakePort{r: serialOutR, w: serialInW}
	done := make(chan struct{})
	go func() {
		proxyConn(proxySide, fp)
		close(done)
	}()

	// TCP client -> serial.
	go func() {
		_, _ = clientSide.Write([]byte("hello"))
	}()
	got := make([]byte, 5)
	if _, err := io.ReadFull(serialInR, got); err != nil {
		t.Fatalf("serial read: %v", err)
	}
	if string(got) != "hello" {
		t.Fatalf("serial got %q, want hello", got)
	}

	// Serial -> TCP client.
	go func() {
		_, _ = serialOutW.Write([]byte("world"))
	}()
	if _, err := io.ReadFull(clientSide, got); err != nil {
		t.Fatalf("client read: %v", err)
	}
	if string(got) != "world" {
		t.Fatalf("client got %q, want world", got)
	}

	_ = clientSide.Close()
	_ = serialOutW.Close()

	select {
	case <-done:
	case <-time.After(2 * time.Second):
		t.Fatal("proxyConn did not stop")
	}
}
