/// Number of frames until a bit gets lost, which takes about 600 ms
const DECAY_FRAMES: u8 = 36;

/// The data lines between CPU and PPU keep their last value for a while.
/// It can be read from registers and bits which are not connected.
pub struct OpenBus {
    value: u8,
    remaining_frames: [u8; 8],
}

impl OpenBus {
    pub fn new() -> Self {
        Self { value: 0, remaining_frames: [0; 8] }
    }

    pub fn write(&mut self, value: u8) {
        self.read(value, 0xFF);
    }

    /// Updates the bits of the mask with the read value and returns it, completed with the remaining bits
    pub fn read(&mut self, value: u8, mask: u8) -> u8 {
        self.value = self.value & !mask | value & mask;

        for bit in 0..8 {
            if mask >> bit & 1 != 0 {
                self.remaining_frames[bit] = DECAY_FRAMES
            }
        }

        self.value
    }

    /// Has to be called once per frame
    pub fn decay(&mut self) {
        for bit in 0..8 {
            self.remaining_frames[bit] = self.remaining_frames[bit].saturating_sub(1);

            if self.remaining_frames[bit] == 0 {
                self.value &= !(1 << bit)
            }
        }
    }
}
