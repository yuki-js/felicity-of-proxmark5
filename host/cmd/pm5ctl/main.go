package main

import (
	"flag"
	"fmt"
	"os"
	"strings"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/device"
	"github.com/yuki-js/felicity-of-proxmark5/host/internal/transport"
)

func main() {
	port := flag.String("port", "", "empty uses the fake device; tcp://host:port uses pm5proxy")
	flag.Usage = func() {
		fmt.Fprintf(flag.CommandLine.Output(), "usage: pm5ctl [-port PORT] <ping|info|power-off|fpga-info|felica-poll [system_code]|felica-read <system_code> <service_code> <block> [block...]|felica-emulate [seconds] [slot_offset]|pwm <value>|ssc-test [felica|sniff|probe|listen]|profile-get [file]|profile-set <file>|bwm-status|battery|reboot-bootloader>\n")
		flag.PrintDefaults()
	}
	flag.Parse()

	args := flag.Args()
	if len(args) < 1 {
		usage()
	}

	t, err := openTransport(*port)
	if err != nil {
		fail(err)
	}
	defer t.Close()

	d := device.New(t)

	switch args[0] {
	case "ping":
		cmdPing(d, args)
	case "info":
		cmdInfo(d, args)
	case "power-off":
		cmdPowerOff(d, args)
	case "reboot-bootloader":
		cmdRebootBootloader(d, args)
	case "fpga-info":
		cmdFPGAInfo(d, args)
	case "pwm":
		cmdPWM(d, args)
	case "ssc-test":
		cmdSSCTest(d, args)
	case "felica-poll":
		cmdFelicaPoll(d, args)
	case "felica-read":
		cmdFelicaRead(d, args)
	case "felica-emulate":
		cmdFelicaEmulate(d, args)
	case "profile-get":
		cmdProfileGet(d, args)
	case "profile-set":
		cmdProfileSet(d, args)
	case "bwm-status":
		cmdBwmStatus(d, args)
	case "battery":
		cmdBattery(d, args)
	default:
		usage()
	}
}

func usage() {
	flag.Usage()
	os.Exit(2)
}

func openTransport(port string) (transport.Transport, error) {
	if port == "" {
		return transport.NewFake(), nil
	}
	if strings.HasPrefix(port, "tcp://") {
		return transport.DialTCP(strings.TrimPrefix(port, "tcp://"))
	}
	return nil, fmt.Errorf("unsupported port %q; use tcp://host:port or leave empty", port)
}

func fail(err error) {
	fmt.Fprintln(os.Stderr, "error:", err)
	os.Exit(1)
}
