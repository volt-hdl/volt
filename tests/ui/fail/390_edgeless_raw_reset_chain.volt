//~ E3016
// A raw reset gets a release chain, two flip-flops on the clock, for every
// clock whose chain resets something; here the chain would reset the
// automatic reset of the child's clock port (ADR-0065 sec. 2, ADR-0072).
// The clock of `clock = none` has no edge to release it on: E3016
// (ADR-0098, ADR-0156). Up to 0.1.9 the compiler stopped with an internal
// error (#521). The help writes `reset = none` in the domain.

domain N { clock = none }

module Child {
    in  _nc : clock @N
}

module Top {
    in  rst  : reset
    in  nclk : clock @N
    let c = Child { _nc: nclk }
    //~^ ERROR raw reset 'rst' would be released on clock 'nclk' of domain 'N', which has no clock edge
}
