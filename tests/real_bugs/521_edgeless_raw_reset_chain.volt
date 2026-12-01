//~ E3016
// #521: a raw reset port gets a release synchronizer, two flip-flops on the
// clock, for every clock it feeds whose chain something uses (ADR-0065
// sec. 2, ADR-0072); here the chain would reset the automatic reset of the
// child's clock port. The clock of `domain N { clock = none }` has no edge,
// and a flip-flop on a clock without an edge is E3016 (ADR-0098). Up to
// 0.1.9 `volt check` and `volt build` stopped with an internal error
// ("entered unreachable code", exit code 101). Fixed by the pull request
// that closes #521 (ADR-0156): E3016, and its help writes `reset = none`
// in the domain. The child's port is named `_nc`: it is unused there.
domain N { clock = none }

module Child {
    in  _nc : clock @N
}

module Top {
    in  rst  : reset
    in  nclk : clock @N
    let c = Child { _nc: nclk }
}
