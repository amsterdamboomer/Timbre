#![allow(dead_code)]
fn sample(n: u8, flag: bool) -> u8 {
    if dbg!(n) == 3 {
        return todo!("choose a behaviour for three");
    }
    if flag {
        unimplemented!("not implemented yet")
    } else {
        n + 1
    }
}

fn main() {}
