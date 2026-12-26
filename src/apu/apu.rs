use crate::apu::delta_modulation_channel::DeltaModulationChannel;
use crate::apu::mixer::Mixer;
use crate::apu::noise_channel::NoiseChannel;
use crate::apu::pulse_channel::PulseChannel;
use crate::apu::registers::APURegister;
use crate::apu::triangle_channel::TriangleChannel;
use crate::Region;

/// Region-dependent timing in CPU cycles
struct Timing {
    /// Steps of the frame counter, whose fourth one consists of three cycles.
    /// The fifth step is only used by the longer sequence.
    steps: [u16; 5],
    /// Samples per cycle as fraction, resulting in 44100 Hz
    sample_numerator: u32,
    sample_denominator: u32,
}

const NTSC_TIMING: Timing = Timing {
    steps: [7457, 14913, 22371, 29828, 37281],
    sample_numerator: 77,
    sample_denominator: 3125,
};

const PAL_TIMING: Timing = Timing {
    steps: [8313, 16627, 24939, 33252, 41565],
    sample_numerator: 44100,
    sample_denominator: 1662607,
};

struct FrameCounter {
    sequencer: u16,
    sequence_mode: bool,
    interrupt_inhibit: bool,
    next_sequence_mode: bool,
    next_interrupt_inhibit: bool,
    next_write: Option<u8>
}

impl FrameCounter {
    pub fn new() -> Self {
        Self {
            // The sequencer starts shortly before the CPU executes its first instruction
            sequencer: 7,
            sequence_mode: false,
            interrupt_inhibit: false,
            next_sequence_mode: false,
            next_interrupt_inhibit: false,
            next_write: None
        }
    }
}

pub struct APU {
    timing: &'static Timing,
    frame_counter: FrameCounter,
    pulse_channel1: PulseChannel<1>,
    pulse_channel2: PulseChannel<2>,
    triangle_channel: TriangleChannel,
    noise_channel: NoiseChannel,
    delta_modulation_channel: DeltaModulationChannel,
    apu_mixer: Mixer,
    apu_tick: bool,
    irq: bool,
    sample_counter: u32,
    sample: Vec<f64>,
}

impl APU {
    pub fn new(region: Region) -> Self {
        Self {
            timing: match region {
                Region::NTSC => &NTSC_TIMING,
                Region::PAL => &PAL_TIMING
            },
            frame_counter: FrameCounter::new(),
            pulse_channel1: PulseChannel::new(),
            pulse_channel2: PulseChannel::new(),
            triangle_channel: TriangleChannel::new(),
            noise_channel: NoiseChannel::new(region),
            delta_modulation_channel: DeltaModulationChannel::new(region),
            apu_mixer: Mixer::new(),
            apu_tick: false,
            irq: false,
            sample_counter: 0,
            sample: Vec::new()
        }
    }

    /// Disables all channels, but keeps their registers and the last value written to the frame counter
    pub fn reset(&mut self) {
        self.write(APURegister::SoundChannelsEnable, 0);
        self.reset_irq();
        self.frame_counter = FrameCounter {
            sequence_mode: self.frame_counter.next_sequence_mode,
            interrupt_inhibit: self.frame_counter.next_interrupt_inhibit,
            next_sequence_mode: self.frame_counter.next_sequence_mode,
            next_interrupt_inhibit: self.frame_counter.next_interrupt_inhibit,
            ..FrameCounter::new()
        }
    }

    fn send_irq(&mut self) {
        self.irq = true
    }

    pub fn reset_irq(&mut self) {
        self.irq = false
    }

    pub fn get_irq(&self) -> bool {
        self.irq || self.delta_modulation_channel.get_irq()
    }

    /// Returns the address of the next DMC sample byte if it needs to be loaded
    pub fn get_dma(&self) -> Option<u16> {
        self.delta_modulation_channel.get_dma()
    }

    pub fn load_dma(&mut self, value: u8) {
        self.delta_modulation_channel.load_buffer(value)
    }

    pub fn read_sound_channels_enable(&mut self) -> u8 {
        let mut data = 0;

        if self.pulse_channel1.get_length_counter().get() > 0 { data |= 0x01 }
        if self.pulse_channel2.get_length_counter().get() > 0 { data |= 0x02 }
        if self.triangle_channel.get_length_counter().get() > 0 { data |= 0x04 }
        if self.noise_channel.get_length_counter().get() > 0 { data |= 0x08 }
        if self.delta_modulation_channel.are_bytes_remaining() { data |= 0x10 }
        if self.delta_modulation_channel.get_irq() { data |= 0x80 }

        if self.irq {
            data |= 0x40;
            self.reset_irq()
        }

        data
    }

