use std::env;
use std::path::PathBuf;

fn main() {
    let target = env::var("TARGET").expect("TARGET");
    if target != "thumbv7em-none-eabi" {
        return;
    }

    let usb = PathBuf::from("vendor/at32_usb");
    let spl = PathBuf::from("../at32-spl-sys/vendor/at32_sys");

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
    build.define("MISC_MODULE_ENABLED", None);
    build.define("GPIO_MODULE_ENABLED", None);
    build.define("PWC_MODULE_ENABLED", None);
    build.define("FLASH_MODULE_ENABLED", None);
    build.define("SPI_MODULE_ENABLED", None);
    build.define("DMA_MODULE_ENABLED", None);
    build.define("TMR_MODULE_ENABLED", None);
    build.define("USB_MODULE_ENABLED", None);
    build.define("USBD_SUPPORT_WINUSB", Some("0"));

    build.include(&usb);
    build.include(usb.join("usb_drivers/inc"));
    build.include(usb.join("usbd_class/cdc"));
    build.include(&spl);
    build.include(spl.join("cmsis/cm4/core_support"));
    build.include(spl.join("cmsis/cm4/device_support"));
    build.include(spl.join("drivers/inc"));

    build.file(usb.join("usb_drivers/src/usb_core.c"));
    build.file(usb.join("usb_drivers/src/usbd_core.c"));
    build.file(usb.join("usb_drivers/src/usbd_int.c"));
    build.file(usb.join("usb_drivers/src/usbd_sdr.c"));
    build.file(usb.join("usbd_class/cdc/cdc_class.c"));
    build.file("shim/usb_cdc.c");
    build.file("shim/usb_descriptors.c");

    build.warnings(false);
    build.compile("at32_usb");

    println!("cargo:rerun-if-changed=shim/usb_cdc.c");
    println!("cargo:rerun-if-changed=shim/usb_cdc.h");
    println!("cargo:rerun-if-changed=shim/usb_descriptors.c");
    println!("cargo:rerun-if-changed=shim/usb_descriptors.h");
    println!("cargo:rerun-if-changed=vendor/at32_usb");
}
