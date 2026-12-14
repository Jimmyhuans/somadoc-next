//! `soma` — the command-line entry point. The program lives in
//! `soma_cli::run_os` so it can be tested in-process as well as through the
//! binary.

fn main() -> std::process::ExitCode {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let code = soma_cli::run_os(&args, &mut std::io::stdout(), &mut std::io::stderr());
    std::process::ExitCode::from(u8::try_from(code).unwrap_or(1))
}