    pub fn write(&mut self, register: APURegister, value: u8) {
        match register {
            APURegister::Pulse1(register) => self.pulse_channel1.write(register, value),
            APURegister::Pulse2(register) => self.pulse_channel2.write(register, value),
            APURegister::Triangle(register) => self.triangle_channel.write(register, value),
            APURegister::Noise(register) => self.noise_channel.write(register, value),
            APURegister::DMC(register) => self.delta_modulation_channel.write(register, value),
            APURegister::SoundChannelsEnable => {
                self.delta_modulation_channel.reset_irq();
                self.delta_modulation_channel.set_enabled(value & 0x10 != 0);
                self.noise_channel.set_enabled(value & 0x08 != 0);
                self.triangle_channel.set_enabled(value & 0x04 != 0);
                self.pulse_channel2.set_enabled(value & 0x02 != 0);
                self.pulse_channel1.set_enabled(value & 0x01 != 0);

                if !self.pulse_channel1.is_enabled() { self.pulse_channel1.get_length_counter().clear() }
                if !self.pulse_channel2.is_enabled() { self.pulse_channel2.get_length_counter().clear() }
                if !self.triangle_channel.is_enabled() { self.triangle_channel.get_length_counter().clear() }
                if !self.noise_channel.is_enabled() { self.noise_channel.get_length_counter().clear() }
            },
            APURegister::FrameCounter => {
                // The sequencer is reset with a delay, depending on the current half of the APU cycle
                self.frame_counter.next_write = Some(if self.apu_tick { 2 } else { 3 });
                self.frame_counter.next_sequence_mode = value & 0x80 != 0;
                self.frame_counter.next_interrupt_inhibit = value & 0x40 != 0;

                if self.frame_counter.next_interrupt_inhibit {
                    self.reset_irq()
                }
            },
            APURegister::Unused => {}
        }
    }

    fn tick_quarter_frame(&mut self) {
        self.pulse_channel1.get_envelope().tick();
        self.pulse_channel2.get_envelope().tick();
        self.triangle_channel.get_linear_counter().tick();
        self.noise_channel.get_envelope().tick();
    }

    fn tick_half_frame(&mut self) {
        self.pulse_channel1.get_length_counter().tick();
        self.pulse_channel2.get_length_counter().tick();
        self.triangle_channel.get_length_counter().tick();
        self.noise_channel.get_length_counter().tick();

        self.pulse_channel1.get_sweep().tick();
        self.pulse_channel2.get_sweep().tick();
    }

    fn tick_frame_counter(&mut self) {
        if let Some(value) = &mut self.frame_counter.next_write {
            if *value > 0 {
                *value -= 1
            } else {
                self.frame_counter.sequencer = 0;
                self.frame_counter.sequence_mode = self.frame_counter.next_sequence_mode;
                self.frame_counter.interrupt_inhibit = self.frame_counter.next_interrupt_inhibit;
                self.frame_counter.next_write = None;

                if self.frame_counter.sequence_mode {
                    self.tick_quarter_frame();
                    self.tick_half_frame()
                }
            }
        }

        // The sequencer counts CPU cycles
        let [step1, step2, step3, step4, step5] = self.timing.steps;
        let sequencer = self.frame_counter.sequencer;
        let sequence_mode = self.frame_counter.sequence_mode;

        if sequencer == step1 || sequencer == step3 {
            self.tick_quarter_frame()
        } else if sequencer == step2 || sequencer == step5 || sequencer == step4 + 1 && !sequence_mode {
            self.tick_quarter_frame();
            self.tick_half_frame()
        }

        if (step4..=step4 + 2).contains(&sequencer) {
            self.send_frame_irq()
        }

        if sequencer == step4 + 2 && !sequence_mode || sequencer == step5 + 1 {
            self.frame_counter.sequencer = 0
        }

        self.frame_counter.sequencer += 1
    }

    fn send_frame_irq(&mut self) {
        if !self.frame_counter.sequence_mode && !self.frame_counter.interrupt_inhibit {
            self.send_irq()
        }
    }

    pub fn tick(&mut self) {
        if self.apu_tick {
            self.pulse_channel1.tick_timer();
            self.pulse_channel2.tick_timer();
            self.noise_channel.tick_timer();
            self.delta_modulation_channel.tick_timer();
        }

        self.triangle_channel.tick_timer();

        self.tick_frame_counter();

        self.pulse_channel1.get_length_counter().apply_writes();
        self.pulse_channel2.get_length_counter().apply_writes();
        self.triangle_channel.get_length_counter().apply_writes();
        self.noise_channel.get_length_counter().apply_writes();

        self.sample_counter += self.timing.sample_numerator;
        if self.sample_counter >= self.timing.sample_denominator {
            self.sample_counter -= self.timing.sample_denominator;
            self.sample.push(self.apu_mixer.get_output(
                self.pulse_channel1.get_output() as f64,
                self.pulse_channel2.get_output() as f64,
                self.triangle_channel.get_output() as f64,
                self.noise_channel.get_output() as f64,
                self.delta_modulation_channel.get_output() as f64
            ));
        }

        self.apu_tick = !self.apu_tick
    }

    pub fn get_output(&mut self) -> Vec<f64> {
        std::mem::replace(&mut self.sample, Vec::new())
    }
}
