package transport

import (
	"net"
	"time"
)

// DialTCP connects to a pm5proxy TCP endpoint.
func DialTCP(addr string) (Transport, error) {
	conn, err := net.DialTimeout("tcp", addr, 5*time.Second)
	if err != nil {
		return nil, err
	}
	if tcp, ok := conn.(*net.TCPConn); ok {
		_ = tcp.SetNoDelay(true)
	}
	return conn, nil
}
