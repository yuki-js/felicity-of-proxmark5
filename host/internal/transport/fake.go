package transport

import (
	"net"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/protocol"
)

// NewFake returns a client side of an in-memory PM5 that answers PING and
// GET_INFO. It lets the host code and protocol run without hardware.
func NewFake() net.Conn {
	server, client := net.Pipe()
	go serveFake(server)
	return client
}

func serveFake(conn net.Conn) {
	defer conn.Close()

	for {
		req, err := protocol.ReadFrame(conn)
		if err != nil {
			return
		}

		resp := protocol.Frame{
			Version:  protocol.Version,
			Command:  req.Command.Response(),
			Sequence: req.Sequence,
		}

		switch req.Command {
		case protocol.CmdPing:
			// empty payload
		case protocol.CmdGetInfo:
			resp.Payload = []byte(`{"name":"fake-pm5","felica":true,"nfcb":true}`)
		case protocol.CmdRebootBootloader:
			// The real device acknowledges and then resets. The fake keeps the
			// connection open so the host-side round trip can be tested.
		case protocol.CmdFelicaPoll:
			payload := make([]byte, 38)
			payload[0] = 0
			payload[1] = 5
			payload[2] = 22
			payload[4] = 1
			payload[5] = 4
			copy(payload[6:10], []byte{0xde, 0xad, 0xbe, 0xef})
			copy(payload[22:30], []byte{0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08})
			copy(payload[30:38], []byte{0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18})
			resp.Payload = payload
		case protocol.CmdFPGAInfo:
			resp.Payload = []byte{
				0x1b, 0x28, 0x00, 0x09,
				0x78, 0x56, 0x34, 0x12,
				0x01, 0x00, 0x00, 0x00,
			}
		case protocol.CmdFPGASSC:
			payload := make([]byte, 36)
			payload[0] = 0x02
			payload[1] = 0x01
			payload[2] = 0x04
			payload[3] = 0x03
			payload[4] = 0xde
			payload[5] = 0xad
			payload[6] = 0xbe
			payload[7] = 0xef
			resp.Payload = payload
		default:
			// Minimal status: 1 means unsupported.
			resp.Payload = []byte{1}
		}

		if err := protocol.WriteFrame(conn, resp); err != nil {
			return
		}
	}
}
