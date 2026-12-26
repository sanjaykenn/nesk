use crate::ppu::background::Background;
use crate::ppu::foreground::Foreground;
use crate::ppu::open_bus::OpenBus;
use crate::ppu::{colors, PPUMemory, PPURegister, PPU};
use crate::ppu::registers::{Registers, VRAMAddress};
use crate::{Region, HEIGHT, PIXEL_SIZE, WIDTH};

impl PPU {
    pub fn new(region: Region) -> Self {
        Self {
            region,
            register: Registers::new(),
            palette_ram: [0; 0x20],
            suppress_vertical_blank: false,
            dma: None,
            ppu_data_buffer: 0,
            open_bus: OpenBus::new(),
            transfer_address: VRAMAddress::new(),
            address_latch: false,
            scanline: region.get_pre_render_scanline(),
            cycle: 0,
            odd_frame: false,
            skip_cycle: false,
            background: Background::new(),
            foreground: Foreground::new(),
            // Box::new would create the array on the stack first
            pixels: vec![[[0; PIXEL_SIZE]; WIDTH]; HEIGHT].try_into().unwrap(),
            render: false,
        }
    }

    /// Clears the registers, but keeps VRAM, OAM and the palette
    pub fn reset(&mut self) {
        self.register.control.set(0);
        self.register.mask.set(0);
        self.register.fine_x = 0;
        self.transfer_address.set(0);
        self.address_latch = false;
        self.ppu_data_buffer = 0;
        self.odd_frame = false;
        self.dma = None
    }

    /// The NMI line is active during the vertical blank, until the status is read or NMIs are disabled
    pub fn get_nmi(&self) -> bool {
        self.register.control.get_generate_nmi() && self.register.status.get_started_vertical_blank()
    }

    pub fn pull_dma(&mut self) -> Option<u8> {
        self.dma.take()
    }

    pub fn read_register(&mut self, register: PPURegister, memory: &mut dyn PPUMemory) -> u8 {
        match register {
            PPURegister::Status => {
                let data = self.open_bus.read(self.register.status.get(), 0xE0);
                self.register.status.set_started_vertical_blank(false);
                self.address_latch = false;
                self.suppress_vertical_blank = self.scanline == 241 && self.cycle == 1;
                data
            },
            PPURegister::OAMData => {
                let data = if self.foreground.oam_return_ff() {
                    0xFF
                } else {
                    self.foreground.get_sprites().get_oam_primary().get_byte(self.register.oam_address as usize)
                };
                self.open_bus.read(data, 0xFF)
            },
            PPURegister::VRAMData => {
                let address = self.register.vram_address.get_memory_address();
                // The palette only has 6 bits
                let data = if address >= 0x3F00 {
                    self.open_bus.read(self.palette_ram[Self::get_palette_index(address)], 0x3F)
                } else {
                    self.open_bus.read(self.ppu_data_buffer, 0xFF)
                };
                self.ppu_data_buffer = memory.read(address);

                self.register.vram_address.set(self.register.vram_address.get() +
                    if self.register.control.get_vram_increment() {
                        32
                    } else {
                        1
                    }
                );

                data
            },
            _ => self.open_bus.read(0, 0)
        }
    }

    pub fn write_register(&mut self, register: PPURegister, memory: &mut dyn PPUMemory, value: u8) {
        if !matches!(register, PPURegister::DMA) {
            self.open_bus.write(value)
        }

        match register {
            PPURegister::Control => {
                self.register.control.set(value);
                self.transfer_address.set_nametable_x(self.register.control.get_nametable_x());
                self.transfer_address.set_nametable_y(self.register.control.get_nametable_y())
            },
            PPURegister::Mask => self.register.mask.set(match self.region {
                Region::NTSC => value,
                // The bits for emphasizing red and green are swapped
                Region::PAL => value & 0x9F | (value & 0x20) << 1 | (value & 0x40) >> 1
            }),
            PPURegister::OAMAddress => self.register.oam_address = value,
            PPURegister::OAMData => {
                self.foreground.get_sprites().get_oam_primary().set_byte(self.register.oam_address as usize, value);
                self.register.oam_address = self.register.oam_address.wrapping_add(1);
            },
            PPURegister::Scroll =>
                if self.address_latch == false {
                    self.register.fine_x = value & 0x07;
                    self.transfer_address.set_tile_x(value as u16 >> 3);
                    self.address_latch = true
                } else {
                    self.transfer_address.set_fine_y(value as u16 & 0x07);
                    self.transfer_address.set_tile_y(value as u16 >> 3);
                    self.address_latch = false
                },
            PPURegister::VRAMAddress => if self.address_latch == false {
                self.transfer_address.set(
                    self.transfer_address.get() & 0x00FF | (value as u16 & 0x3F) << 8
                );
                self.address_latch = true
            } else {
                self.transfer_address.set(
                    value as u16 | self.transfer_address.get() & 0xFF00
                );
                self.register.vram_address.set(self.transfer_address.get());
                self.address_latch = false
            },
            PPURegister::VRAMData => {
                let address = self.register.vram_address.get_memory_address();
                if address >= 0x3F00 {
                    self.palette_ram[Self::get_palette_index(address)] = value & 0x3F;
                } else {
                    memory.write(address, value);
                }
                self.register.vram_address.set(self.register.vram_address.get() +
                    if self.register.control.get_vram_increment() {
                        32
                    } else {
                        1
                    }
                );
            },
            PPURegister::DMA => {
                self.dma = Some(value)
            },
            _ => {}
        }
    }

