//! What music needs of a Commodore 64: its processor, its memory and its chips. Its own programs are not free, and
//! not there: a few instructions of ours do what songs ask of them.

use std::rc::Rc;

use mos6510::{Cpu, Model};

use crate::chips::{Cia, Vic};
use crate::file::File;
use crate::sound::{Chip, Filter, Mode, Sampler};

/// Where the processor waits once it did what it was asked for: no program is there.
const REST: u16 = 0x0002;
/// Flag of the processor: no interrupts.
const DEAF: u8 = 0x04;
/// The most cycles that the sound chips are late.
const LATE: u32 = 256;

const SYSTEM: usize = 0xe000;

/// At the addresses that songs know: those of the interrupts.
const ROUTINES: [(usize, &[u8]); 8] = [
    // An interrupt of the timer: goes on to the next one, which tells the timer that it was seen.
    (0xea31, &[0x4c, 0x7e, 0xea]),
    (0xea7e, &[0xad, 0x0d, 0xdc]),
    // Takes back Y, X and A, and returns.
    (0xea81, &[0x68, 0xa8, 0x68, 0xaa, 0x68, 0x40]),
    // The other kind of interrupts: goes where the song wants, by default just after.
    (0xfe43, &[0x78, 0x6c, 0x18, 0x03]),
    (0xfe47, &[0x48, 0xad, 0x0d, 0xdd, 0x68, 0x40]),
    (0xfebc, &[0x68, 0xa8, 0x68, 0xaa, 0x68, 0x40]),
    // Any interrupt: keeps A, X and Y, then goes where the song wants, by the instruction BRK or not.
    (
        0xff48,
        &[
            0x48, 0x8a, 0x48, 0x98, 0x48, 0xba, 0xbd, 0x04, 0x01, 0x29, 0x10, 0xd0, 0x03, 0x6c,
            0x14, 0x03, 0x6c, 0x16, 0x03,
        ],
    ),
    (0xfffa, &[0x43, 0xfe, 0x48, 0xff, 0x48, 0xff]),
];

/// What is in the memory before the song.
const MEMORY: [(usize, u16); 3] = [(0x0314, 0xea31), (0x0316, 0xea81), (0x0318, 0xfe47)];

/// The rest of the system: a call returns at once.
fn system() -> Rc<[u8]> {
    let mut system = vec![0x60; 0x1_0000 - SYSTEM];
    for (address, code) in ROUTINES {
        system[address - SYSTEM..][..code.len()].copy_from_slice(code);
    }
    system.into()
}

#[derive(Clone)]
struct Board {
    memory: Box<[u8; 0x1_0000]>,
    system: Rc<[u8]>,
    /// What the processor sees in place of the memory: the last bits of its port.
    bank: u8,
    /// The processor waits.
    rests: bool,
    timers: [Cia; 2],
    picture: Vic,
    chips: Vec<Chip>,
    /// Cycles that the sound chips still have to do.
    late: u32,
}

/// What comes out of the chips: not needed to go back somewhere.
struct Output {
    mode: Mode,
    samplers: Vec<Sampler>,
    /// Of each chip.
    frames: Vec<Vec<f32>>,
}

struct Bus<'a> {
    board: &'a mut Board,
    output: &'a mut Output,
}

impl Board {
    fn has_devices(&self) -> bool {
        self.bank & 4 != 0 && self.bank & 3 != 0
    }

    /// The sound chips do what they are late of.
    fn catch_up(&mut self, output: &mut Output) {
        let late = std::mem::take(&mut self.late);
        let outputs = output.samplers.iter_mut().zip(&mut output.frames);
        for (chip, (sampler, frames)) in self.chips.iter_mut().zip(outputs) {
            chip.run(late, output.mode, sampler, frames);
        }
    }

    fn chip(&mut self, address: u16) -> Option<&mut Chip> {
        let place = address & 0xffe0;
        let own = self.chips.iter().position(|chip| chip.address == place);
        // The first one answers everywhere in its part of the memory.
        let first = matches!(address, 0xd400..=0xd7ff).then_some(0);
        own.or(first).map(|number| &mut self.chips[number])
    }
}

impl mos6510::Bus for Bus<'_> {
    fn read(&mut self, address: u16) -> u8 {
        let board = &mut *self.board;
        let memory = board.memory[usize::from(address)];
        match address {
            // A jump to itself.
            REST..=0x0004 if board.rests => [0x4c, REST as u8, 0][usize::from(address - REST)],
            0xd000..=0xdfff if board.has_devices() => match address {
                0xd000..=0xd3ff => board.picture.read(address),
                0xdc00..=0xdcff => board.timers[0].read(address),
                0xdd00..=0xddff => board.timers[1].read(address),
                0xd800..=0xdbff => memory,
                _ => {
                    board.catch_up(self.output);
                    board.chip(address).map_or(0xff, |chip| chip.read(address))
                }
            },
            0xe000.. if board.bank & 2 != 0 => board.system[usize::from(address) - SYSTEM],
            _ => memory,
        }
    }

    fn write(&mut self, address: u16, value: u8) {
        let board = &mut *self.board;
        if !matches!(address, 0xd000..=0xdfff) || !board.has_devices() {
            board.memory[usize::from(address)] = value;
            return;
        }
        match address {
            0xd000..=0xd3ff => board.picture.write(address, value),
            0xdc00..=0xdcff => board.timers[0].write(address, value),
            0xdd00..=0xddff => board.timers[1].write(address, value),
            0xd800..=0xdbff => board.memory[usize::from(address)] = value,
            _ => {
                board.catch_up(self.output);
                if let Some(chip) = board.chip(address) {
                    chip.write(address, value);
                }
            }
        }
    }
}

