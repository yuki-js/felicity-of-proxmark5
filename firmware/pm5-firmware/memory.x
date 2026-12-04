/* PM5 application memory layout.
 *
 * The bootrom occupies 0x08000000-0x08003fff and jumps to 0x08004000.
 * The last 128 KiB flash block (0x080E0000..0x08100000) is reserved for
 * the persistent card profile. AT32F435RGT7 has 512 KiB of SRAM once the
 * bootrom has set EOPB0. The last 32 bytes of RAM are reserved for the
 * bootrom's common area.
 */
MEMORY
{
    FLASH : ORIGIN = 0x08004000, LENGTH = 1024K - 16K - 128K
    RAM   : ORIGIN = 0x20000000, LENGTH = 512K - 32
}

_stack_start = ORIGIN(RAM) + LENGTH(RAM) - 8;
