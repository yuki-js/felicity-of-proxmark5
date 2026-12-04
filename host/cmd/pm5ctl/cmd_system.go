package main

import (
	"fmt"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/device"
)

func cmdPing(d *device.Device, args []string) {
	if len(args) != 1 {
		usage()
	}
	if err := d.Ping(); err != nil {
		fail(err)
	}
	fmt.Println("PONG")
}

func cmdInfo(d *device.Device, args []string) {
	if len(args) != 1 {
		usage()
	}
	info, err := d.GetInfo()
	if err != nil {
		fail(err)
	}
	fmt.Printf("name=%s build=%s version=0x%08x felica=%t nfcb=%t commands=%v protocols=%v\n",
		info.Name, info.Build, info.Version, info.Felica, info.NFCB, info.Commands, info.Protocols)
}

func cmdPowerOff(d *device.Device, args []string) {
	if len(args) != 1 {
		usage()
	}
	if err := d.PowerOff(); err != nil {
		fail(err)
	}
	fmt.Println("power-off command sent; the device will power off")
}

func cmdRebootBootloader(d *device.Device, args []string) {
	if len(args) != 1 {
		usage()
	}
	if err := d.RebootBootloader(); err != nil {
		fail(err)
	}
	fmt.Println("reboot command sent; the device will re-enumerate")
}
