use crate::ppu::{memory, PPUMemory};
use crate::ppu::registers::Registers;
use crate::ppu::sprites::{SpriteAttribute, Sprites};

pub struct Foreground {
    shifter_patterns_low: [u8; 8],
    shifter_patterns_high: [u8; 8],
    sprite_attribute_bytes: [SpriteAttribute; 8],
    sprite_x: [u8; 8],
    oam_return_ff: bool,
    sprites: Sprites,
    show_sprite_zero: bool,
    sprite_zero_active: bool
}

impl Foreground {
    pub fn new() -> Self {
        Self {
            shifter_patterns_low: [0; 8],
            shifter_patterns_high: [0; 8],
            sprite_attribute_bytes: [SpriteAttribute::new(); 8],
            sprite_x: [0; 8],
            oam_return_ff: false,
            sprites: Sprites::new(),
            show_sprite_zero: false,
            sprite_zero_active: false
        }
    }

    pub fn tick(&mut self, cycle: usize, scanline: usize, registers: &mut Registers, memory: &mut dyn PPUMemory) {
        if !registers.mask.is_rendering_enabled() {
            self.oam_return_ff = false;
            return
        }

        if cycle >= 2 && cycle < 258 {
            self.shift_registers(registers)
        }

        if cycle == 0 {
            self.sprite_zero_active = self.sprites.is_sprite_zero_active();
            self.sprites.reset_evaluation(scanline)
        } else if cycle <= 64 {
            self.oam_return_ff = true;

            if cycle & 1 != 0 {
                self.sprites.get_oam_secondary().set_byte(cycle - 1 >> 1, 0xFF)
            }
        } else if cycle <= 256 {
            self.oam_return_ff = false;

            // Bytes are read on odd cycles and evaluated on even ones
            if cycle & 1 == 0 {
                self.sprites.evaluate(if registers.control.get_sprite_size() { 16 } else { 8 })
            }

            // The flag is only cleared by the pre-render scanline
            if self.sprites.is_overflowing() {
                registers.status.set_sprite_overflow(true)
            }
        } else if cycle <= 320 {
            self.load_sprites(cycle, scanline, registers, memory)
        }
    }

    /// The pre-render scanline doesn't show any sprites on the next one, but still accesses the memory
    pub fn tick_pre_render(&mut self, cycle: usize, registers: &Registers, memory: &mut dyn PPUMemory) {
        if !registers.mask.is_rendering_enabled() || cycle < 257 || cycle > 320 {
            return
        }

        // Empty slots contain the tile $FF
        let table = registers.control.get_sprite_size() || registers.control.get_sprite_pattern_table();

        match cycle & 7 {
            1 | 3 => Self::fetch_nametable(registers, memory),
            5 => { memory::read_pattern_table_tile_low(memory, table, 0xFF, 0); },
            7 => { memory::read_pattern_table_tile_high(memory, table, 0xFF, 0); },
            _ => {}
        }
    }

    /// Sprites are loaded with the same access pattern as the background, so there are unused nametable reads
    fn fetch_nametable(registers: &Registers, memory: &mut dyn PPUMemory) {
        memory::read_nametable(memory, registers.vram_address.get());
    }

    /// Discards the sprites loaded by the last visible scanline
    pub fn clear_sprites(&mut self) {
        self.shifter_patterns_low = [0; 8];
        self.shifter_patterns_high = [0; 8]
    }

    fn shift_registers(&mut self, registers: &Registers, ) {
        if registers.mask.get_show_sprites() {
            for i in 0..self.sprite_x.len() {
                if self.sprite_x[i] > 0 {
                    self.sprite_x[i] -= 1;
                } else {
                    self.shifter_patterns_low[i] <<= 1;
                    self.shifter_patterns_high[i] <<= 1;
                }
            }
        }
    }

    fn load_sprites(&mut self, cycle: usize, scanline: usize, registers: &Registers, memory: &mut dyn PPUMemory) {
        let index = (cycle - 257) / 8;
        let sprite = self.sprites.get_oam_secondary().get_sprite(index);

        match cycle & 7 {
            0 => self.sprite_x[index] = sprite.get_x(),
            1 => Self::fetch_nametable(registers, memory),
            3 => {
                self.sprite_attribute_bytes[index] = sprite.get_attribute();
                Self::fetch_nametable(registers, memory)
            },
            // Empty slots contain $FF. Their pattern is also loaded, but not shown.
            5 => {
                let pattern = sprite.get_pattern_low(scanline, registers, memory);
                self.shifter_patterns_low[index] = if sprite.get_y() == 0xFF { 0 } else { pattern }
            },
            7 => {
                let pattern = sprite.get_pattern_high(scanline, registers, memory);
                self.shifter_patterns_high[index] = if sprite.get_y() == 0xFF { 0 } else { pattern }
            },
            _ => {}
        }
    }

    pub fn load_next_pixel(&mut self, x: usize, registers: &Registers) -> (u8, u8, bool) {
        if registers.mask.get_show_sprites() && (x >= 8 || registers.mask.get_show_sprites_leftmost_pixels()) {
            for i in 0..self.sprite_x.len() {
                if self.sprite_x[i] == 0 {
                    let pixel = self.shifter_patterns_high[i] >> 6 & 2 |
                        self.shifter_patterns_low[i] >> 7 & 1;

                    if pixel != 0 {
                        if i == 0 {
                            self.show_sprite_zero = true;
                        }

                        let sprite_palette = self.sprite_attribute_bytes[i].get_palette();
                        let sprite_priority = !self.sprite_attribute_bytes[i].get_priority();
                        return (pixel, sprite_palette, sprite_priority);
                    }
                }
            }
        }

        (0, 0, false)
    }

    pub fn oam_return_ff(&self) -> bool {
        self.oam_return_ff
    }

    pub fn get_sprites(&mut self) -> &mut Sprites {
        &mut self.sprites
    }

    pub fn clear_show_sprite_zero(&mut self) {
        self.show_sprite_zero = false;
    }

    pub fn sprite_zero_active(&self) -> bool {
        self.sprite_zero_active
    }

    pub fn show_sprite_zero(&self) -> bool {
        self.show_sprite_zero
    }
}