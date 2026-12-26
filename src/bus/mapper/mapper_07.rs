use crate::bus::mapper::cartridge::Board;
use crate::bus::mapper::utils::Mirroring;

const BANK_SIZE: usize = 0x8000;

/// AxROM: Switches the 32 KB of PRG ROM and selects a single nametable. Bus conflicts are not emulated.
pub struct Mapper07 {
    bank: usize,
    upper_nametable: bool,
}

impl Mapper07 {
    pub fn new() -> Self {
        Self { bank: 0, upper_nametable: false }
    }
}

impl Board for Mapper07 {
    fn map_prg(&self, address: u16) -> usize {
        self.bank * BANK_SIZE + address as usize % BANK_SIZE
    }

    fn get_mirroring(&self, _hard_wired: Mirroring) -> Mirroring {
        if self.upper_nametable { Mirroring::SingleUpper } else { Mirroring::SingleLower }
    }

    fn write_register(&mut self, _address: u16, value: u8) {
        self.bank = value as usize & 0x07;
        self.upper_nametable = value & 0x10 != 0
    }
}
