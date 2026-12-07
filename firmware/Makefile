TARGET := thumbv7em-none-eabi
CARGO_TARGET_DIR ?= $(shell python3 -c "import tomllib,pathlib; p=pathlib.Path('.cargo/config.toml'); print((tomllib.loads(p.read_text()).get('build',{}).get('target-dir','target')) if p.exists() else 'target')")
BUILD_DIR := $(abspath $(CARGO_TARGET_DIR))/$(TARGET)/release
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
