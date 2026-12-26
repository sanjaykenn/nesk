use crate::ppu::{memory, PPUMemory};
use crate::ppu::registers::{Registers, VRAMAddress};

pub struct Background {
    shifter_pattern_low: u16,
    shifter_pattern_high: u16,
    shifter_attribute_low: u16,
    shifter_attribute_high: u16,
    pattern_table_tile: u8,
    palette: u8,
    pattern_table_tile_low: u8,
    pattern_table_tile_high: u8,
}

impl Background {
    pub fn new() -> Self {
        Self {
            shifter_pattern_low: 0,
            shifter_pattern_high: 0,
            shifter_attribute_low: 0,
            shifter_attribute_high: 0,
            pattern_table_tile: 0,
            palette: 0,
            pattern_table_tile_low: 0,
            pattern_table_tile_high: 0,
        }
    }

    pub fn tick(&mut self, cycle: usize, registers: &mut Registers, memory: &mut dyn PPUMemory, transfer_address: &VRAMAddress) {
        if cycle >= 2 && cycle < 338 {
            self.shift_registers(registers);
        }

        if cycle == 0 {
            return;
        }

        if cycle <= 256 {
            self.load_tile(cycle, registers, memory);

            if cycle & 7 == 0 {
                registers.increment_horizontal();

                if cycle == 256 {
                    registers.increment_vertical()
                }
            }
        } else if cycle == 257 {
            self.load_tile(cycle, registers, memory);

            if registers.mask.is_rendering_enabled() {
                registers.vram_address.set_nametable_x(transfer_address.get_nametable_x());
                registers.vram_address.set_tile_x(transfer_address.get_tile_x())
            }
        } else if cycle <= 260 {
            self.load_tile(cycle, registers, memory)
        } else if cycle >= 321 && cycle <= 340 {
            self.load_tile(cycle, registers, memory);

            if cycle & 7 == 0 {
                registers.increment_horizontal()
            }
        }
    }

    fn load_shift_registers(&mut self) {
        self.shifter_pattern_low = self.shifter_pattern_low & 0xFF00 | self.pattern_table_tile_low as u16;
        self.shifter_pattern_high = self.shifter_pattern_high & 0xFF00 | self.pattern_table_tile_high as u16;

        self.shifter_attribute_low = self.shifter_attribute_low & 0xFF00 | if self.palette & 1 != 0 { 0xFF } else { 0x00 };
        self.shifter_attribute_high = self.shifter_attribute_high & 0xFF00 | if self.palette & 2 != 0 { 0xFF } else { 0x00 };
    }

    fn shift_registers(&mut self, registers: &Registers) {
        if registers.mask.get_show_background() {
            self.shifter_pattern_low <<= 1;
            self.shifter_pattern_high <<= 1;

            self.shifter_attribute_low <<= 1;
            self.shifter_attribute_high <<= 1;
        }
    }

    fn load_tile(&mut self, cycle: usize, registers: &Registers, memory: &mut dyn PPUMemory) {
        match cycle & 7 {
            1 => {
                if cycle >= 9 {
                    self.load_shift_registers();
                }

                let address = registers.vram_address.get();
                self.pattern_table_tile = memory::read_nametable(memory, address);
            }
            3 => {
                let nametable = registers.vram_address.get_nametable();
                let attribute_index = registers.vram_address.get_attribute_index();
                let attribute = memory::read_attribute_table(memory, nametable, attribute_index);
                self.palette = registers.get_palette_from_attribute(attribute)
            }
            5 => {
                let background_pattern_table = registers.control.get_background_pattern_table();
                let fine_y = registers.vram_address.get_fine_y();

                self.pattern_table_tile_low = memory::read_pattern_table_tile_low(
                    memory,
                    background_pattern_table,
                    self.pattern_table_tile as u16,
                    fine_y,
                )
            }
            7 => {
                let background_pattern_table = registers.control.get_background_pattern_table();
                let fine_y = registers.vram_address.get_fine_y();

                self.pattern_table_tile_high = memory::read_pattern_table_tile_high(
                    memory,
                    background_pattern_table,
                    self.pattern_table_tile as u16,
                    fine_y,
                )
            }
            _ => {}
        }
    }

    pub fn load_next_pixel(&self, x: usize, registers: &Registers) -> (u8, u8) {
        if !registers.mask.get_show_background() || x < 8 && !registers.mask.get_show_background_leftmost_pixels() {
            return (0, 0)
        }

        let shift = !registers.fine_x & 15;
        let pattern = self.shifter_pattern_low >> shift & 1 | self.shifter_pattern_high >> (shift - 1) & 2;
        let palette = self.shifter_attribute_low >> shift & 1 | self.shifter_attribute_high >> (shift - 1) & 2;

        (pattern as u8, palette as u8)
    }
}