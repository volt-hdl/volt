//~ E0014
// #725: the help writes the arm with the name this file sees, `S::Busy`;
// `State` is not in scope here. The message names the enum by its
// definition, `State`.
use lib::State as S;

module Top {
    in  s : S
    out y : u8
    y = match s {
        S::Idle => 1,
        S::Done => 2,
    }
}
