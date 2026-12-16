//~ E1003
// #155: a module-level `let` with the name of a bundle port was accepted
// with no diagnostic. The parser expands the port to `aw_addr` before name
// resolution, so the resolver never saw `aw` twice: `aw.addr` read the port
// and `aw` the `let`. Two declarations of one name in one scope are E1003
// (name-resolution.md sec. 6). Fixed by the pull request that closes #155.
struct port Req {
    out addr : u8
}

module M {
    in  aw : Req
    in  s  : u8
    out y  : u8
    out z  : u8
    let aw : u8 = s
    y = aw.addr
    z = aw
}
