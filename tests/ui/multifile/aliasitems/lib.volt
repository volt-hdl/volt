// Items that main.volt imports under another name (#161).
pub const MASK : u8 = 7
pub const WIDTH : u32 = 4

pub fn flip(a: u8) -> u8 { a ^ 1 }

pub struct Pair {
    a : u8,
    b : u8
}

pub enum State : bits<2> { Idle = 0, Busy = 1, Done = 2 }

pub type Word = u8

pub domain Fast { clock = posedge, reset = sync active_high }

pub module Pass {
    in  a : u8
    out b : u8
    b = a
}
