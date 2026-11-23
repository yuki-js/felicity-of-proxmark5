TARGET := thumbv7em-none-eabi
BUILD := build

.PHONY: all build clean test

all: build

test:
	cargo test -p pm5-felica -p pm5-protocol

build:
	cargo build --release -p pm5-firmware --target $(TARGET)
	mkdir -p $(BUILD)
	arm-none-eabi-objcopy -O binary target/$(TARGET)/release/felicity-pm5 $(BUILD)/felicity-pm5.bin
	python3 tools/check_image.py $(BUILD)/felicity-pm5.bin

clean:
	cargo clean
	rm -rf $(BUILD)
