package main

import (
	"flag"
	"fmt"
	"os"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/device"
	"github.com/yuki-js/felicity-of-proxmark5/host/internal/transport"
)

func main() {
	port := flag.String("port", "", "serial port; empty uses the fake device")
	flag.Usage = func() {
		fmt.Fprintf(flag.CommandLine.Output(), "usage: pm5ctl [-port PORT] <ping|info>\n")
		flag.PrintDefaults()
	}
	flag.Parse()

	args := flag.Args()
	if len(args) != 1 {
		flag.Usage()
		os.Exit(2)
	}

	var t transport.Transport
	if *port == "" {
		t = transport.NewFake()
	} else {
		fmt.Fprintln(os.Stderr, "serial transport is not implemented yet")
		os.Exit(2)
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
	default:
		flag.Usage()
		os.Exit(2)
	}
}

func fail(err error) {
	fmt.Fprintln(os.Stderr, "error:", err)
	os.Exit(1)
}
