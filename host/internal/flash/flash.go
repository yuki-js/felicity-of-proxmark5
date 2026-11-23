package flash

import (
	"fmt"
	"io"
	"time"
)

const (
	CmdDeviceInfo    uint64 = 0x0000
	CmdFinishWrite   uint64 = 0x0003
	CmdHardwareReset uint64 = 0x0004
	CmdStartFlash    uint64 = 0x0005
	CmdChipType      uint64 = 0x0008
	CmdNack          uint64 = 0x00fe
	CmdAck           uint64 = 0x00ff
)

const (
	FlagBootromPresent uint64 = 1 << 0
	FlagOsImagePresent uint64 = 1 << 1
	FlagCurrentBootrom uint64 = 1 << 2
	FlagCurrentOS      uint64 = 1 << 3
	FlagStartFlash     uint64 = 1 << 4
	FlagChipInfo       uint64 = 1 << 5
	FlagVersion        uint64 = 1 << 6
	FlagReadMem        uint64 = 1 << 7
	FlagChipType       uint64 = 1 << 8
	MainChipTypeAT32   uint64 = 1
)

const (
	DefaultAddr      uint32 = 0x08004000
	DefaultEnd       uint32 = 0x08100000
	DefaultBlockSize        = 2048
	DefaultTimeout          = 15 * time.Second
)

type Options struct {
	Addr      uint32
	End       uint32
	BlockSize int
	Timeout   time.Duration
	Progress  func(sent, total int)
}

type deadlineSetter interface {
	SetReadDeadline(time.Time) error
}

func setDeadline(rw io.ReadWriter, t time.Time) {
	if d, ok := rw.(deadlineSetter); ok {
		_ = d.SetReadDeadline(t)
	}
}

func waitAck(rw io.ReadWriter, timeout time.Duration) (oldFrame, error) {
	deadline := time.Now().Add(timeout)
	for {
		remaining := time.Until(deadline)
		if remaining <= 0 {
			return oldFrame{}, fmt.Errorf("flash: no ACK from bootrom")
		}
		setDeadline(rw, deadline)
		resp, err := readOldFrame(rw)
		if err != nil {
			return oldFrame{}, fmt.Errorf("flash: read ACK: %w", err)
		}
		switch resp.Cmd {
		case CmdAck:
			return resp, nil
		case CmdNack:
			return resp, fmt.Errorf("flash: bootrom NACK: status=0x%x error=0x%x", resp.Arg[0], resp.Arg[1])
		}
		// Ignore stale replies, as the upstream flasher does.
	}
}

func command(rw io.ReadWriter, cmd uint64, arg [3]uint64, data []byte) error {
	if len(data) > oldDataSize {
		return fmt.Errorf("flash: payload too large: %d", len(data))
	}
	var f oldFrame
	f.Cmd = cmd
	f.Arg = arg
	copy(f.Data[:], data)
	return writeOldFrame(rw, f)
}

// Flash writes a raw fullimage to the PM5 bootrom.
func Flash(rw io.ReadWriter, image []byte, opt Options) error {
	if opt.Addr == 0 {
		opt.Addr = DefaultAddr
	}
	if opt.End == 0 {
		opt.End = DefaultEnd
	}
	if opt.BlockSize == 0 {
		opt.BlockSize = DefaultBlockSize
	}
	if opt.Timeout == 0 {
		opt.Timeout = DefaultTimeout
	}
	if len(image) == 0 {
		return fmt.Errorf("flash: empty image")
	}
	if opt.BlockSize <= 0 || opt.BlockSize%oldDataSize != 0 {
		return fmt.Errorf("flash: block size %d is not a positive multiple of %d", opt.BlockSize, oldDataSize)
	}
	if opt.End <= opt.Addr {
		return fmt.Errorf("flash: end 0x%08x is not after addr 0x%08x", opt.End, opt.Addr)
	}

	padded := ((len(image) + opt.BlockSize - 1) / opt.BlockSize) * opt.BlockSize
	if uint64(padded) > uint64(opt.End-opt.Addr) {
		return fmt.Errorf("flash: image is too large for 0x%08x-0x%08x", opt.Addr, opt.End)
	}
	buf := make([]byte, padded)
	for i := range buf {
		buf[i] = 0xFF
	}
	copy(buf, image)

	if err := command(rw, CmdDeviceInfo, [3]uint64{}, nil); err != nil {
		return err
	}
	setDeadline(rw, time.Now().Add(opt.Timeout))
	info, err := readOldFrame(rw)
	if err != nil {
		return fmt.Errorf("flash: read device info: %w", err)
	}
	if info.Cmd != CmdDeviceInfo {
		return fmt.Errorf("flash: not in bootrom mode (response 0x%04x); enter boot mode first", info.Cmd)
	}
	flags := info.Arg[0]
	if flags&FlagCurrentBootrom == 0 {
		return fmt.Errorf("flash: device is not in bootrom mode (flags 0x%x)", flags)
	}
	if flags&FlagStartFlash == 0 {
		return fmt.Errorf("flash: bootrom does not support CMD_START_FLASH (flags 0x%x)", flags)
	}

	if flags&FlagChipType != 0 {
		if err := command(rw, CmdChipType, [3]uint64{}, nil); err != nil {
			return err
		}
		setDeadline(rw, time.Now().Add(opt.Timeout))
		chip, err := readOldFrame(rw)
		if err != nil {
			return fmt.Errorf("flash: read chip type: %w", err)
		}
		if chip.Cmd != CmdChipType {
			return unexpectedFrame(chip)
		}
		if chip.Arg[0] != MainChipTypeAT32 {
			return fmt.Errorf("flash: chip type is %d, want AT32 (%d)", chip.Arg[0], MainChipTypeAT32)
		}
	}

	if err := command(rw, CmdStartFlash, [3]uint64{uint64(opt.Addr), uint64(opt.End), 0}, nil); err != nil {
		return err
	}
	if _, err := waitAck(rw, opt.Timeout); err != nil {
		return err
	}

	sent := 0
	for base := 0; base < len(buf); base += opt.BlockSize {
		for off := 0; off < opt.BlockSize; off += oldDataSize {
			chunk := buf[base+off : base+off+oldDataSize]
			arg := [3]uint64{
				uint64(opt.Addr) + uint64(base),
				0,
				uint64(off),
			}
			if err := command(rw, CmdFinishWrite, arg, chunk); err != nil {
				return err
			}
			if _, err := waitAck(rw, opt.Timeout); err != nil {
				return err
			}
			sent += oldDataSize
			if opt.Progress != nil {
				opt.Progress(sent, len(buf))
			}
		}
	}

	if err := command(rw, CmdHardwareReset, [3]uint64{}, nil); err != nil {
		return err
	}
	time.Sleep(100 * time.Millisecond)
	return nil
}
