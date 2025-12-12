use crate::{ast::FileAst, parser::Parse};

#[test]
fn test_type() {
    let t = FileAst::parse_str(
        "
node swap(a: int; b: int) returns (x: int; y: int);
let
    (x, y) = (b, a);
tel

node c_swap(a: int; b: int; c: bool) returns (x: int; y: int);
let
    (x, y) = if c then swap(a, b) else (a, b);
tel

 node check (a: int) returns (x: int; y: int);
let
  (x, y) = c_swap(swap(5,8), true);
tel",
    )
    .unwrap()
    .typed()
    .unwrap()
    .validate()
    .unwrap()
    .schedule()
    .unwrap()
    .compile();

    println!("{t}");
}
