use super::app::App;
use super::erg::{Workout, load_erg_workout, parse_zwo_workout};

/// Build the loaded workout (if any) from a CLI-supplied path, or `None`.
pub fn resolve_workout(ftp: u16) -> Option<Workout> {
    // `--help` / `--version` are handled before we get here.
    let arg = std::env::args().nth(1)?;
    let path = std::path::Path::new(&arg);
    if arg.ends_with(".erg") {
        match load_erg_workout(path) {
            Ok(w) => Some(w),
            Err(e) => {
                eprintln!("Failed to load workout: {e}");
                None
            }
        }
    } else if arg.ends_with(".zwo") {
        match parse_zwo_workout(path, ftp) {
            Ok(w) => Some(w),
            Err(e) => {
                eprintln!("Failed to load workout: {e}");
                None
            }
        }
    } else {
        None
    }
}

/// Handle `--help` / `--version`. Returns `true` when the program should exit
/// immediately after printing (the TUI is not started).
pub fn handle_cli_args() -> bool {
    let mut args = std::env::args().skip(1);
    let Some(arg) = args.next() else {
        return false;
    };
    match arg.as_str() {
        "--help" | "-h" => {
            println!(
                "Olympus {} - a terminal cycling trainer\n\n\
                 USAGE:\n    olympus [OPTIONS] [WORKOUT]\n\n\
                 ARGS:\n    WORKOUT    Optional path to a .erg or .zwo workout file\n\n\
                 OPTIONS:\n    -h, --help       Print this help message\n    -V, --version    Print version information",
                App::version_static()
            );
            true
        }
        "--version" | "-V" => {
            println!("olympus {}", App::version_static());
            true
        }
        _ => false,
    }
}
