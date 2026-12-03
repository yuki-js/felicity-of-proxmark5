use std::env;
use std::path::PathBuf;

fn main() {
    let target = env::var("TARGET").expect("TARGET");
    if target != "thumbv7em-none-eabi" {
        return;
    }

    let vendor = PathBuf::from("vendor/at32_sys");

    let mut build = cc::Build::new();
    build.compiler("arm-none-eabi-gcc");
    build.flag("-mcpu=cortex-m4");
    build.flag("-mthumb");
    build.flag("-mfloat-abi=soft");
    build.flag("-ffunction-sections");
    build.flag("-fdata-sections");
    build.flag("-O2");
    build.flag("-std=c11");
    build.define("CHIP_AT32F435_37", None);
    build.define("AT32F435RGT7", None);
    build.define("USE_STDPERIPH_DRIVER", None);
    build.define("AT_START_F435_V1", None);
    build.define("CRM_MODULE_ENABLED", None);
    build.define("GPIO_MODULE_ENABLED", None);
    build.define("PWC_MODULE_ENABLED", None);
    build.define("FLASH_MODULE_ENABLED", None);
    build.define("MISC_MODULE_ENABLED", None);
    build.define("SPI_MODULE_ENABLED", None);
    build.define("DMA_MODULE_ENABLED", None);
    build.define("TMR_MODULE_ENABLED", None);
    build.define("USART_MODULE_ENABLED", None);
    build.define("USB_MODULE_ENABLED", None);

    build.include(&vendor);
    build.include(vendor.join("cmsis/cm4/core_support"));
    build.include(vendor.join("cmsis/cm4/device_support"));
    build.include(vendor.join("drivers/inc"));

    build.file(vendor.join("drivers/src/at32f435_437_crm.c"));
    build.file(vendor.join("drivers/src/at32f435_437_dma.c"));
    build.file(vendor.join("drivers/src/at32f435_437_flash.c"));
    build.file(vendor.join("drivers/src/at32f435_437_gpio.c"));
    build.file(vendor.join("drivers/src/at32f435_437_misc.c"));
    build.file(vendor.join("drivers/src/at32f435_437_pwc.c"));
    build.file(vendor.join("drivers/src/at32f435_437_spi.c"));
    build.file(vendor.join("drivers/src/at32f435_437_tmr.c"));
    build.file(vendor.join("drivers/src/at32f435_437_usart.c"));
    build.file(vendor.join("drivers/src/at32f435_437_usb.c"));
    build.file(vendor.join("cmsis/cm4/device_support/system_at32f435_437.c"));
    build.file("shim/spl_glue.c");

    build.warnings(false);
    build.compile("at32_spl");

    println!("cargo:rerun-if-changed=shim/spl_glue.c");
    println!("cargo:rerun-if-changed=shim/board.h");
    println!("cargo:rerun-if-changed=vendor/at32_sys");
}
