use crate::bus::Bus;
use crate::{HEIGHT, NES, PIXEL_SIZE, WIDTH};

/// Usual duration of loading a DMC sample byte.
/// The varying alignment and the bus conflicts with register reads are not emulated.
const DMC_STALL_CYCLES: u8 = 4;

#[derive(Clone, Copy)]
pub enum DMAState {
    INACTIVE,
    WAIT,
    TRANSFER
}

#[derive(Clone, Copy)]
pub struct DMA {
    state: DMAState,
    value: u8,
    address: u16
}

impl DMA {
    pub fn new() -> Self {
        Self {
            state: DMAState::INACTIVE,
            value: 0,
            address: 0
        }
    }
}

impl NES {
    pub fn from_ines(binary: &[u8]) -> Result<Self, String> {
        Ok(Self {
            bus: Bus::from_ines(binary)?,
            dma: DMA::new(),
            dmc_stall: 0,
            cycle: 0,
            apu_irq: false,
        })
    }

    /// Presses the reset button of the console
    pub fn reset(&mut self) {
        self.dma = DMA::new();
        self.dmc_stall = 0;
        self.bus.reset()
    }

    pub fn load_buttons(&mut self, controller1: [bool; 8], controller2: [bool; 8]) {
        self.bus.get_controller_1().load_buttons(controller1);
        self.bus.get_controller_2().load_buttons(controller2)
    }

    pub fn tick(&mut self) {
        if let Some(page) = self.bus.get_ppu().pull_dma() {
            self.dma.state = DMAState::WAIT;
            self.dma.address = (page as u16) << 8
        }

        match self.cycle {
            0 | 12 => {
                if !self.tick_dmc_dma() {
                    self.tick_cpu_or_oam_dma()
                }

                self.apu_irq = self.bus.get_apu().get_irq();
                self.bus.tick_apu()
            },
            1 | 5 | 9 | 13 | 17 | 21 => self.bus.tick_ppu(),
            // The CPU samples the interrupt lines shortly after accessing the memory
            2 | 14 => {
                let nmi = self.bus.get_ppu().get_nmi();
                let irq = self.apu_irq || self.bus.get_mapper_irq();
                self.bus.get_cpu().poll_interrupts(nmi, irq)
            },
            _ => {}
        }

        self.cycle = (self.cycle + 1) % 24;
    }
    
    /// Loading a DMC sample byte stalls the CPU and the OAM DMA. Returns whether this is the case.
    fn tick_dmc_dma(&mut self) -> bool {
        let Some(address) = self.bus.get_apu().get_dma() else {
            self.dmc_stall = 0;
            return false
        };

        self.dmc_stall += 1;

        if self.dmc_stall == DMC_STALL_CYCLES {
            let value = self.bus.get_cpu_memory().read(address);
            self.bus.get_apu().load_dma(value);
            self.dmc_stall = 0
        }

        true
    }

    fn tick_cpu_or_oam_dma(&mut self) {
        match self.dma.state {
            DMAState::INACTIVE => self.bus.tick_cpu(),
            DMAState::WAIT => if self.cycle == 12 {
                self.dma.state = DMAState::TRANSFER
            },
            DMAState::TRANSFER => if self.cycle == 0 {
                let value = self.bus.get_cpu_memory().read(self.dma.address);
                self.dma.value = value
            } else {
                let address = self.dma.address as u8;
                let value = self.dma.value;
                self.bus.get_ppu().write_oam(address, value);

                if self.dma.address & 0xFF == 0xFF {
                    self.dma.state = DMAState::INACTIVE
                } else {
                    self.dma.address += 1
                }
            }
        }
    }

    /// Reads a byte from the CPU address space without side effects.
    /// Returns `None` for registers and unmapped addresses.
    pub fn peek(&self, address: u16) -> Option<u8> {
        self.bus.peek(address)
    }

    /// Returns the memory which the cartridge keeps when the console is switched off.
    /// Returns `None` if the cartridge has no battery.
    pub fn get_save_data(&self) -> Option<&[u8]> {
        self.bus.get_battery_ram()
    }

    /// Restores the data of `get_save_data`, which should be done before the first tick
    pub fn load_save_data(&mut self, data: &[u8]) -> Result<(), String> {
        let ram = self.bus.get_battery_ram_mut().ok_or("Cartridge has no battery")?;

        if ram.len() != data.len() {
            return Err(format!("Save data must have {} bytes, but has {}", ram.len(), data.len()))
        }

        ram.copy_from_slice(data);
        Ok(())
    }

    pub fn get_screen_output(&mut self) -> Option<&[[[u8; PIXEL_SIZE]; WIDTH]; HEIGHT]> {
        self.bus.get_ppu().get_output()
    }

    pub fn get_speaker_output(&mut self) -> Vec<f64> {
        self.bus.get_apu().get_output()
    }
}