package main

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/device"
)

func cmdFelicaPoll(d *device.Device, args []string) {
	systemCode := uint64(0xffff)
	if len(args) == 2 {
		value, err := strconv.ParseUint(strings.TrimPrefix(strings.TrimPrefix(args[1], "0x"), "0X"), 16, 16)
		if err != nil {
			fail(fmt.Errorf("parse system code %q: %w", args[1], err))
		}
		systemCode = value
	} else if len(args) != 1 {
		usage()
	}
	poll, err := d.FelicaPoll(uint16(systemCode))
	if err != nil {
		fail(err)
	}
	fmt.Printf("status=%d state=%d len=%d crc=%t raw=% x idm=% x pmm=% x\n",
		poll.Status, poll.State, poll.Len, poll.CRCOK, poll.Raw, poll.IDm, poll.PMm)
	if poll.Status != 0 {
		fail(fmt.Errorf("FeliCa polling failed (status %d)", poll.Status))
	}
}

func cmdFelicaRead(d *device.Device, args []string) {
	if len(args) < 4 {
		usage()
	}
	parseHex16 := func(s string) (uint16, error) {
		value, err := strconv.ParseUint(strings.TrimPrefix(strings.TrimPrefix(s, "0x"), "0X"), 16, 16)
		return uint16(value), err
	}
	systemCode, err := parseHex16(args[1])
	if err != nil {
		fail(fmt.Errorf("parse system code %q: %w", args[1], err))
	}
	serviceCode, err := parseHex16(args[2])
	if err != nil {
		fail(fmt.Errorf("parse service code %q: %w", args[2], err))
	}
	blockArgs := args[3:]
	if len(blockArgs) > 8 {
		fail(fmt.Errorf("too many blocks: %d > 8", len(blockArgs)))
	}
	blocks := make([]uint8, 0, len(blockArgs))
	for _, arg := range blockArgs {
		value, err := strconv.ParseUint(strings.TrimPrefix(strings.TrimPrefix(arg, "0x"), "0X"), 16, 8)
		if err != nil {
			fail(fmt.Errorf("parse block %q: %w", arg, err))
		}
		blocks = append(blocks, uint8(value))
	}
	read, err := d.FelicaRead(systemCode, serviceCode, blocks)
	if err != nil {
		fail(err)
	}
	fmt.Printf("status=%d sf1=0x%02x sf2=0x%02x blocks=%d\n", read.Status, read.StatusFlag1, read.StatusFlag2, len(read.Blocks))
	for i, block := range read.Blocks {
		fmt.Printf("block[%d]=% x\n", i, block[:])
	}
	if read.Status != 0 || read.StatusFlag1 != 0x00 || read.StatusFlag2 != 0x00 {
		fail(fmt.Errorf("FeliCa read failed (status=%d sf1=0x%02x sf2=0x%02x)", read.Status, read.StatusFlag1, read.StatusFlag2))
	}
}

func cmdFelicaEmulate(d *device.Device, args []string) {
	seconds := uint64(1)
	if len(args) >= 2 {
		value, err := strconv.ParseUint(args[1], 10, 8)
		if err != nil || value < 1 || value > 5 {
			fail(fmt.Errorf("seconds must be between 1 and 5"))
		}
		seconds = value
	}
	slotOffset := int64(0)
	if len(args) >= 3 {
		value, err := strconv.ParseInt(args[2], 10, 16)
		if err != nil || value < -512 || value > 512 {
			fail(fmt.Errorf("slot offset must be between -512 and 512"))
		}
		slotOffset = value
	}
	if len(args) > 3 {
		usage()
	}
	emulate, err := d.FelicaEmulate(uint8(seconds), int16(slotOffset))
	if err != nil {
		fail(err)
	}
	fmt.Printf("requests=%d responses=%d\n", emulate.Requests, emulate.Responses)
}
