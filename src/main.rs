// Entry point: run the command line and set the exit code.
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = String::new();
    let mut err = String::new();
    let code = dxfaudit::cli::run(&args, &mut out, &mut err);
    let mut stdout = std::io::stdout();
    let _ = stdout.write_all(out.as_bytes());
    let _ = stdout.flush();
    let mut stderr = std::io::stderr();
    let _ = stderr.write_all(err.as_bytes());
    let _ = stderr.flush();
    std::process::exit(code);
}
