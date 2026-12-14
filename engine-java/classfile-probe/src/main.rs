//! CLI for classfile-probe: `classfile-probe <file.class>` prints JSON.

use std::io::Read;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        eprintln!("usage: classfile-probe <file.class>");
        std::process::exit(2);
    }
    let mut bytes = Vec::new();
    match std::fs::File::open(&args[1])
        .map_err(|e| e.to_string())
        .and_then(|mut f| f.read_to_end(&mut bytes).map_err(|e| e.to_string()))
    {
        Ok(_) => {}
        Err(e) => {
            eprintln!("error: read {}: {e}", args[1]);
            std::process::exit(1);
        }
    }
    match classfile_probe::probe(&bytes) {
        Ok(info) => {
            println!("{}", serde_json::to_string_pretty(&info).unwrap());
        }
        Err(e) => {
            eprintln!("error: {}", e);
            std::process::exit(1);
        }
    }
}
