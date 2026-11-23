// Package flash speaks the PM5 bootrom's legacy OLD command frames.
package flash

import (
	"encoding/binary"
	"fmt"
	"io"
)

const (
	oldDataSize  = 512
	OldFrameSize = 8 + 24 + oldDataSize
)

type oldFrame struct {
	Cmd  uint64
	Arg  [3]uint64
	Data [oldDataSize]byte
}

func (f oldFrame) encode() []byte {
	b := make([]byte, OldFrameSize)
	binary.LittleEndian.PutUint64(b[0:8], f.Cmd)
	binary.LittleEndian.PutUint64(b[8:16], f.Arg[0])
	binary.LittleEndian.PutUint64(b[16:24], f.Arg[1])
	binary.LittleEndian.PutUint64(b[24:32], f.Arg[2])
	copy(b[32:], f.Data[:])
	return b
}

func writeOldFrame(w io.Writer, f oldFrame) error {
	b := f.encode()
	for len(b) > 0 {
		n, err := w.Write(b)
		if err != nil {
			return err
		}
		if n == 0 {
			return io.ErrShortWrite
		}
		b = b[n:]
	}
	return nil
}

func readOldFrame(r io.Reader) (oldFrame, error) {
	b := make([]byte, OldFrameSize)
	if _, err := io.ReadFull(r, b); err != nil {
		return oldFrame{}, err
	}
	var f oldFrame
	f.Cmd = binary.LittleEndian.Uint64(b[0:8])
	f.Arg[0] = binary.LittleEndian.Uint64(b[8:16])
	f.Arg[1] = binary.LittleEndian.Uint64(b[16:24])
	f.Arg[2] = binary.LittleEndian.Uint64(b[24:32])
	copy(f.Data[:], b[32:])
	return f, nil
}

func unexpectedFrame(f oldFrame) error {
	return fmt.Errorf("flash: unexpected response cmd=0x%04x arg0=0x%x arg1=0x%x", f.Cmd, f.Arg[0], f.Arg[1])
}
