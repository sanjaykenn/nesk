use crate::bus::mapper::cartridge::Board;
use crate::bus::mapper::utils::Mirroring;

const PRG_BANK_SIZE: usize = 0x2000;
const CHR_BANK_SIZE: usize = 0x0400;

/// Shorter low phases of A12 are ignored, as they also occur between the tiles of a scanline
const MIN_LOW_CYCLES: u8 = 10;

/// MMC3: Counts scanlines by observing the address line A12 of the PPU.
/// It usually rises once per scanline, as background and sprites use different pattern tables.
/// The write protection of the PRG RAM is not emulated.
pub struct Mapper04 {
    prg_banks: usize,
    banks: [u8; 8],
    bank_select: u8,
    mirroring: Option<Mirroring>,
    low_cycles: u8,
    counter: u8,
    counter_start: u8,
    reload: bool,
    irq_enabled: bool,
    irq: bool,
}

impl Mapper04 {
    pub fn new(prg_size: usize) -> Self {
        Self {
            prg_banks: prg_size / PRG_BANK_SIZE,
            banks: [0, 2, 4, 5, 6, 7, 0, 1],
            bank_select: 0,
            mirroring: None,
            low_cycles: 0,
            counter: 0,
            counter_start: 0,
            reload: false,
            irq_enabled: false,
            irq: false,
        }
    }

    fn count_scanline(&mut self) {
        if self.counter == 0 || self.reload {
            self.counter = self.counter_start;
            self.reload = false
        } else {
            self.counter -= 1
        }

        if self.counter == 0 && self.irq_enabled {
            self.irq = true
        }
    }
}

impl Board for Mapper04 {
    fn map_prg(&self, address: u16) -> usize {
        let swapped = self.bank_select & 0x40 != 0;

        let bank = match address >> 13 & 3 {
            0 if !swapped => self.banks[6] as usize,
            2 if swapped => self.banks[6] as usize,
            1 => self.banks[7] as usize,
            3 => self.prg_banks - 1,
            _ => self.prg_banks - 2
        };

        bank * PRG_BANK_SIZE + address as usize % PRG_BANK_SIZE
    }

    fn map_chr(&self, address: u16) -> usize {
        let address = if self.bank_select & 0x80 != 0 { address ^ 0x1000 } else { address };
        let slot = address as usize / CHR_BANK_SIZE;

        let bank = match slot {
            // The first half consists of two banks with 2 KB
            0..4 => self.banks[slot / 2] as usize & !1 | slot & 1,
            _ => self.banks[slot - 2] as usize
        };

        bank * CHR_BANK_SIZE + address as usize % CHR_BANK_SIZE
    }

    fn get_mirroring(&self, hard_wired: Mirroring) -> Mirroring {
        self.mirroring.unwrap_or(hard_wired)
    }

    fn write_register(&mut self, address: u16, value: u8) {
        match address & 0xE001 {
            0x8000 => self.bank_select = value,
            0x8001 => self.banks[self.bank_select as usize & 7] = value,
            0xA000 => self.mirroring = Some(if value & 1 == 0 { Mirroring::Vertical } else { Mirroring::Horizontal }),
            0xC000 => self.counter_start = value,
            0xC001 => self.reload = true,
            0xE000 => {
                self.irq_enabled = false;
                self.irq = false
            },
            0xE001 => self.irq_enabled = true,
            _ => {}
        }
    }

    fn observe_ppu_address(&mut self, address: u16) {
        if address & 0x1000 == 0 {
            self.low_cycles = self.low_cycles.saturating_add(1)
        } else {
            if self.low_cycles >= MIN_LOW_CYCLES {
                self.count_scanline()
            }
            self.low_cycles = 0
        }
    }

    fn get_irq(&self) -> bool {
        self.irq
    }
}
