#include "usb_cdc.h"

#include <string.h>

#include "usb_descriptors.h"

#include "at32f435_437_crm.h"
#include "at32f435_437_gpio.h"
#include "at32f435_437_misc.h"
#include "usb_conf.h"
#include "usb_core.h"
#include "usbd_int.h"
#include "cdc_class.h"

/* Provided by the at32-spl-sys board shim. */
extern void board_delay_ms(uint32_t ms);

#define USB_TX_TIMEOUT_LOOPS 2000000U

static otg_core_type otg_core;
static usbd_core_type *udev = &otg_core.dev;
volatile int usb_cdc_last_status = -1;

void usb_delay_ms(uint32_t ms) {
    board_delay_ms(ms);
}

void OTG_IRQ_HANDLER(void) {
    usbd_irq_handler(&otg_core);
}

/* The AT32 PAC names the OTG2 vector OTGFS2; the vendor macro uses
 * OTGFS2_IRQHandler. Provide both strong symbols so the PAC vector reaches
 * the same handler. */
void OTGFS2(void) {
    usbd_irq_handler(&otg_core);
}

static void usb_gpio_init(void) {
    gpio_init_type init;

    crm_periph_clock_enable(OTG_PIN_GPIO_CLOCK, TRUE);

    gpio_default_para_init(&init);
    init.gpio_drive_strength = GPIO_DRIVE_STRENGTH_STRONGER;
    init.gpio_out_type = GPIO_OUTPUT_PUSH_PULL;
    init.gpio_mode = GPIO_MODE_MUX;
    init.gpio_pull = GPIO_PULL_NONE;
    init.gpio_pins = OTG_PIN_DP | OTG_PIN_DM;
    gpio_init(OTG_PIN_GPIO, &init);

    gpio_pin_mux_config(OTG_PIN_GPIO, OTG_PIN_DP_SOURCE, OTG_PIN_MUX);
    gpio_pin_mux_config(OTG_PIN_GPIO, OTG_PIN_DM_SOURCE, OTG_PIN_MUX);
}

int usb_cdc_init(void) {
    usb_gpio_init();

    crm_periph_clock_enable(OTG_CLOCK, TRUE);

    /* 288 MHz / 6 = 48 MHz. The default USB clock source is PLL. */
    crm_usb_clock_div_set(CRM_USB_DIV_6);

    nvic_irq_enable(OTG_IRQ, 0, 0);
    usb_sts_type status = usbd_init(&otg_core, USB_FULL_SPEED_CORE_ID, USB_ID, &cdc_class_handler, &cdc_desc_handler);
    usb_cdc_last_status = (int)status;
    if (status != USB_OK) {
        return -1;
    }

    /* The CDC ACM class has no SOF work. Disabling the 1 kHz interrupt keeps
     * the main loop quiet. */
    usb_global_interrupt_enable(udev->usb_reg, USB_OTG_SOF_INT, FALSE);
    return 0;
}

int usb_cdc_status_get(void) {
    return usb_cdc_last_status;
}

int usb_cdc_connected(void) {
    return udev->conn_state == USB_CONN_STATE_CONFIGURED;
}

int usb_cdc_read(uint8_t *buf, uint16_t max_len) {
    cdc_struct_type *cdc = (cdc_struct_type *)udev->class_handler->pdata;
    uint32_t primask;
    uint16_t n;

    if (max_len == 0) {
        return 0;
    }

    primask = __get_PRIMASK();
    __disable_irq();

    if (!cdc->g_rx_completed) {
        __set_PRIMASK(primask);
        return 0;
    }

    n = cdc->g_rxlen;
    if (n > max_len) {
        n = max_len;
    }
    if (n > 0) {
        memcpy(buf, cdc->g_rx_buff, n);
    }

    cdc->g_rx_completed = 0;
    usbd_ept_recv(udev, USBD_CDC_BULK_OUT_EPT, cdc->g_rx_buff, USBD_CDC_OUT_MAXPACKET_SIZE);

    __set_PRIMASK(primask);
    return n;
}

static int wait_tx_complete(cdc_struct_type *cdc) {
    for (uint32_t i = 0; i < USB_TX_TIMEOUT_LOOPS; i++) {
        if (cdc->g_tx_completed) {
            return 0;
        }
        if (udev->conn_state != USB_CONN_STATE_CONFIGURED) {
            return -1;
        }
    }
    return -1;
}

int usb_cdc_write(const uint8_t *data, uint16_t len) {
    cdc_struct_type *cdc = (cdc_struct_type *)udev->class_handler->pdata;

    if (udev->conn_state != USB_CONN_STATE_CONFIGURED) {
        return -1;
    }
    if (!cdc->g_tx_completed) {
        if (wait_tx_complete(cdc) != 0) {
            return -1;
        }
    }

    if (usb_vcp_send_data(udev, (uint8_t *)data, len) != SUCCESS) {
        return -1;
    }
    if (wait_tx_complete(cdc) != 0) {
        return -1;
    }

    /* A host read that asked for more than a 64-byte multiple needs a
     * terminating short packet. */
    if ((len & (USBD_CDC_IN_MAXPACKET_SIZE - 1)) == 0) {
        if (usb_vcp_send_data(udev, NULL, 0) != SUCCESS) {
            return -1;
        }
        if (wait_tx_complete(cdc) != 0) {
            return -1;
        }
    }

    return 0;
}
