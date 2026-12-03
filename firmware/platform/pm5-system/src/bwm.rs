//! BWM (battery/wireless module) UART transport.
//!
//! The BWM is an ESP32-C2 on UART4 (PA0/PA1). It bridges BLE and WiFi to the
//! AT32 with the `app_com` framing. This module owns the UART4 DMA receive
//! ring, the frame parser, the host-byte ring, and the `SEND_FORWARD_DATA`
//! transmitter. It does not know about FeliCa; the application sees a byte
//! pipe.
//!
//! The initial baud is probed because the ESP keeps its UART rate across an
//! AT32-only reset. This build starts at 460800 and falls back to 921600.

use at32_spl_sys::{
    CRM_DMA1_PERIPH_CLOCK, CRM_GPIOA_PERIPH_CLOCK, CRM_UART4_PERIPH_CLOCK, DMA1MUX_CHANNEL2_BASE,
    DMA1_BASE, DMA1_CHANNEL2_BASE, DMA_DIR_PERIPHERAL_TO_MEMORY, DMA_PRIORITY_MEDIUM, DmaInitType,
    GPIO_A, GPIO_PULL_NONE, USART_DATA_8BITS, USART_PARITY_NONE, USART_RDBF_FLAG, USART_ROERR_FLAG,
    USART_STOP_1_BIT, USART_TDBE_FLAG, USART_TDC_FLAG, UART4_BASE, crm_periph_clock_enable,
    dma_channel_enable, dma_data_number_get, dma_init, dma_reset, dmamux_enable, dmamux_init,
    spl_gpio_mux, spl_gpio_mux_init, usart_data_receive, usart_data_transmit,
    usart_dma_receiver_enable, usart_enable, usart_flag_get, usart_init,
    usart_parity_selection_config, usart_receiver_enable, usart_transmitter_enable,
};

const RX_RING_SZ: usize = 16 * 1024;
const HOST_RING_SZ: usize = 4096;
const FRAME_MAX: usize = 4096;

const BWM_HDR_HOST_1: u8 = 0x7c;
const BWM_HDR_HOST_2: u8 = 0xc7;
const BWM_HDR_BCAST_1: u8 = 0xd2;
const BWM_HDR_BCAST_2: u8 = 0xd3;
const BWM_HDR_RESP_1: u8 = 0x2d;
const BWM_HDR_RESP_2: u8 = 0x3d;

const BWM_CMD_SEND_FORWARD_DATA: u16 = 5000;
const BWM_CMD_DATA_FORWARD: u16 = 8089;
const BWM_CMD_LINK_STATE: u16 = 8092;
const BWM_CMD_GET_UART_BAUD: u16 = 1009;

const BWM_BAUD_FIRST: u32 = 460_800;
const BWM_BAUD_SECOND: u32 = 921_600;

/// DMA receive ring. The DMA engine writes into this buffer continuously.
static mut RX_RING: [u8; RX_RING_SZ] = [0; RX_RING_SZ];

fn rx_ring_ptr() -> *mut u8 {
    core::ptr::addr_of_mut!(RX_RING) as *mut u8
}

fn uart4() -> *mut core::ffi::c_void {
    UART4_BASE as *mut core::ffi::c_void
}

fn crc16_update(mut crc: u16, byte: u8) -> u16 {
    crc ^= (byte as u16) << 8;
    for _ in 0..8 {
        crc = if crc & 0x8000 != 0 {
            (crc << 1) ^ 0x1021
        } else {
            crc << 1
        };
    }
    crc
}

fn crc16(data: &[u8]) -> u16 {
    data.iter()
        .fold(0xffffu16, |crc, &byte| crc16_update(crc, byte))
}

fn configure_uart_base(baud: u32) {
    unsafe {
        crm_periph_clock_enable(CRM_GPIOA_PERIPH_CLOCK, 1);
        crm_periph_clock_enable(CRM_UART4_PERIPH_CLOCK, 1);
        spl_gpio_mux_init(GPIO_A, (1 << 0) | (1 << 1), GPIO_PULL_NONE);
        spl_gpio_mux(GPIO_A, 0, 8);
        spl_gpio_mux(GPIO_A, 1, 8);
        usart_enable(uart4(), 0);
        usart_init(uart4(), baud, USART_DATA_8BITS, USART_STOP_1_BIT);
        usart_parity_selection_config(uart4(), USART_PARITY_NONE);
        usart_transmitter_enable(uart4(), 1);
        usart_receiver_enable(uart4(), 1);
    }
}

