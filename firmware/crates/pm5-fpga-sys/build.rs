use std::env;
use std::path::PathBuf;

fn main() {
    let target = env::var("TARGET").expect("TARGET");
    if target != "thumbv7em-none-eabi" {
        return;
    }

    let spl = PathBuf::from("../at32-spl-sys");
    let spl_vendor = spl.join("vendor/at32_sys");

    let mut build = cc::Build::new();
    build.compiler("arm-none-eabi-gcc");
    build.flag("-mcpu=cortex-m4");
    build.flag("-mthumb");
    build.flag("-mfloat-abi=soft");
    build.flag("-ffunction-sections");
    build.flag("-fdata-sections");
    build.flag("-O2");
    build.flag("-std=c11");
    build.flag("-Wall");
    build.flag("-Wextra");
    build.flag("-Wno-unused-parameter");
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

    build.include("shim");
    build.include("vendor/gowin");
    build.include(spl.join("shim"));
    build.include(&spl_vendor);
    build.include(spl_vendor.join("cmsis/cm4/core_support"));
    build.include(spl_vendor.join("cmsis/cm4/device_support"));
    build.include(spl_vendor.join("drivers/inc"));

    build.file("vendor/gowin/fpga_gw_jtag.c");
    build.file("shim/fpga.c");
    build.file("shim/fpga_ssc.c");

    build.warnings(false);
    build.compile("pm5_fpga");

    println!("cargo:rerun-if-changed=shim/fpga.c");
    println!("cargo:rerun-if-changed=shim/fpga.h");
    println!("cargo:rerun-if-changed=shim/fpga_ssc.c");
    println!("cargo:rerun-if-changed=shim/fpga_ssc.h");
    println!("cargo:rerun-if-changed=shim/fpga_compat.h");
    println!("cargo:rerun-if-changed=vendor/gowin");
    println!("cargo:rerun-if-changed=bitstream/fpga_pm5.bin");
}
