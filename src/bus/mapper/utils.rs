/// Mapping of the four nametables to the 2 KB of VRAM
#[derive(Clone, Copy)]
pub enum Mirroring {
    Horizontal,
    Vertical,
    SingleLower,
    SingleUpper,
}

impl Mirroring {
    /// Maps an address in $2000-$3FFF to $2000-$27FF
    pub fn mirror(&self, address: u16) -> u16 {
        let nametable = match self {
            Mirroring::Horizontal => address >> 11 & 1,
            Mirroring::Vertical => address >> 10 & 1,
            Mirroring::SingleLower => 0,
            Mirroring::SingleUpper => 1,
        };

        0x2000 | nametable << 10 | address & 0x3FF
    }
}
