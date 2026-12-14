fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(aether_cli::run(&args));
}
