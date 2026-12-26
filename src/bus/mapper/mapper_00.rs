use crate::bus::mapper::cartridge::Board;

/// NROM: No bank switching, 16 KB of PRG ROM are mirrored
pub struct Mapper00;

impl Board for Mapper00 {
    fn map_prg(&self, address: u16) -> usize {
        address as usize & 0x7FFF
    }
}
