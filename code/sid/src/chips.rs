//! The chips around the processor of a Commodore 64, as far as music needs them: two that measure time (CIA), and
//! the one of the picture (VIC-II), for the interrupts that follow it.

/// Counts cycles down, then starts again.
#[derive(Debug, Default, Clone)]
struct Timer {
    /// Where it starts from.
    latch: u16,
    count: u16,
    control: u8,
}

const RUNS: u8 = 0x01;
const ONCE: u8 = 0x08;
const LOAD: u8 = 0x10;

impl Timer {
    /// Whether it reaches its end.
    fn step(&mut self) -> bool {
        if self.count > 0 {
            self.count -= 1;
            return false;
        }
        self.count = self.latch;
        if self.control & ONCE != 0 {
            self.control &= !RUNS;
        }
        true
    }

    fn set_control(&mut self, value: u8) {
        self.control = value & !LOAD;
        if value & LOAD != 0 {
            self.count = self.latch;
        }
    }

    fn set_high(&mut self, value: u8) {
        self.latch = self.latch & 0xff | u16::from(value) << 8;
        if self.control & RUNS == 0 {
            self.count = self.latch;
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct Cia {
    a: Timer,
    b: Timer,
    /// Of the timers that ended.
    flags: u8,
    /// Those that interrupt.
    mask: u8,
    /// The others, that only remember.
    registers: [u8; 16],
}

impl Cia {
    /// As the system leaves the first one: it interrupts sixty times in a second.
    pub fn at_startup(is_ntsc: bool, interrupts: bool) -> Self {
        let latch = if is_ntsc { 0x4295 } else { 0x4025 };
        let a = Timer {
            latch,
            count: latch,
            control: RUNS,
        };
        Self {
            a,
            mask: u8::from(interrupts),
            ..Self::default()
        }
    }

    /// A cycle. Returns whether the first timer ended.
    pub fn step(&mut self) -> bool {
        // The other bit counts pulses that nothing sends.
        let first = self.a.control & 0x21 == RUNS && self.a.step();
        let counts = match self.b.control >> 5 & 3 {
            0 => true,
            1 => false,
            _ => first,
        };
        let second = self.b.control & RUNS != 0 && counts && self.b.step();
        self.flags |= u8::from(first) | u8::from(second) << 1;
        first
    }

    pub fn interrupts(&self) -> bool {
        self.flags & self.mask != 0
    }

    pub fn read(&mut self, register: u16) -> u8 {
        match register & 15 {
            // Nobody plays or types.
            port @ 0..=1 => {
                let port = usize::from(port);
                self.registers[port] | !self.registers[port + 2]
            }
            4 => self.a.count as u8,
            5 => (self.a.count >> 8) as u8,
            6 => self.b.count as u8,
            7 => (self.b.count >> 8) as u8,
            13 => {
                let interrupts = u8::from(self.interrupts()) << 7;
                std::mem::take(&mut self.flags) | interrupts
            }
            14 => self.a.control,
            15 => self.b.control,
            other => self.registers[usize::from(other)],
        }
    }

    pub fn write(&mut self, register: u16, value: u8) {
        match register & 15 {
            4 => self.a.latch = self.a.latch & 0xff00 | u16::from(value),
            5 => self.a.set_high(value),
            6 => self.b.latch = self.b.latch & 0xff00 | u16::from(value),
            7 => self.b.set_high(value),
            13 if value & 0x80 != 0 => self.mask |= value & 0x1f,
            13 => self.mask &= !value,
            14 => self.a.set_control(value),
            15 => self.b.set_control(value),
            other => self.registers[usize::from(other)] = value,
        }
    }
}

/// Only counts the lines of the picture.
#[derive(Debug, Clone)]
pub struct Vic {
    /// Cycles in a line, and lines in a picture.
    size: (u16, u16),
    cycle: u16,
    line: u16,
    /// The line that interrupts.
    wanted: u16,
    flag: bool,
    registers: [u8; 64],
}

impl Vic {
    pub fn new(is_ntsc: bool) -> Self {
        let mut registers = [0; 64];
        registers[0x11] = 0x1b;
        Self {
            size: if is_ntsc { (65, 263) } else { (63, 312) },
            cycle: 0,
            line: 0,
            wanted: 0x137,
            flag: false,
            registers,
        }
    }

    /// A cycle. Returns whether a new picture begins.
    pub fn step(&mut self) -> bool {
        self.cycle += 1;
        if self.cycle < self.size.0 {
            return false;
        }
        self.cycle = 0;
        self.line = (self.line + 1) % self.size.1;
        self.flag |= self.line == self.wanted;
        self.line == 0
    }

    pub fn interrupts(&self) -> bool {
        self.flag && self.registers[0x1a] & 1 != 0
    }

    pub fn read(&self, address: u16) -> u8 {
        match address & 63 {
            0x11 => self.registers[0x11] & 0x7f | (self.line >> 1) as u8 & 0x80,
            0x12 => self.line as u8,
            0x19 => 0x70 | u8::from(self.flag) | u8::from(self.interrupts()) << 7,
            0x1a => 0xf0 | self.registers[0x1a],
            other => self.registers[usize::from(other)],
        }
    }

    pub fn write(&mut self, address: u16, value: u8) {
        let register = address & 63;
        if register == 0x19 {
            self.flag &= value & 1 == 0;
            return;
        }
        self.registers[usize::from(register)] = value;
        if matches!(register, 0x11 | 0x12) {
            let high = u16::from(self.registers[0x11] & 0x80) << 1;
            let wanted = high | u16::from(self.registers[0x12]);
            self.flag |= wanted != self.wanted && wanted == self.line;
            self.wanted = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timers_interrupt_until_they_are_read() {
        let mut cia = Cia::default();
        for (register, value) in [(4, 9), (5, 0), (13, 0x81), (14, 0x11)] {
            cia.write(register, value);
        }
        let ends = (1..=30).filter(|_| cia.step()).count();
        assert_eq!(ends, 3);
        assert!(cia.interrupts());
        assert_eq!(cia.read(13), 0x81);
        assert!(!cia.interrupts());
        assert_eq!(cia.read(13), 0);
        // Once, without an interrupt.
        cia.write(13, 0x01);
        cia.write(14, 0x19);
        assert_eq!((0..30).filter(|_| cia.step()).count(), 1);
        assert!(!cia.interrupts());
        assert_eq!(cia.read(13), 1);
    }

    #[test]
    fn the_second_timer_counts_the_ends_of_the_first_one() {
        let mut cia = Cia::default();
        for (register, value) in [(4, 9), (5, 0), (6, 2), (7, 0), (15, 0x51), (14, 0x11)] {
            cia.write(register, value);
        }
        for cycle in 1..=30 {
            cia.step();
            assert_eq!(cia.flags & 2 != 0, cycle == 30);
        }
    }

    #[test]
    fn the_picture_interrupts_at_a_line() {
        let mut vic = Vic::new(false);
        for (register, value) in [(0x11, 0x9b), (0x12, 0x10), (0x1a, 1)] {
            vic.write(register, value);
        }
        let mut cycles = 0;
        while !vic.interrupts() {
            vic.step();
            cycles += 1;
        }
        assert_eq!(cycles, 0x110 * 63);
        assert_eq!((vic.read(0x11), vic.read(0x12)), (0x9b, 0x10));
        vic.write(0x19, 1);
        assert!(!vic.interrupts());
        let mut vic = Vic::new(true);
        assert_eq!((0..263 * 65 * 2).filter(|_| vic.step()).count(), 2);
    }
}
