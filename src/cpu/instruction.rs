use crate::cpu::operations::Operations;
use crate::cpu::instruction_table::INSTRUCTIONS;
use crate::cpu::status::StatusRegister;

#[derive(Clone, Copy)]
pub enum TargetRegister {
    A,
    X,
    Y,
    /// Reads as `A & X`, writes to both registers
    AX,
    SR,
    SP,
    /// Reads as `A & X & SP`, writes to all three registers
    AXSP,
}

#[derive(Clone, Copy)]
pub enum IndexMode {
    X,
    Y
}

#[derive(Clone, Copy)]
pub enum AddressingMode {
    Implied,
    Immediate,
    ZeroPage,
    ZeroPageIndexed(IndexMode),
    Absolute,
    AbsoluteIndexed(IndexMode),
    Indirect(IndexMode),
    Branch
}

#[derive(Clone, Copy)]
pub enum Access {
    Read,
    Write,
    WriteUnstable,
    Modify,
}

pub struct Definition {
    pub addressing_mode: AddressingMode,
    pub access: Access,
    pub operation: Option<Operations>,
    /// Applied to A and the modified value
    pub read_operation: Option<Operations>,
    pub input: TargetRegister,
    pub output: TargetRegister,
}

pub struct Instruction(u8);

impl Instruction {
    pub fn new(opcode: u8) -> Self {
        Self(opcode)
    }

    fn get_definition(&self) -> &'static Definition {
        &INSTRUCTIONS[self.0 as usize]
    }

    pub fn get_opcode(&self) -> u8 {
        self.0
    }

    pub fn is_read(&self) -> bool {
        matches!(self.get_definition().access, Access::Read | Access::Modify)
    }

    pub fn is_write(&self) -> bool {
        matches!(self.get_definition().access, Access::Write | Access::WriteUnstable | Access::Modify)
    }

    pub fn is_write_unstable(&self) -> bool {
        matches!(self.get_definition().access, Access::WriteUnstable)
    }

    pub fn get_addressing_mode(&self) -> AddressingMode {
        self.get_definition().addressing_mode
    }

    pub fn get_operation(&self) -> Option<Operations> {
        self.get_definition().operation
    }

    pub fn get_read_operation(&self) -> Option<Operations> {
        self.get_definition().read_operation
    }

    pub fn get_input(&self) -> TargetRegister {
        self.get_definition().input
    }

    pub fn get_output(&self) -> TargetRegister {
        self.get_definition().output
    }

    pub fn branch(&self, status: &StatusRegister) -> bool {
        match self.get_opcode() {
            0x10 => !status.get_negative(),
            0x30 => status.get_negative(),
            0x50 => !status.get_overflow(),
            0x70 => status.get_overflow(),
            0x90 => !status.get_carry(),
            0xB0 => status.get_carry(),
            0xD0 => !status.get_zero(),
            0xF0 => status.get_zero(),
            _ => unreachable!("Opcode is not a branch instruction"),
        }
    }
}