fn configure_polled(baud: u32) {
    configure_uart_base(baud);
    unsafe {
        usart_enable(uart4(), 1);
    }
}

fn configure_dma(baud: u32) {
    configure_uart_base(baud);

    unsafe {
        crm_periph_clock_enable(CRM_DMA1_PERIPH_CLOCK, 1);
        dmamux_enable(DMA1_BASE as *mut core::ffi::c_void, 1);
        dma_reset(DMA1_CHANNEL2_BASE as *mut core::ffi::c_void);
    }

    let mut init = DmaInitType {
        peripheral_base_addr: (UART4_BASE + 0x04) as u32,
        memory_base_addr: rx_ring_ptr() as u32,
        direction: DMA_DIR_PERIPHERAL_TO_MEMORY,
        buffer_size: RX_RING_SZ as u16,
        peripheral_inc_enable: 0,
        memory_inc_enable: 1,
        peripheral_data_width: 0,
        memory_data_width: 0,
        loop_mode_enable: 1,
        priority: DMA_PRIORITY_MEDIUM,
    };

    unsafe {
        dma_init(DMA1_CHANNEL2_BASE as *mut core::ffi::c_void, &mut init);
        dmamux_init(
            DMA1MUX_CHANNEL2_BASE as *mut core::ffi::c_void,
            at32_spl_sys::DMAMUX_DMAREQ_ID_UART4_RX,
        );
        usart_dma_receiver_enable(uart4(), 1);
        dma_channel_enable(DMA1_CHANNEL2_BASE, true);
        usart_enable(uart4(), 1);
    }
}

fn uart_write(data: &[u8]) {
    unsafe {
        for &byte in data {
            while usart_flag_get(uart4(), USART_TDBE_FLAG) == 0 {}
            usart_data_transmit(uart4(), byte as u16);
        }
        while usart_flag_get(uart4(), USART_TDC_FLAG) == 0 {}
    }
}

fn uart_read() -> Option<u8> {
    unsafe {
        if usart_flag_get(uart4(), USART_ROERR_FLAG) != 0 {
            let base = uart4() as *mut u32;
            let _ = core::ptr::read_volatile(base);
            let _ = core::ptr::read_volatile(base.add(1));
        }
        if usart_flag_get(uart4(), USART_RDBF_FLAG) != 0 {
            Some(usart_data_receive(uart4()) as u8)
        } else {
            None
        }
    }
}

fn uart_drain() {
    while uart_read().is_some() {}
}

fn send_get_baud() {
    let command = BWM_CMD_GET_UART_BAUD.to_le_bytes();
    let mut frame = [0u8; 8];
    frame[0] = BWM_HDR_HOST_1;
    frame[1] = BWM_HDR_HOST_2;
    frame[2] = command[0];
    frame[3] = command[1];
    frame[4] = 0;
    frame[5] = 0;
    let crc = crc16(&frame[..6]);
    frame[6] = (crc & 0xff) as u8;
    frame[7] = (crc >> 8) as u8;
    uart_write(&[0x55, 0x55, 0x55, 0x55]);
    crate::board::delay_ms(10);
    uart_write(&frame);
}

