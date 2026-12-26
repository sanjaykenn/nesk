use crate::cpu::operations::OperationUnit;
use crate::cpu::instruction::TargetRegister;
use crate::cpu::registers::Registers;
use crate::cpu::state::CPUState;

mod operations;
mod instruction;
mod instruction_table;
mod status;
mod cpu;
mod registers;
mod state;

pub struct CPU {
    state: CPUState,
    registers: Registers,
    operation_unit: OperationUnit,
    low: u8,
    high: u8,
    value: u8,
    fix_pch: bool,
    branch: bool,
    /// Whether there was an interrupt at the start of a taken branch
    branch_interrupt: bool,
    output: Option<TargetRegister>,
    nmi_line: bool,
    nmi: bool,
    irq: bool,
}

pub trait CPUMemory {
    fn read(&mut self, address: u16) -> u8;
    fn write(&mut self, address: u16, value: u8);
}
