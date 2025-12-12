use crate::{ast::File, parser::Parse};

#[test]
fn test_type() {
    let t = File::parse_str(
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

#[allow(non_camel_case_types)]
pub struct node_swap {}
#[automatically_derived]
impl Default for node_swap {
    fn default() -> Self {
        Self::new()
    }
}
impl node_swap {
    pub fn new() -> Self {
        Self {}
    }
    pub fn reset(&mut self) {}
    #[allow(unused_parens)]
    pub fn step(&mut self, va: i64, vb: i64) -> (i64, i64) {
        let (vx, vy) = (vb, va);
        return (vx, vy);
    }
}
#[allow(non_camel_case_types)]
pub struct node_c_swap {
    v0: node_swap,
}
#[automatically_derived]
impl Default for node_c_swap {
    fn default() -> Self {
        Self::new()
    }
}
impl node_c_swap {
    pub fn new() -> Self {
        Self {
            v0: node_swap::new(),
        }
    }
    pub fn reset(&mut self) {
        self.v0.reset();
    }
    #[allow(unused_parens)]
    pub fn step(&mut self, va: i64, vb: i64, vc: bool) -> (i64, i64) {
        let (vx, vy) = {
            let tmp_true = { self.v0.step(va, vb) };
            let tmp_false = (va, vb);
            if vc { tmp_true } else { tmp_false }
        };
        return (vx, vy);
    }
}
#[allow(non_camel_case_types)]
pub struct node_check {
    v0: node_c_swap,
    v1: node_swap,
}
#[automatically_derived]
impl Default for node_check {
    fn default() -> Self {
        Self::new()
    }
}
impl node_check {
    pub fn new() -> Self {
        Self {
            v0: node_c_swap::new(),
            v1: node_swap::new(),
        }
    }
    pub fn reset(&mut self) {
        self.v0.reset();
        self.v1.reset();
    }
    #[allow(unused_parens)]
    pub fn step(&mut self, va: i64) -> (i64, i64) {
        let (vx, vy) = {
            let (tmp0, tmp1) = { self.v1.step(5i64, 8i64) };
            self.v0.step(tmp0, tmp1, true)
        };
        return (vx, vy);
    }
}