/// Sends `GET_UART_BAUD` at the current baud and waits for a slave response.
fn probe_current_baud() -> bool {
    uart_drain();
    send_get_baud();

    let mut previous = 0u8;
    let mut idle = 0u32;
    let mut total = 0u32;
    loop {
        if let Some(byte) = uart_read() {
            if (previous == BWM_HDR_RESP_1 && byte == BWM_HDR_RESP_2)
                || (previous == BWM_HDR_BCAST_1 && byte == BWM_HDR_BCAST_2)
            {
                return true;
            }
            previous = byte;
            idle = 0;
        } else {
            idle += 1;
            if idle > 2_000_000 {
                return false;
            }
        }
        total += 1;
        if total > 4_000_000 {
            return false;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Header1,
    Header2,
    CommandLow,
    CommandHigh,
    LengthLow,
    LengthHigh,
    Payload,
    CrcLow,
    CrcHigh,
}

struct Parser {
    state: State,
    header: u8,
    command: u16,
    length: u16,
    position: usize,
    crc_calc: u16,
    crc_recv: u16,
    payload: [u8; FRAME_MAX],
}

impl Parser {
    fn new() -> Self {
        Self {
            state: State::Header1,
            header: 0,
            command: 0,
            length: 0,
            position: 0,
            crc_calc: 0xffff,
            crc_recv: 0,
            payload: [0; FRAME_MAX],
        }
    }

    fn reset(&mut self) {
        self.state = State::Header1;
        self.position = 0;
    }

    fn feed(&mut self, byte: u8, host: &mut HostRing, link: &mut LinkState) {
        match self.state {
            State::Header1 => {
                if byte == BWM_HDR_BCAST_1 || byte == BWM_HDR_RESP_1 {
                    self.header = byte;
                    self.crc_calc = crc16_update(0xffff, byte);
                    self.state = State::Header2;
                }
            }
            State::Header2 => {
                let expected = if self.header == BWM_HDR_BCAST_1 {
                    BWM_HDR_BCAST_2
                } else {
                    BWM_HDR_RESP_2
                };
                if byte == expected {
                    self.crc_calc = crc16_update(self.crc_calc, byte);
                    self.state = State::CommandLow;
                } else {
                    self.reset();
                }
            }
            State::CommandLow => {
                self.command = byte as u16;
                self.crc_calc = crc16_update(self.crc_calc, byte);
                self.state = State::CommandHigh;
            }
            State::CommandHigh => {
                self.command |= (byte as u16) << 8;
                self.crc_calc = crc16_update(self.crc_calc, byte);
                self.state = State::LengthLow;
            }
            State::LengthLow => {
                self.length = byte as u16;
                self.crc_calc = crc16_update(self.crc_calc, byte);
                self.state = State::LengthHigh;
            }
            State::LengthHigh => {
                self.length |= (byte as u16) << 8;
                self.crc_calc = crc16_update(self.crc_calc, byte);
                if self.length as usize > FRAME_MAX {
                    self.reset();
                } else {
                    self.position = 0;
                    self.state = State::Payload;
                }
            }
            State::Payload => {
                if self.position < FRAME_MAX {
                    self.payload[self.position] = byte;
                }
                self.position += 1;
                self.crc_calc = crc16_update(self.crc_calc, byte);
                if self.position >= self.length as usize {
                    self.state = State::CrcLow;
                }
            }
            State::CrcLow => {
                self.crc_recv = byte as u16;
                self.state = State::CrcHigh;
            }
            State::CrcHigh => {
                self.crc_recv |= (byte as u16) << 8;
                if self.crc_recv == self.crc_calc {
                    self.on_frame(host, link);
                }
                self.reset();
            }
        }
    }

    fn on_frame(&self, host: &mut HostRing, link: &mut LinkState) {
        if self.header != BWM_HDR_BCAST_1 {
            return;
        }
        match self.command {
            BWM_CMD_DATA_FORWARD => host.push(&self.payload[..self.length as usize]),
            BWM_CMD_LINK_STATE => {
                if self.length >= 2 {
                    link.ble = self.payload[0] != 0;
                    link.wifi = self.payload[1] != 0;
                }
            }
            _ => {}
        }
    }
}

struct HostRing {
    buffer: [u8; HOST_RING_SZ],
    head: usize,
    tail: usize,
}

impl HostRing {
    fn new() -> Self {
        Self {
            buffer: [0; HOST_RING_SZ],
            head: 0,
            tail: 0,
        }
    }

    fn free(&self) -> usize {
        if self.head >= self.tail {
            HOST_RING_SZ - (self.head - self.tail)
        } else {
            self.tail - self.head
        }
    }

    fn push(&mut self, data: &[u8]) {
        if data.len() > self.free() {
            /* A partial host frame is useless. Drop the backlog and let the
             * application decoder resynchronise on the magic. */
            self.head = 0;
            self.tail = 0;
            return;
        }
        for &byte in data {
            self.buffer[self.head] = byte;
            self.head = (self.head + 1) % HOST_RING_SZ;
        }
    }

    fn read(&mut self, out: &mut [u8]) -> usize {
        let mut count = 0usize;
        while count < out.len() && self.tail != self.head {
            out[count] = self.buffer[self.tail];
            self.tail = (self.tail + 1) % HOST_RING_SZ;
            count += 1;
        }
        count
    }
}

#[derive(Default)]
struct LinkState {
    ble: bool,
    wifi: bool,
}

/// BWM transport state owned by the system services.
pub struct Bwm {
    parser: Parser,
    host: HostRing,
    link: LinkState,
    available: bool,
    baud: u32,
    rx_tail: u16,
}

impl Bwm {
    /// Creates the transport state without touching the hardware.
    pub fn new() -> Self {
        Self {
            parser: Parser::new(),
            host: HostRing::new(),
            link: LinkState::default(),
            available: false,
            baud: 0,
            rx_tail: 0,
        }
    }

    /// Probes the ESP and starts the UART4 DMA ring. Returns false when the
    /// ESP does not answer; the rest of the firmware still runs.
    pub fn init(&mut self) -> bool {
        for &baud in &[BWM_BAUD_FIRST, BWM_BAUD_SECOND] {
            configure_polled(baud);
            if probe_current_baud() {
                configure_dma(baud);
                self.parser.reset();
                self.host = HostRing::new();
                self.link = LinkState::default();
                self.rx_tail = 0;
                self.baud = baud;
                self.available = true;
                return true;
            }
        }
        self.available = false;
        false
    }

    /// Drains the DMA ring and parses every complete frame.
    pub fn poll(&mut self) {
        if !self.available {
            return;
        }

        let head = (RX_RING_SZ as u16 - dma_data_number_get(DMA1_CHANNEL2_BASE))
            & (RX_RING_SZ as u16 - 1);
        while self.rx_tail != head {
            let byte = unsafe {
                core::ptr::read_volatile(rx_ring_ptr().add(self.rx_tail as usize))
            };
            self.rx_tail = (self.rx_tail + 1) & (RX_RING_SZ as u16 - 1);
            self.parser.feed(byte, &mut self.host, &mut self.link);
        }
    }

    /// Reads host-protocol bytes forwarded by the ESP.
    pub fn read(&mut self, out: &mut [u8]) -> usize {
        self.poll();
        self.host.read(out)
    }

    /// Wraps one host-protocol frame in `SEND_FORWARD_DATA` and writes it.
    pub fn write(&mut self, data: &[u8]) {
        if !self.available || data.is_empty() || data.len() > FRAME_MAX {
            return;
        }

        let mut frame = [0u8; FRAME_MAX + 8];
        frame[0] = BWM_HDR_HOST_1;
        frame[1] = BWM_HDR_HOST_2;
        let command = BWM_CMD_SEND_FORWARD_DATA.to_le_bytes();
        frame[2] = command[0];
        frame[3] = command[1];
        let length = (data.len() as u16).to_le_bytes();
        frame[4] = length[0];
        frame[5] = length[1];
        frame[6..6 + data.len()].copy_from_slice(data);
        let crc = crc16(&frame[..6 + data.len()]);
        let end = 6 + data.len();
        frame[end] = (crc & 0xff) as u8;
        frame[end + 1] = (crc >> 8) as u8;

        /* The ESP light-sleeps after a quiet period and loses the bytes whose
         * edges wake it. A disposable preamble is cheaper than tracking the
         * module's awake window. */
        uart_write(&[0x55, 0x55, 0x55, 0x55]);
        crate::board::delay_ms(10);
        uart_write(&frame[..end + 2]);
    }

    /// Returns true when a BLE or WiFi client is connected to the ESP.
    pub fn connected(&self) -> bool {
        self.link.ble || self.link.wifi
    }

    /// Returns true when the ESP answered the boot probe.
    pub fn available(&self) -> bool {
        self.available
    }

    /// Returns the negotiated UART baud, or 0 when the ESP is absent.
    pub fn baud(&self) -> u32 {
        self.baud
    }
}
