# Firmware

PM5-only firmware will live here.

Planned first milestone:

1. USB CDC device that answers `PING` and `GET_INFO`.
2. FPGA link setup and `FELICA_POLL`.
3. ISO14443B `REQB` and APDU exchange.

The bootrom and the existing `fpga_pm5.bin` are reused. PM3, LF, iCLASS,
Legic, ISO15693, BWM, and CEP are out of scope for the first version.
