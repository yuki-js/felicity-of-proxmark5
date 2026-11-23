#include <stdint.h>

#include "at32f435_437.h"
#include "board.h"
#include "fpga.h"
#include "fpga_ssc.h"
#include "protocol.h"
#include "usb_cdc.h"

extern uint32_t __data_src_start__[];
extern uint32_t __data_start__[];
extern uint32_t __data_end__[];
extern uint32_t __bss_start__[];
extern uint32_t __bss_end__[];

int main(void);

/* The vendor startup calls SystemInit() and then this function. Copy the
 * initialised data before touching any globals, clear BSS, and enter main(). */
void Vector(void) {
    uint32_t *src = __data_src_start__;
    uint32_t *dst = __data_start__;

    while (dst < __data_end__) {
        *dst++ = *src++;
    }

    dst = __bss_start__;
    while (dst < __bss_end__) {
        *dst++ = 0;
    }

    SCB->VTOR = 0x08004000;

    main();

    for (;;) {
    }
}

int main(void) {
    int usb_configured = -1;

    board_init();

    if (usb_cdc_init() != 0) {
        for (;;) {
            board_delay_ms(250);
        }
    }

    protocol_init(usb_cdc_write, board_reboot_to_bootloader, fpga_read_info, fpga_ssc_test,
                  fpga_felica_poll);

    for (;;) {
        uint8_t buf[64];
        int connected = usb_cdc_connected();
        int n;

        if (connected != usb_configured) {
            board_led_a(connected);
            usb_configured = connected;
        }

        n = usb_cdc_read(buf, sizeof(buf));
        if (n > 0) {
            protocol_feed(buf, (size_t)n);
        }
    }
}
