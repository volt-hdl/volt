// A bits<K> value crosses pipeline stages (ADR-0038 §2: bool, uN, iN and
// bits<K>; #245). The stage registers are bits<8>, and their reset, bubble
// and flush value is 0 written as `0 as bits<8>`, an unsuffixed literal
// converted to bits<N> (type-inference §3.6).
pipeline(3) BitsPipe {
    in  clk  : clock
    in  x    : bits<8>
    in  hold : bool
    in  fl   : bool
    out y    : bits<8>

    stage F {
        let a : bits<8> = x
    }
    stage D {
        let b : bits<8> = a
        stall when hold
    }
    stage E {
        let c : bits<8> = b
    }

    flush F, D when fl

    y = stage(E).c
}
