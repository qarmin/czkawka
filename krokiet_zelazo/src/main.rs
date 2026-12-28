// No console window beside the application on Windows.
#![windows_subsystem = "windows"]
#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command line tool prints its result"
)]

use std::process::ExitCode;

use krokiet_zelazo::run;

fn main() -> ExitCode {
    match run(std::env::args().skip(1)) {
        Ok(output) => {
            if !output.is_empty() {
                println!("{output}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
