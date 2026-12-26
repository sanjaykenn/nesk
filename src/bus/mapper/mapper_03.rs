use crate::bus::mapper::cartridge::Board;

const BANK_SIZE: usize = 0x2000;

/// CNROM: Switches the 8 KB of CHR ROM. Bus conflicts are not emulated.
pub struct Mapper03 {
    bank: usize,
}

impl Mapper03 {
    pub fn new() -> Self {
        Self { bank: 0 }
    }
}

impl Board for Mapper03 {
    fn map_prg(&self, address: u16) -> usize {
        address as usize & 0x7FFF
    }

    fn map_chr(&self, address: u16) -> usize {
        self.bank * BANK_SIZE + address as usize
    }

    fn write_register(&mut self, _address: u16, value: u8) {
        self.bank = value as usize
    }
}
