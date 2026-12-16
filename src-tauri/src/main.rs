// Release builds on Windows are GUI apps: no console window behind the main one. With arguments
// the same executable is the command line, and attaches to the console it was started from.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // macOS used to pass a process serial number to apps opened from the Finder.
    let args: Vec<_> = std::env::args_os().filter(|a| !a.to_string_lossy().starts_with("-psn_")).collect();
    if args.len() > 1 {
        husk_lib::attach_console();
        std::process::exit(husk_cli::run(args));
    }
    husk_lib::run()
}
