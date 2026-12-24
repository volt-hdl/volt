//~ E2005
// An empty array literal has no element to take a type from.

module EmptyArrayLiteral {
    in  a : u8
    out p : u8
    out q : u8
    out r : u8
    out s : u8
    out t : u8
    out u : bool

    p = []
//~^ ERROR cannot determine the element type of an empty array literal
    q = [] + 1
//~^ ERROR cannot determine the element type of an empty array literal
    r = [][0]
//~^ ERROR cannot determine the element type of an empty array literal
    s = a + [][0 +: 8]
//~^ ERROR cannot determine the element type of an empty array literal
    t = [][true -: true]
//~^ ERROR cannot determine the element type of an empty array literal
    u = a == []
//~^ ERROR cannot determine the element type of an empty array literal
}