/// What calls the song again and again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Caller {
    /// The interrupts that it asked for.
    Itself,
    Picture,
    Timer,
}

/// All that changes while a song plays.
#[derive(Clone)]
struct State {
    cpu: Cpu,
    board: Board,
    /// It is time to call `play`.
    due: bool,
    /// Since the start of the song.
    cycles: u64,
}

/// A song that plays, from its start.
pub struct Machine {
    state: State,
    output: Output,
    play: u16,
    caller: Caller,
}

/// Where a place in the song can be found again.
pub struct Mark(State);

/// What the processor sees for a program to run at this address: programs do not say it.
fn bank(address: u16) -> u8 {
    match address {
        0..=0x9fff => 0x37,
        0xa000..=0xcfff => 0x36,
        0xd000..=0xdfff => 0x34,
        0xe000.. => 0x35,
    }
}

impl Machine {
    /// `song`: from 1.
    pub fn new(file: &File, song: u32, filter: &Rc<Filter>) -> Self {
        let mut memory = Box::new([0; 0x1_0000]);
        for (address, value) in MEMORY {
            memory[address..][..2].copy_from_slice(&value.to_le_bytes());
        }
        // Where songs look for the kind of computer.
        memory[0x02a6] = u8::from(!file.is_ntsc);
        memory[usize::from(file.load)..][..file.program.len()].copy_from_slice(&file.program);
        let caller = match file.play {
            0 => Caller::Itself,
            _ if file.uses_timer(song) => Caller::Timer,
            _ => Caller::Picture,
        };
        let board = Board {
            memory,
            system: system(),
            bank: 0,
            rests: false,
            timers: [
                Cia::at_startup(file.is_ntsc, caller == Caller::Itself),
                Cia::default(),
            ],
            picture: Vic::new(file.is_ntsc),
            chips: file.chips.iter().copied().map(Chip::new).collect(),
            late: 0,
        };
        let mut cpu = Cpu::new(Model::Mos6510);
        cpu.set_port_input(0x17);
        cpu.s = 0xff;
        let chips = file.chips.len();
        let mut machine = Self {
            state: State {
                cpu,
                board,
                due: false,
                cycles: 0,
            },
            output: Output {
                mode: Mode::Play,
                samplers: (0..chips).map(|_| Sampler::new(filter.clone())).collect(),
                frames: vec![Vec::new(); chips],
            },
            play: file.play,
            caller,
        };
        let start = if file.is_real { 0x37 } else { bank(file.init) };
        machine.call(file.init, start, (song - 1) as u8);
        if file.is_real {
            machine.state.cpu.p &= !DEAF;
        }
        machine
    }

    /// Runs a routine, which then returns to `REST`.
    fn call(&mut self, address: u16, bank: u8, a: u8) {
        let cpu = &mut self.state.cpu;
        for byte in (REST - 1).to_be_bytes() {
            self.state.board.memory[0x100 | usize::from(cpu.s)] = byte;
            cpu.s = cpu.s.wrapping_sub(1);
        }
        cpu.set_port_registers(0x2f, bank);
        (cpu.a, cpu.x, cpu.y) = (a, 0, 0);
        cpu.jump(address);
    }

    fn step(&mut self) {
        let board = &mut self.state.board;
        let timer = board.timers[0].step();
        board.timers[1].step();
        let picture = board.picture.step();
        self.state.due |= match self.caller {
            Caller::Itself => false,
            Caller::Picture => picture,
            Caller::Timer => timer,
        };
        let cpu = &mut self.state.cpu;
        cpu.set_irq(board.timers[0].interrupts() || board.picture.interrupts());
        cpu.set_nmi(board.timers[1].interrupts());
        if cpu.at_instruction_boundary() {
            board.rests = cpu.pc == REST;
            if board.rests && self.caller == Caller::Itself {
                cpu.p &= !DEAF;
            } else if board.rests && self.state.due && !cpu.interrupt_pending() {
                self.state.due = false;
                board.rests = false;
                self.call(self.play, bank(self.play), 0);
            }
        }
        let State { cpu, board, .. } = &mut self.state;
        board.bank = cpu.port_pins();
        cpu.tick(&mut Bus {
            board,
            output: &mut self.output,
        });
        board.late += 1;
        if board.late == LATE {
            board.catch_up(&mut self.output);
        }
        self.state.cycles += 1;
    }

    fn run(&mut self, until: u64, mode: Mode) {
        self.state.board.catch_up(&mut self.output);
        self.output.mode = mode;
        while self.state.cycles < until {
            self.step();
        }
        self.state.board.catch_up(&mut self.output);
    }

    /// Runs until this cycle. Returns the frames of each chip, that the next call replaces.
    pub fn listen(&mut self, until: u64) -> &[Vec<f32>] {
        self.output.frames.iter_mut().for_each(Vec::clear);
        self.run(until, Mode::Play);
        &self.output.frames
    }

    /// Runs until this cycle without listening. `left`: cycles from there to the next frame.
    pub fn skip(&mut self, until: u64, left: f64) {
        let length = self.output.samplers[0].filter_length() as u64;
        self.run(until.saturating_sub(length), Mode::Skip);
        self.run(until, Mode::Prepare);
        for sampler in &mut self.output.samplers {
            sampler.set_left(left);
        }
    }

    pub fn mark(&self) -> Mark {
        Mark(self.state.clone())
    }

    /// `skip` must come next, for the sound to be right.
    pub fn go_back(&mut self, mark: &Mark) {
        self.state = mark.0.clone();
        self.output.samplers.iter_mut().for_each(Sampler::clear);
    }
}
