// Package transport provides byte transports for the PM5 protocol.
package transport

import "io"

// Transport is a byte stream to the PM5. USB serial and the fake device
// implement it.
type Transport interface {
	io.Reader
	io.Writer
	io.Closer
}
