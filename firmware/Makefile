TARGET := thumbv7em-none-eabi
BUILD_DIR := target/$(TARGET)/release
IMAGE := $(BUILD_DIR)/felicity-pm5.bin

.PHONY: all build clean test

all: build

test:
	cargo test -p pm5-felica -p pm5-protocol

build:
	cargo build --release -p pm5-firmware --target $(TARGET)
	arm-none-eabi-objcopy -O binary $(BUILD_DIR)/felicity-pm5 $(IMAGE)
	python3 ../tools/check_image.py $(IMAGE)

clean:
	cargo clean
