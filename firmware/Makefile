TARGET := thumbv7em-none-eabi
BUILD := build

.PHONY: all test build clean

all: build

test:
	cargo test -p pm5-core

build:
	cargo build --release -p pm5-firmware --target $(TARGET)
	mkdir -p $(BUILD)
	arm-none-eabi-objcopy -O binary target/$(TARGET)/release/pm5-firmware $(BUILD)/smoke.bin
	python3 tools/check_image.py $(BUILD)/smoke.bin
	@echo "built $(BUILD)/smoke.bin: vector table and wfi loop only; do not flash"

clean:
	cargo clean
	rm -rf $(BUILD)
