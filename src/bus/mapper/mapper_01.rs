use crate::bus::mapper::cartridge::Board;
use crate::bus::mapper::ines::RomFile;
use crate::bus::mapper::utils::Mirroring;

const PRG_BANK_SIZE: usize = 0x4000;
const PRG_RAM_BANK_SIZE: usize = 0x2000;
const CHR_BANK_SIZE: usize = 0x1000;

/// The address lines of MMC1 only reach 256 KB, larger cartridges use a CHR line to select the half
const PRG_BANKS_PER_HALF: usize = 16;

/// MMC1: Registers are written bit by bit, starting with the lowest one
pub struct Mapper01 {
    prg_banks: usize,
    prg_ram_size: usize,
    shift: u8,
    shift_count: u8,
    control: u8,
    chr_bank_0: u8,
    chr_bank_1: u8,
    prg_bank: u8,
}

impl Mapper01 {
    pub fn new(rom: &RomFile) -> Self {
        Self {
            prg_banks: rom.prg_rom.len() / PRG_BANK_SIZE,
            prg_ram_size: rom.prg_ram_size,
            shift: 0,
            shift_count: 0,
            control: 0x0C,
            chr_bank_0: 0,
            chr_bank_1: 0,
            prg_bank: 0,
        }
    }
}

impl Board for Mapper01 {
    fn map_prg(&self, address: u16) -> usize {
        let bank = self.prg_bank as usize & 0x0F;
        let upper = address >= 0xC000;

        let bank = match self.control >> 2 & 3 {
            0 | 1 => bank & !1 | upper as usize,
            2 => if upper { bank } else { 0 },
            _ => if upper { self.prg_banks.min(PRG_BANKS_PER_HALF) - 1 } else { bank },
        };

        let half = if self.prg_banks > PRG_BANKS_PER_HALF { self.chr_bank_0 as usize >> 4 } else { 0 };
        (half * PRG_BANKS_PER_HALF + bank) * PRG_BANK_SIZE + address as usize % PRG_BANK_SIZE
    }

    fn map_prg_ram(&self, address: u16) -> Option<usize> {
        if self.prg_bank & 0x10 != 0 {
            return None
        }

        // Cartridges with more than 8 KB use the CHR lines to select the bank
        let bank = match self.prg_ram_size {
            0x4000 => self.chr_bank_0 >> 3 & 1,
            0x8000 => self.chr_bank_0 >> 2 & 3,
            _ => 0
        };

        Some(bank as usize * PRG_RAM_BANK_SIZE + address as usize % PRG_RAM_BANK_SIZE)
    }

    fn map_chr(&self, address: u16) -> usize {
        let upper = address >= 0x1000;

        let bank = if self.control & 0x10 == 0 {
            self.chr_bank_0 & !1 | upper as u8
        } else if upper {
            self.chr_bank_1
        } else {
            self.chr_bank_0
        };

        bank as usize * CHR_BANK_SIZE + address as usize % CHR_BANK_SIZE
    }

    fn get_mirroring(&self, _hard_wired: Mirroring) -> Mirroring {
        match self.control & 3 {
            0 => Mirroring::SingleLower,
            1 => Mirroring::SingleUpper,
            2 => Mirroring::Vertical,
            _ => Mirroring::Horizontal
        }
    }

    fn ignores_consecutive_writes(&self) -> bool {
        true
    }

    fn write_register(&mut self, address: u16, value: u8) {
        if value & 0x80 != 0 {
            self.shift = 0;
            self.shift_count = 0;
            self.control |= 0x0C;
            return
        }

        self.shift |= (value & 1) << self.shift_count;
        self.shift_count += 1;

        if self.shift_count == 5 {
            match address >> 13 & 3 {
                0 => self.control = self.shift,
                1 => self.chr_bank_0 = self.shift,
                2 => self.chr_bank_1 = self.shift,
                _ => self.prg_bank = self.shift
            }

            self.shift = 0;
            self.shift_count = 0
        }
    }
}
