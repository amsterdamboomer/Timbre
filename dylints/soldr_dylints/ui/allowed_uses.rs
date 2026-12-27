#![allow(dead_code)]
// String literals, comments and unrelated macros are not debug markers.
pub fn fine(n: u8, note: &str) -> u8 {
    // "dbg!" inside a comment stays untouched.
    let _ = "todo!";
    let marker = "unimplemented!";
    if note.contains("dbg!") {
        return n;
    }
    n + 1
}

fn main() {}
