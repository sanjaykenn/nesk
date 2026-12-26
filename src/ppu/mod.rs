use crate::ppu::background::Background;
use crate::ppu::foreground::Foreground;
use crate::ppu::open_bus::OpenBus;
use crate::ppu::registers::{Registers, VRAMAddress};
use crate::{Region, HEIGHT, PIXEL_SIZE, WIDTH};

mod utils;
mod registers;
mod background;
mod sprites;
mod oam;
mod foreground;
mod ppu;
mod memory;
mod colors;
mod open_bus;

pub struct PPU {
    region: Region,
    register: Registers,
    palette_ram: [u8; 0x20],
    /// Reading the status right before the vertical blank prevents its flag from being set
    suppress_vertical_blank: bool,
    dma: Option<u8>,
    scanline: usize,
    cycle: usize,
    odd_frame: bool,
    skip_cycle: bool,
    ppu_data_buffer: u8,
    open_bus: OpenBus,
    transfer_address: VRAMAddress,
    address_latch: bool,
    background: Background,
    foreground: Foreground,
    /// Located on the heap, as it is too large for the default stack of WebAssembly
    pixels: Box<[[[u8; PIXEL_SIZE]; WIDTH]; HEIGHT]>,
    render: bool,
}

pub trait PPUMemory {
    fn read(&mut self, address: u16) -> u8;
    fn write(&mut self, address: u16, value: u8);
    /// Called in each cycle. Without rendering, the PPU permanently outputs the given address.
    /// Otherwise it is `None` and the address of the last access remains.
    fn tick(&mut self, address: Option<u16>);
}

pub enum PPURegister {
    Control,
    Mask,
    Status,
    OAMAddress,
    OAMData,
    Scroll,
    VRAMAddress,
    VRAMData,
    DMA
}
