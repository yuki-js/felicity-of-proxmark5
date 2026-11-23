// Command pm5proxy bridges a PM5 serial port to a TCP socket.
//
// It is a dumb byte bridge: it does not parse PM3/PM5 frames and does not
// implement card logic. One client is served at a time.
package main

import (
	"flag"
	"io"
	"log"
	"net"
	"sync"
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

	port, err := serial.Open(*serialPath, &serial.Mode{BaudRate: *baud})
	if err != nil {
		log.Fatalf("open %s: %v", *serialPath, err)
	}
	defer port.Close()

	if err := port.SetReadTimeout(100 * time.Millisecond); err != nil {
		log.Fatalf("set read timeout on %s: %v", *serialPath, err)
	}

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
		proxyConn(conn, port)
	}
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
	for len(p) > 0 {
		n, err := w.Write(p)
		if err != nil {
			return err
		}
		if n == 0 {
			return io.ErrShortWrite
		}
		p = p[n:]
	}
	return nil
}
