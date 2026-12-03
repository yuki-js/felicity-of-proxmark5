package main

import (
	"flag"
	"fmt"
	"os"
	"strconv"
	"strings"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/device"
	"github.com/yuki-js/felicity-of-proxmark5/host/internal/transport"
)

func main() {
	port := flag.String("port", "", "empty uses the fake device; tcp://host:port uses pm5proxy")
	flag.Usage = func() {
		fmt.Fprintf(flag.CommandLine.Output(), "usage: pm5ctl [-port PORT] <ping|info|power-off|fpga-info|felica-poll [system_code]|felica-read <system_code> <service_code> <block> [block...]|felica-emulate [seconds] [slot_offset]|pwm <value>|ssc-test [felica|sniff|probe|listen]|bwm-status|battery|reboot-bootloader>\n")
		flag.PrintDefaults()
	}
	flag.Parse()

	args := flag.Args()
	if len(args) < 1 {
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
		fmt.Printf("name=%s build=%s version=0x%08x felica=%t nfcb=%t commands=%v protocols=%v\n",
			info.Name, info.Build, info.Version, info.Felica, info.NFCB, info.Commands, info.Protocols)
	case "power-off":
		if err := d.PowerOff(); err != nil {
			fail(err)
		}
		fmt.Println("power-off command sent; the device will power off")
	case "fpga-info":
		info, err := d.FPGAInfo()
		if err != nil {
			fail(err)
		}
		fmt.Printf("idcode=0x%08x usercode=0x%08x status=0x%08x\n", info.IDCode, info.UserCode, info.Status)
		if info.Status == 0xffffffff {
			fail(fmt.Errorf("FPGA bitstream load failed"))
		}
	case "felica-poll":
		systemCode := uint64(0xffff)
		if len(args) == 2 {
			value, err := strconv.ParseUint(strings.TrimPrefix(strings.TrimPrefix(args[1], "0x"), "0X"), 16, 16)
			if err != nil {
				fail(fmt.Errorf("parse system code %q: %w", args[1], err))
			}
			systemCode = value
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
	case "felica-read":
		if len(args) < 4 {
			flag.Usage()
			os.Exit(2)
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
	case "felica-emulate":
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
		emulate, err := d.FelicaEmulate(uint8(seconds), int16(slotOffset))
		if err != nil {
			fail(err)
		}
		fmt.Printf("requests=%d responses=%d\n", emulate.Requests, emulate.Responses)
	case "pwm":
		if len(args) != 2 {
			flag.Usage()
			os.Exit(2)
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
	case "ssc-test":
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
				flag.Usage()
				os.Exit(2)
			}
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
	case "bwm-status":
		status, err := d.BwmStatus()
		if err != nil {
			fail(err)
		}
		fmt.Printf("available=%t connected=%t baud=%d\n",
			status.Available, status.Connected, status.Baud)
	case "battery":
		status, err := d.BatteryStatus()
		if err != nil {
			fail(err)
		}
		fmt.Printf("gauge=%t gauge_before=%t charger=%t fet_dis=%t pg=%t thermal=%t gauge_stage=%d soc=%d%% voltage=%dmV current=%dmA remaining=%dmAh full=%dmAh temp=%.1fC charge=%d fault=0x%02x vchg=%dmV\n",
			status.Flags&1 != 0, status.Flags&8 != 0, status.Flags&2 != 0, status.Flags&4 != 0,
			status.Flags&0x10 != 0, status.Flags&0x20 != 0, status.GaugeStage, status.SOCPct,
			status.VoltageMV, status.CurrentMA, status.RemainingMAH,
			status.FullChargeMAH, float64(status.TempC10)/10.0,
			status.ChargeStatus, status.ChargerFault, status.VChgMV)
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
