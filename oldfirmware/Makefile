CROSS ?= arm-none-eabi-
CC := $(CROSS)gcc
OBJCOPY := $(CROSS)objcopy
SIZE := $(CROSS)size
HOSTCC ?= cc

REF := ../reference/upstream-proxmark3
ARMLIB := $(REF)/armlib
BUILD := build

MCU := -mcpu=cortex-m4 -mthumb -mfloat-abi=soft

DEFS := -DCHIP_AT32F435_37 -DAT32F435RGT7 -DUSE_STDPERIPH_DRIVER -DAT_START_F435_V1
DEFS += -DUSBD_SUPPORT_WINUSB=0
DEFS += -DCRM_MODULE_ENABLED -DMISC_MODULE_ENABLED -DGPIO_MODULE_ENABLED
DEFS += -DUSB_MODULE_ENABLED -DPWC_MODULE_ENABLED -DFLASH_MODULE_ENABLED
DEFS += -DSPI_MODULE_ENABLED -DDMA_MODULE_ENABLED -DTMR_MODULE_ENABLED

INCLUDES := -Isrc
INCLUDES += -Isrc/third_party/gowin
INCLUDES += -I$(ARMLIB)/at32_sys
INCLUDES += -I$(ARMLIB)/at32_sys/cmsis/cm4/core_support
INCLUDES += -I$(ARMLIB)/at32_sys/cmsis/cm4/device_support
INCLUDES += -I$(ARMLIB)/at32_sys/drivers/inc
INCLUDES += -I$(ARMLIB)/at32_usb
INCLUDES += -I$(ARMLIB)/at32_usb/usb_drivers/inc
INCLUDES += -I$(ARMLIB)/at32_usb/usbd_class/cdc

CFLAGS := $(MCU) $(DEFS) $(INCLUDES) -std=c11 -O2 -g
CFLAGS += -ffunction-sections -fdata-sections -fno-common -fno-builtin
CFLAGS += -Wall -Wextra -Wno-unused-parameter

VENDOR_CFLAGS := $(MCU) $(DEFS) $(INCLUDES) -std=c11 -O2 -g
VENDOR_CFLAGS += -ffunction-sections -fdata-sections -fno-common -w

LDFLAGS := $(MCU) -T ldscript.ld -Wl,-Map=$(BUILD)/firmware.map
LDFLAGS += -Wl,--gc-sections -Wl,-z,max-page-size=0x1000 -nostartfiles

APP_SRCS := $(wildcard src/*.c)
APP_OBJS := $(patsubst src/%.c,$(BUILD)/%.o,$(APP_SRCS))
ASM_OBJ := $(BUILD)/startup.o
GOWIN_OBJ := $(BUILD)/fpga_gw_jtag.o
FPGA_BIN := $(BUILD)/fpga_pm5.bin
FPGA_OBJ := $(BUILD)/fpga_pm5.o
FPGA_SRC := $(REF)/client/resources/fpga_pm5.bin

VENDOR_SRCS := \
	$(ARMLIB)/at32_sys/cmsis/cm4/device_support/system_at32f435_437.c \
	$(ARMLIB)/at32_sys/drivers/src/at32f435_437_crm.c \
	$(ARMLIB)/at32_sys/drivers/src/at32f435_437_dma.c \
	$(ARMLIB)/at32_sys/drivers/src/at32f435_437_flash.c \
	$(ARMLIB)/at32_sys/drivers/src/at32f435_437_gpio.c \
	$(ARMLIB)/at32_sys/drivers/src/at32f435_437_misc.c \
	$(ARMLIB)/at32_sys/drivers/src/at32f435_437_pwc.c \
	$(ARMLIB)/at32_sys/drivers/src/at32f435_437_spi.c \
	$(ARMLIB)/at32_sys/drivers/src/at32f435_437_tmr.c \
	$(ARMLIB)/at32_sys/drivers/src/at32f435_437_usb.c \
	$(ARMLIB)/at32_usb/usb_drivers/src/usb_core.c \
	$(ARMLIB)/at32_usb/usb_drivers/src/usbd_core.c \
	$(ARMLIB)/at32_usb/usb_drivers/src/usbd_int.c \
	$(ARMLIB)/at32_usb/usb_drivers/src/usbd_sdr.c \
	$(ARMLIB)/at32_usb/usbd_class/cdc/cdc_class.c

VENDOR_OBJS := $(addprefix $(BUILD)/,$(notdir $(VENDOR_SRCS:.c=.o)))

vpath %.c \
	$(ARMLIB)/at32_sys \
	$(ARMLIB)/at32_sys/cmsis/cm4/device_support \
	$(ARMLIB)/at32_sys/drivers/src \
	$(ARMLIB)/at32_usb/usb_drivers/src \
	$(ARMLIB)/at32_usb/usbd_class/cdc

.PHONY: all check clean size test

all: check

check: $(BUILD)/firmware.bin
	python3 tools/check_image.py $<

$(BUILD):
	mkdir -p $@

$(BUILD)/%.o: src/%.c | $(BUILD)
	$(CC) $(CFLAGS) -MMD -MP -c -o $@ $<

$(BUILD)/%.o: %.c | $(BUILD)
	$(CC) $(VENDOR_CFLAGS) -MMD -MP -c -o $@ $<

$(ASM_OBJ): $(REF)/armsrc/startup_at32f435_437.s | $(BUILD)
	$(CC) $(MCU) -c -o $@ $<

$(GOWIN_OBJ): src/third_party/gowin/fpga_gw_jtag.c | $(BUILD)
	$(CC) $(VENDOR_CFLAGS) -MMD -MP -c -o $@ $<

$(FPGA_BIN): $(FPGA_SRC) | $(BUILD)
	cp $< $@

$(FPGA_OBJ): $(FPGA_BIN) | $(BUILD)
	$(OBJCOPY) -I binary -O elf32-littlearm -B arm \
		--rename-section .data=.fpga_bitstream,alloc,load,readonly,data,contents \
		--redefine-sym _binary_build_fpga_pm5_bin_start=_binary_fpga_pm5_bin_start \
		--redefine-sym _binary_build_fpga_pm5_bin_end=_binary_fpga_pm5_bin_end \
		$< $@

$(BUILD)/firmware.elf: $(APP_OBJS) $(VENDOR_OBJS) $(ASM_OBJ) $(GOWIN_OBJ) $(FPGA_OBJ) ldscript.ld | $(BUILD)
	$(CC) $(LDFLAGS) -o $@ $(APP_OBJS) $(VENDOR_OBJS) $(ASM_OBJ) $(GOWIN_OBJ) $(FPGA_OBJ)
	$(SIZE) $@

$(BUILD)/firmware.bin: $(BUILD)/firmware.elf
	$(OBJCOPY) -O binary $< $@
	@ls -l $@

size: $(BUILD)/firmware.elf
	$(SIZE) $<

$(BUILD)/protocol_test: test/protocol_test.c src/protocol.c | $(BUILD)
	$(HOSTCC) -std=c11 -O2 -Wall -Wextra -Isrc -o $@ test/protocol_test.c src/protocol.c

test: $(BUILD)/protocol_test
	./$(BUILD)/protocol_test

clean:
	rm -rf $(BUILD)

-include $(APP_OBJS:.o=.d)
-include $(VENDOR_OBJS:.o=.d)
-include $(GOWIN_OBJ:.o=.d)
