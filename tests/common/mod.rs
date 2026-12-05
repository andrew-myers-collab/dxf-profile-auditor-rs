// Shared helpers for the integration tests.
#![allow(dead_code)]

use dxfaudit::audit::{audit, Report};
use dxfaudit::geom::Vec2;
use dxfaudit::parse::Options;
use dxfaudit::samples::{sample_dxf, DxfWriter};

pub const EPS: f64 = 1e-6;

pub fn p(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

pub fn assert_near(got: f64, want: f64, eps: f64) {
    assert!(
        (got - want).abs() <= eps,
        "got {} want {} (eps {})",
        got,
        want,
        eps
    );
}

pub fn sample(name: &str) -> String {
    sample_dxf(name).expect("known sample name")
}

pub fn opts(tol: f64) -> Options {
    Options {
        tol,
        ..Options::default()
    }
}

pub fn audit_text(text: &str) -> Report {
    audit("t.dxf", text, &Options::default())
}

pub fn audit_tol(text: &str, tol: f64) -> Report {
    audit("t.dxf", text, &opts(tol))
}

pub fn audit_opt(text: &str, o: &Options) -> Report {
    audit("t.dxf", text, o)
}

pub fn audit_sample(name: &str) -> Report {
    audit_text(&sample(name))
}

pub fn curves_on() -> Options {
    Options {
        measure_curves: true,
        ..Options::default()
    }
}

pub fn blocks_on() -> Options {
    Options {
        expand_blocks: true,
        ..Options::default()
    }
}

pub fn count_rule(r: &Report, id: &str) -> usize {
    r.findings.iter().filter(|f| f.rule == id).count()
}

pub fn rules_of(r: &Report) -> Vec<String> {
    r.findings.iter().map(|f| f.rule.clone()).collect()
}

pub fn message_of(r: &Report, id: &str) -> String {
    for f in &r.findings {
        if f.rule == id {
            return f.message.clone();
        }
    }
    String::new()
}

pub fn clean_has_no(id: &str) -> bool {
    count_rule(&audit_sample("clean_plate"), id) == 0
}

/// Run the command line. Returns (exit code, stdout, stderr).
pub fn run_cli(args: &[&str]) -> (i32, String, String) {
    let owned: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let mut out = String::new();
    let mut err = String::new();
    let code = dxfaudit::cli::run(&owned, &mut out, &mut err);
    (code, out, err)
}

/// A path in the Cargo temp folder for integration tests.
pub fn tmp_path(name: &str) -> String {
    let dir = env!("CARGO_TARGET_TMPDIR");
    format!("{}/{}", dir, name)
}

/// Write text to a temp file and return its path.
pub fn save_text(name: &str, text: &str) -> String {
    let path = tmp_path(name);
    std::fs::write(&path, text).expect("write temp file");
    path
}

/// Write a sample to a temp file. `tag` keeps the file names of parallel tests apart.
pub fn write_sample(tag: &str, name: &str) -> String {
    save_text(&format!("t_{}_{}.dxf", tag, name), &sample(name))
}

/// Text with CRLF changed to LF (git on Windows can check files out with CRLF).
pub fn normalize(s: &str) -> String {
    s.replace("\r\n", "\n")
}

pub fn read_text(path: &str) -> String {
    normalize(&std::fs::read_to_string(path).expect("read file"))
}

pub fn last_line(s: &str) -> String {
    let t = s.trim_end_matches(|c: char| c == '\n' || c == '\r');
    match t.rfind('\n') {
        Some(i) => t[i + 1..].to_string(),
        None => t.to_string(),
    }
}

/// A 100 x 60 rectangle of 4 lines; gap_x < 100 opens it at the bottom right.
pub fn rect_lines(gap_x: f64) -> String {
    let mut w = DxfWriter::mm();
    w.line(p(0.0, 0.0), p(gap_x, 0.0));
    w.line(p(100.0, 0.0), p(100.0, 60.0));
    w.line(p(100.0, 60.0), p(0.0, 60.0));
    w.line(p(0.0, 60.0), p(0.0, 0.0));
    w.text()
}
