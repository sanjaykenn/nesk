use crate::bus::mapper::cartridge::Board;

const BANK_SIZE: usize = 0x4000;

/// UxROM: Switches the first 16 KB of PRG ROM, while the second 16 KB are fixed to the last bank.
/// Bus conflicts are not emulated.
pub struct Mapper02 {
    bank: usize,
    last_bank: usize,
}

impl Mapper02 {
    pub fn new(prg_size: usize) -> Self {
        Self { bank: 0, last_bank: (prg_size / BANK_SIZE).saturating_sub(1) }
    }
}

impl Board for Mapper02 {
    fn map_prg(&self, address: u16) -> usize {
        let bank = if address < 0xC000 { self.bank } else { self.last_bank };
        bank * BANK_SIZE + address as usize % BANK_SIZE
    }

    fn write_register(&mut self, _address: u16, value: u8) {
        self.bank = value as usize
    }
}
