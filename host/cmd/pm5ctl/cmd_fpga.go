package main

import (
	"fmt"
	"strconv"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/device"
)

func cmdFPGAInfo(d *device.Device, args []string) {
	if len(args) != 1 {
		usage()
	}
	info, err := d.FPGAInfo()
	if err != nil {
		fail(err)
	}
	fmt.Printf("idcode=0x%08x usercode=0x%08x status=0x%08x\n", info.IDCode, info.UserCode, info.Status)
	if info.Status == 0xffffffff {
		fail(fmt.Errorf("FPGA bitstream load failed"))
	}
}

func cmdPWM(d *device.Device, args []string) {
	if len(args) != 2 {
		usage()
	}
	value, err := strconv.ParseUint(args[1], 0, 16)
	if err != nil || value > 0x0fff {
		fail(fmt.Errorf("pwm must be a 12-bit value (0..0x0fff)"))
	}
	ok, err := d.SetPWM(uint16(value))
	if err != nil {
		fail(err)
	}
	fmt.Printf("pwm=0x%03x ok=%t\n", value, ok)
	if !ok {
		fail(fmt.Errorf("setting pwm failed"))
	}
}

func cmdSSCTest(d *device.Device, args []string) {
	mode := uint8(0)
	if len(args) == 2 {
		switch args[1] {
		case "felica":
			mode = 0
		case "sniff":
			mode = 1
		case "probe":
			mode = 2
		case "listen":
			mode = 3
		default:
			usage()
		}
	} else if len(args) != 1 {
		usage()
	}
	ssc, err := d.FPGASSC(mode)
	if err != nil {
		fail(err)
	}
	sampleMin, sampleMax := byte(255), byte(0)
	for _, value := range ssc.Sample {
		if value < sampleMin {
			sampleMin = value
		}
		if value > sampleMax {
			sampleMax = value
		}
	}
	fmt.Printf("mode=%d captured=%d remaining=%d min=%d max=%d spread=%d sample=% x\n",
		mode, ssc.Captured, ssc.Remaining, sampleMin, sampleMax, int(sampleMax)-int(sampleMin), ssc.Sample)
}