    pub fn write_oam(&mut self, address: u8, value: u8) {
        self.foreground.get_sprites().get_oam_primary().set_byte(address.wrapping_add(self.register.oam_address) as usize, value)
    }

    fn load_pixel(&mut self, bg_pattern: u8, bg_palette: u8, fg_pattern: u8, fg_palette: u8, fg_priority: bool) -> (u8, u8) {
        if bg_pattern == 0 {
            if fg_pattern == 0 {
                (0, 0)
            } else {
                (fg_pattern, fg_palette)
            }
        } else {
            if fg_pattern == 0 {
                (bg_pattern, bg_palette)
            } else {
                // Disabled and clipped pixels are already transparent
                if self.foreground.sprite_zero_active() && self.foreground.show_sprite_zero() && self.cycle <= 255 {
                    self.register.status.set_sprite_0_hit(true)
                }

                if fg_priority {
                    (fg_pattern, fg_palette)
                } else {
                    (bg_pattern, bg_palette)
                }
            }
        }
    }

    fn set_pixel(&mut self, x: usize, y: usize, color: u8) {
        self.pixels[y][x] = colors::get_color(color, &self.register.mask);
    }

    fn get_palette_index(address: u16) -> usize {
        if address & 3 == 0 {
            address as usize & 0x0F
        } else {
            address as usize & 0x1F
        }
    }

    fn read_palette_ram_index(&self, address: u8) -> u8 {
        let value = self.palette_ram[Self::get_palette_index(address as u16)];

        if self.register.mask.get_grayscale() {
            value & 0x30
        } else {
            value
        }
    }

    pub fn tick(&mut self, memory: &mut dyn PPUMemory) {
        self.foreground.clear_show_sprite_zero();

        let pre_render_scanline = self.region.get_pre_render_scanline();

        if self.scanline == pre_render_scanline {
            if self.cycle == 1 {
                self.register.status.set_started_vertical_blank(false);
                self.register.status.set_sprite_0_hit(false);
                self.register.status.set_sprite_overflow(false);

                // Sprites are evaluated one scanline ahead, so the first one never shows any
                self.foreground.clear_sprites()
            } else if self.cycle >= 280 && self.cycle <= 304 {
                if self.register.mask.is_rendering_enabled() {
                    self.register.vram_address.set_fine_y(self.transfer_address.get_fine_y());
                    self.register.vram_address.set_nametable_y(self.transfer_address.get_nametable_y());
                    self.register.vram_address.set_tile_y(self.transfer_address.get_tile_y())
                }
            }

            self.background.tick(self.cycle, &mut self.register, memory, &self.transfer_address);
            self.foreground.tick_pre_render(self.cycle, &self.register, memory);
        } else if self.scanline < 240 {
            self.background.tick(self.cycle, &mut self.register, memory, &self.transfer_address);
            self.foreground.tick(self.cycle, self.scanline, &mut self.register, memory);
        } else if self.scanline == 241 {
            if self.cycle == 1 {
                self.register.status.set_started_vertical_blank(!self.suppress_vertical_blank);
                self.suppress_vertical_blank = false
            }
        }

        if self.cycle >= 1 && self.cycle <= WIDTH && self.scanline < HEIGHT {
            let (bg_pattern, bg_palette) = self.background.load_next_pixel(self.cycle - 1, &self.register);
            let (fg_pattern, fg_palette, fg_priority) = self.foreground.load_next_pixel(self.cycle - 1, &self.register);

            let (pattern, palette) = self.load_pixel(bg_pattern, bg_palette, fg_pattern, fg_palette | 4, fg_priority);

            self.set_pixel(self.cycle - 1, self.scanline, self.read_palette_ram_index(
                palette << 2 | pattern
            ))
        }

        let rendering = self.register.mask.is_rendering_enabled() && (self.scanline < 240 || self.scanline == pre_render_scanline);
        memory.tick(if rendering { None } else { Some(self.register.vram_address.get_memory_address()) });

        self.cycle += 1;

        // On NTSC consoles, the last cycle before an odd frame is skipped, which is decided one cycle in advance
        if self.region == Region::NTSC && self.scanline == pre_render_scanline && self.cycle == 339 {
            self.skip_cycle = !self.odd_frame && self.register.mask.is_rendering_enabled()
        }

        if self.cycle > 340 || self.cycle == 340 && self.skip_cycle {
            self.skip_cycle = false;
            self.cycle = 0;
            self.scanline += 1;

            if self.scanline > pre_render_scanline {
                self.scanline = 0;
                self.render = true;
                self.open_bus.decay();
                self.odd_frame = !self.odd_frame
            }
        }
    }

    pub fn get_output(&mut self) -> Option<&[[[u8; PIXEL_SIZE]; WIDTH]; HEIGHT]> {
        if self.render {
            self.render = false;
            Some(&self.pixels)
        } else {
            None
        }
    }
}