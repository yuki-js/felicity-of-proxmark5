/*
 * PM5 application linker script.
 *
 * The bootrom occupies 0x08000000-0x08003fff and jumps to 0x08004000.
 * AT32F435RGT7 has 512 KiB of SRAM once the bootrom has set EOPB0; the
 * bootrom does that before it starts the OS image.
 */

ENTRY(Reset_Handler)

PHDRS
{
    text PT_LOAD FLAGS(5);
    data PT_LOAD FLAGS(6);
}

MEMORY
{
    FLASH (rx)  : ORIGIN = 0x08004000, LENGTH = 1024K - 16K
    RAM   (rwx) : ORIGIN = 0x20000000, LENGTH = 512K - 32
}

/* The bootrom jumps with this stack pointer. Keep the top 64 KiB for the
 * stack and leave the last 32 bytes alone: the bootrom keeps its common area
 * there. */
_stack_end   = ORIGIN(RAM) + LENGTH(RAM) - 8;
_stack_start = _stack_end - 64K;

SECTIONS
{
    .isr_vector : {
        KEEP(*(.isr_vector))
    } > FLASH :text

    .text : {
        *(.text.Reset_Handler)
        *(.text*)
        *(.rodata*)
        *(.glue_7)
        *(.glue_7t)
        *(.eh_frame*)
        KEEP(*(.fpga_bitstream))
        . = ALIGN(4);
    } > FLASH :text

    .data : {
        __data_start__ = .;
        *(.data*)
        *(.ramfunc*)
        . = ALIGN(4);
        __data_end__ = .;
    } > RAM AT> FLASH :data

    __data_src_start__ = LOADADDR(.data);

    .bss (NOLOAD) : {
        __bss_start__ = .;
        *(.bss*)
        *(COMMON)
        . = ALIGN(4);
        __bss_end__ = .;
    } > RAM

    ASSERT(__bss_end__ <= _stack_start, "firmware: .bss overlaps the 64 KiB stack")

    /DISCARD/ : {
        *(.ARM.exidx*)
        *(.ARM.extab*)
    }
}
