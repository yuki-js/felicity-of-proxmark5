package main

import (
	"fmt"
	"os"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/device"
)

func cmdProfileGet(d *device.Device, args []string) {
	data, err := d.GetProfile()
	if err != nil {
		fail(err)
	}
	if len(data) == 0 {
		fmt.Println("no profile stored")
		return
	}
	if len(args) == 2 {
		if err := os.WriteFile(args[1], data, 0o644); err != nil {
			fail(err)
		}
		fmt.Printf("wrote %d bytes to %s\n", len(data), args[1])
	} else {
		fmt.Printf("%x\n", data)
	}
}

func cmdProfileSet(d *device.Device, args []string) {
	if len(args) != 2 {
		usage()
	}
	data, err := os.ReadFile(args[1])
	if err != nil {
		fail(err)
	}
	if err := d.SetProfile(data); err != nil {
		fail(err)
	}
	fmt.Printf("stored %d bytes\n", len(data))
}
