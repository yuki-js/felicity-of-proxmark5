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
