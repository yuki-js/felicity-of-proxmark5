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
		fmt.Fprintf(flag.CommandLine.Output(), "usage: pm5ctl [-port PORT] <ping|info|fpga-info|ssc-test|reboot-bootloader>\n")
		flag.PrintDefaults()
	}
	flag.Parse()

	args := flag.Args()
	if len(args) != 1 {
		flag.Usage()
		os.Exit(2)
	}

	t, err := openTransport(*port)
	if err != nil {
		fail(err)
	}
	defer t.Close()

	d := device.New(t)

	switch args[0] {
	case "ping":
		if err := d.Ping(); err != nil {
			fail(err)
		}
		fmt.Println("PONG")
	case "info":
		info, err := d.GetInfo()
		if err != nil {
			fail(err)
		}
		fmt.Printf("name=%s felica=%t nfcb=%t\n", info.Name, info.Felica, info.NFCB)
	case "fpga-info":
		info, err := d.FPGAInfo()
		if err != nil {
			fail(err)
		}
		fmt.Printf("idcode=0x%08x usercode=0x%08x status=0x%08x\n", info.IDCode, info.UserCode, info.Status)
		if info.Status == 0xffffffff {
			fail(fmt.Errorf("FPGA bitstream load failed"))
		}
	case "ssc-test":
		ssc, err := d.FPGASSC()
		if err != nil {
			fail(err)
		}
		fmt.Printf("captured=%d remaining=%d sample=% x\n", ssc.Captured, ssc.Remaining, ssc.Sample)
	case "reboot-bootloader":
		if err := d.RebootBootloader(); err != nil {
			fail(err)
		}
		fmt.Println("reboot command sent; the device will re-enumerate")
	default:
		flag.Usage()
		os.Exit(2)
	}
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
