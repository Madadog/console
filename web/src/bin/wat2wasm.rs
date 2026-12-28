//! Turns a text cart into a binary one, which is all that browsers take:
//! `wat2wasm IN.wat OUT.wasm`.

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (Some(from), Some(to)) = (args.next(), args.next()) else {
        return Err("usage: wat2wasm IN.wat OUT.wasm".into());
    };
    let code = wat::parse_file(&from).map_err(|e| e.to_string())?;
    std::fs::write(&to, code).map_err(|e| format!("cannot write {to}: {e}"))
}

#[cfg(target_arch = "wasm32")]
fn main() {}
