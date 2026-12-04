package main

import (
	"fmt"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/device"
)

func cmdBwmStatus(d *device.Device, args []string) {
	if len(args) != 1 {
		usage()
	}
	status, err := d.BwmStatus()
	if err != nil {
		fail(err)
	}
	fmt.Printf("available=%t connected=%t baud=%d\n",
		status.Available, status.Connected, status.Baud)
}

func cmdBattery(d *device.Device, args []string) {
	if len(args) != 1 {
		usage()
	}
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
}
