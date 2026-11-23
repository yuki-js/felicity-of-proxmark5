// Command pm5flash writes a raw PM5 fullimage through the bootrom. It uses
// the bootrom's legacy OLD frames and does not use the PM3 client.
package main

import (
	"flag"
	"fmt"
	"os"
	"strconv"
	"strings"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/flash"
	"github.com/yuki-js/felicity-of-proxmark5/host/internal/transport"
)

func main() {
	port := flag.String("port", "", "pm5proxy endpoint, e.g. tcp://127.0.0.1:4000")
	image := flag.String("image", "", "raw fullimage.bin")
	addr := flag.String("addr", "0x08004000", "flash destination address")
	end := flag.String("end", "0x08100000", "permitted flash end address")
	block := flag.Int("block", flash.DefaultBlockSize, "flash erase/write unit")
	flag.Parse()

	if *port == "" || *image == "" {
		flag.Usage()
		os.Exit(2)
	}
	if !strings.HasPrefix(*port, "tcp://") {
		fmt.Fprintln(os.Stderr, "error: -port must be tcp://host:port; use pm5proxy")
		os.Exit(2)
	}

	startAddr, err := parseHex(*addr)
	if err != nil {
		fail(err)
	}
	endAddr, err := parseHex(*end)
	if err != nil {
		fail(err)
	}
	data, err := os.ReadFile(*image)
	if err != nil {
		fail(fmt.Errorf("read image: %w", err))
	}

	t, err := transport.DialTCP(strings.TrimPrefix(*port, "tcp://"))
	if err != nil {
		fail(fmt.Errorf("connect: %w", err))
	}
	defer t.Close()

	err = flash.Flash(t, data, flash.Options{
		Addr:      startAddr,
		End:       endAddr,
		BlockSize: *block,
		Progress: func(sent, total int) {
			fmt.Fprintf(os.Stderr, "\rflashing %d/%d bytes", sent, total)
		},
	})
	if err != nil {
		fmt.Fprintln(os.Stderr)
		fail(err)
	}
	fmt.Fprintln(os.Stderr)
	fmt.Println("flash complete; device reset")
}

func parseHex(s string) (uint32, error) {
	s = strings.TrimPrefix(strings.TrimPrefix(s, "0x"), "0X")
	v, err := strconv.ParseUint(s, 16, 32)
	if err != nil {
		return 0, fmt.Errorf("parse %q: %w", s, err)
	}
	return uint32(v), nil
}

func fail(err error) {
	fmt.Fprintln(os.Stderr, "error:", err)
	os.Exit(1)
}
