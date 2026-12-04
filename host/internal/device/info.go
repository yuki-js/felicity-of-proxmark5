package device

import (
	"encoding/binary"
	"encoding/json"
	"errors"
	"fmt"

	"github.com/yuki-js/felicity-of-proxmark5/host/internal/protocol"
)

// parseInfo decodes the GET_INFO payload. The C reference returns JSON; the
// Rust firmware returns the versioned TLV below. The first byte distinguishes
// them: '{' is JSON, 1 is TLV format version 1.
func parseInfo(payload []byte) (Info, error) {
	if len(payload) == 0 {
		return Info{}, errors.New("info: empty payload")
	}
	if payload[0] == '{' {
		var info Info
		if err := json.Unmarshal(payload, &info); err != nil {
			return Info{}, fmt.Errorf("info: json: %w", err)
		}
		return info, nil
	}
	return parseTLVInfo(payload)
}

// parseTLVInfo decodes:
//
//	u8 format_version = 1
//	u8 name_len
//	[name_len] name
//	u8 entry_count
//	entry: u8 type, u8 len, [len] value
//
// Entry types: 0x01 build, 0x02 firmware version (u32 LE), 0x10 protocol id,
// 0x20 command id. Unknown types are skipped.
func parseTLVInfo(payload []byte) (Info, error) {
	if len(payload) < 3 {
		return Info{}, errors.New("info: tlv too short")
	}
	if payload[0] != 1 {
		return Info{}, fmt.Errorf("info: unsupported tlv version %d", payload[0])
	}

	nameLen := int(payload[1])
	if len(payload) < 2+nameLen+1 {
		return Info{}, errors.New("info: truncated name")
	}
	info := Info{Name: string(payload[2 : 2+nameLen])}
	pos := 2 + nameLen

	entryCount := int(payload[pos])
	pos++
	for i := 0; i < entryCount; i++ {
		if pos+2 > len(payload) {
			return Info{}, errors.New("info: truncated entry header")
		}
		typ := payload[pos]
		length := int(payload[pos+1])
		pos += 2
		if pos+length > len(payload) {
			return Info{}, errors.New("info: truncated entry value")
		}
		value := payload[pos : pos+length]
		pos += length

		switch typ {
		case 0x01:
			info.Build = string(value)
		case 0x02:
			if len(value) == 4 {
				info.Version = binary.LittleEndian.Uint32(value)
			}
		case 0x10:
			if len(value) == 1 {
				info.Protocols = append(info.Protocols, value[0])
				switch value[0] {
				case 1:
					info.Felica = true
				case 3:
					info.NFCB = true
				}
			}
		case 0x20:
			if len(value) == 1 {
				info.Commands = append(info.Commands, value[0])
			}
		}
	}

	return info, nil
}

// Info describes the running firmware.
type Info struct {
	Name      string `json:"name"`
	Felica    bool   `json:"felica"`
	NFCB      bool   `json:"nfcb"`
	Build     string `json:"-"`
	Version   uint32 `json:"-"`
	Protocols []byte `json:"-"`
	Commands  []byte `json:"-"`
}

// GetInfo asks the firmware what it supports.
func (d *Device) GetInfo() (Info, error) {
	resp, err := d.roundTrip(protocol.CmdGetInfo, nil)
	if err != nil {
		return Info{}, err
	}
	return parseInfo(resp.Payload)
}
