use crate::cpu::status::StatusRegister;

#[derive(Clone, Copy)]
pub enum Operations {
    NOP, LOAD, OR, AND, EOR, ADC, SBC, CMP, ASL, ROL, LSR, ROR, INC, DEC, BIT,
    /// AND, but copies the negative flag to carry
    ANC,
    /// AND followed by LSR
    ALR,
    /// AND followed by ROR, with carry and overflow taken from bits 6 and 5
    ARR,
    /// Subtraction without borrow, only affecting the flags of CMP
    SUB,
}

pub struct OperationUnit {
    a: u8,
    b: u8,
    carry: bool,
    operator: Option<Operations>,
    output: Option<u8>,
}

impl OperationUnit {
    pub fn new() -> Self {
        Self { a: 0, b: 0, carry: false, operator: None, output: None }
    }

    pub fn set(&mut self, a: u8, b: u8, operator: Operations) {
        self.a = a;
        self.b = b;
        self.operator = Some(operator);
    }

    pub fn get_output(&mut self, status: &mut StatusRegister) -> Option<u8> {
        match self.output.take() {
            None => match self.operator {
                None => None,
                Some(operation) => self.compute_operation(operation, status),
            },
            Some(value) =>  {
                let operator = self.operator.take().unwrap();
                match operator {
                    Operations::ADC => status.set_overflow((self.a ^ value) & (self.b ^ value) & 0b10000000 != 0),
                    Operations::SBC => status.set_overflow((self.a ^ value) & (!self.b ^ value) & 0b10000000 != 0),
                    Operations::ARR => status.set_overflow((value >> 6 ^ value >> 5) & 1 != 0),
                    _ => {}
                }

                status.set_carry(self.carry);

                if matches!(operator, Operations::CMP) {
                    status.set_negative(value & 0b10000000 != 0);
                    status.set_zero(value == 0);
                    None
                } else {
                    Some(value)
                }
            }
        }
    }

    fn compute_operation(&mut self, operation: Operations, status: &mut StatusRegister) -> Option<u8> {
        match operation {
            Operations::NOP => {
                self.operator = None;
                return None;
            }
            Operations::LOAD => {
                self.operator = None;
                return Some(self.b);
            }
            Operations::BIT => {
                status.set_negative(self.b & 0b10000000 != 0);
                status.set_overflow(self.b & 0b01000000 != 0);
                status.set_zero(self.a & self.b == 0);
                self.operator = None;
                return None;
            }
            _ => {}
        }

        let output;
        (output, self.carry) = match operation {
            Operations::OR => (self.a | self.b, status.get_carry()),
            Operations::AND => (self.a & self.b, status.get_carry()),
            Operations::EOR => (self.a ^ self.b, status.get_carry()),
            Operations::ADC => Self::adc(self.a, self.b, status),
            Operations::SBC => Self::adc(self.a, !self.b, status),
            Operations::CMP | Operations::SUB => (self.a.wrapping_sub(self.b), self.a >= self.b),
            Operations::ASL => (self.b << 1, self.b & 0b10000000 != 0),
            Operations::ROL => (self.b << 1 | status.get_carry() as u8, self.b & 0b10000000 != 0),
            Operations::LSR => (self.b >> 1, self.b & 1 != 0),
            Operations::ROR => (self.b >> 1 | (status.get_carry() as u8) << 7, self.b & 1 != 0),
            Operations::INC => (self.b.wrapping_add(1), status.get_carry()),
            Operations::DEC => (self.b.wrapping_sub(1), status.get_carry()),
            Operations::ANC => {
                let result = self.a & self.b;
                (result, result & 0b10000000 != 0)
            },
            Operations::ALR => {
                let result = self.a & self.b;
                (result >> 1, result & 1 != 0)
            },
            Operations::ARR => {
                let result = (self.a & self.b) >> 1 | (status.get_carry() as u8) << 7;
                (result, result & 0b01000000 != 0)
            },
            Operations::NOP | Operations::LOAD | Operations::BIT => unreachable!("Invalid operation"),
        };

        self.output = Some(output);

        None
    }

    fn adc(a: u8, b: u8, status: &mut StatusRegister) -> (u8, bool) {
        let (result1, carry1) = a.overflowing_add(b);
        let (result2, carry2) = result1.overflowing_add(status.get_carry() as u8);
        (result2, carry1 || carry2)
    }
}