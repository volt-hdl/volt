//~ E3016
// The sync() source is annotated with the name of a clock port of an
// edgeless domain (`@aclk`, not `@Async`): it is in that clock's domain
// (domain-inference.md K1, ADR-0150), so the bridge captures it on aclk
// first, as for `@Async` in 207 (ADR-0054). Before ADR-0153 this spelling
// got no capture flip-flop and compiled; both spellings now give the same
// E3016.

domain Async { clock = none }
domain Fast { clock = posedge }

module EdgelessSyncSourceClockPort {
    in  aclk : clock @Async
    in  fclk : clock @Fast
    in  d    : bool @aclk
    out q    : bool @Fast

    q = sync(d, fclk)
    //~^ ERROR sync() source 'd' is captured on clock 'aclk' of domain 'Async', which has no clock edge
}
