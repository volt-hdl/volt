// parity: E2005
enum P { A(u8), B }

module M {
    out y : u8
    y = P::B as u8
}
