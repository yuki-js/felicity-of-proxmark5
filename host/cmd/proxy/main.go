// Command pm5proxy bridges a PM5 serial port to a TCP socket.
//
// It is a dumb byte bridge: it does not parse PM3/PM5 frames and does not
// implement card logic. One client is served at a time.
package main

import (
	"errors"
	"flag"
	"io"
	"log"
	"net"
	"sync"
	"syscall"
	"time"

	"go.bug.st/serial"
)

// serialPort is the subset of serial.Port used by proxyConn. Keeping it small
// makes the bridge testable without hardware.
type serialPort interface {
	Read(p []byte) (int, error)
	Write(p []byte) (int, error)
	SetReadTimeout(t time.Duration) error
	Close() error
}

func main() {
	serialPath := flag.String("serial", "/dev/ttyACM0", "serial device")
	baud := flag.Int("baud", 115200, "baud rate (USB CDC ignores this)")
	listen := flag.String("listen", "127.0.0.1:4000", "TCP listen address")
	flag.Parse()

	ln, err := net.Listen("tcp", *listen)
	if err != nil {
		log.Fatalf("listen %s: %v", *listen, err)
	}
	defer ln.Close()

	log.Printf("pm5proxy: %s <-> %s", *serialPath, *listen)

	for {
		conn, err := ln.Accept()
		if err != nil {
			log.Printf("accept: %v", err)
			continue
		}

		// Open the serial port per client. The PM5 disconnects when the
		// bootrom resets into the application, so a handle opened before the
		// reset must not be reused after it.
		port, err := openSerialWithRetry(*serialPath, *baud)
		if err != nil {
			log.Printf("open %s: %v", *serialPath, err)
			_ = conn.Close()
			continue
		}

		proxyConn(conn, port)
		_ = port.Close()
	}
}

func openSerialWithRetry(path string, baud int) (serialPort, error) {
	const attempts = 20
	const delay = 250 * time.Millisecond

	var lastErr error
	for i := 0; i < attempts; i++ {
		port, err := serial.Open(path, &serial.Mode{BaudRate: baud})
		if err == nil {
			if err := port.SetReadTimeout(100 * time.Millisecond); err != nil {
				_ = port.Close()
				return nil, err
			}
			return port, nil
		}
		lastErr = err
		time.Sleep(delay)
	}
	return nil, lastErr
}

func proxyConn(conn net.Conn, port serialPort) {
	if tcp, ok := conn.(*net.TCPConn); ok {
		_ = tcp.SetNoDelay(true)
	}

	done := make(chan struct{})
	var once sync.Once
	stop := func() {
		once.Do(func() {
			close(done)
		})
	}

	// TCP -> serial.
	go func() {
		buf := make([]byte, 4096)
		for {
			n, err := conn.Read(buf)
			if n > 0 {
				if err := writeAll(port, buf[:n]); err != nil {
					stop()
					return
				}
			}
			if err != nil {
				stop()
				return
			}
			select {
			case <-done:
				return
			default:
			}
		}
	}()

	// Serial -> TCP. The read timeout lets the loop notice a closed client.
	buf := make([]byte, 4096)
loop:
	for {
		n, err := port.Read(buf)
		if n > 0 {
			if err := writeAll(conn, buf[:n]); err != nil {
				break
			}
		}
		if err != nil {
			break
		}
		select {
		case <-done:
			break loop
		default:
		}
	}

	stop()
	_ = conn.Close()
}

func writeAll(w io.Writer, p []byte) error {
	deadline := time.Now().Add(5 * time.Second)

	for len(p) > 0 {
		n, err := w.Write(p)
		if n > 0 {
			p = p[n:]
		}
		if err == nil {
			continue
		}
		if isRetryableWriteError(err) && time.Now().Before(deadline) {
			time.Sleep(time.Millisecond)
			continue
		}
		return err
	}
	return nil
}

// The serial port is opened non-blocking. During USB enumeration, or while
// the bootrom is still arming its OUT endpoint, a write can return EAGAIN.
// Retry briefly instead of dropping the client.
func isRetryableWriteError(err error) bool {
	return errors.Is(err, syscall.EAGAIN) || errors.Is(err, syscall.EWOULDBLOCK)
}
