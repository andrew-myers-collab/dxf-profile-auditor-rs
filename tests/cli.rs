// Command-line tests: output shape, exit codes, input errors, generate, and demo.
mod common;

use common::{last_line, read_text, run_cli, sample, save_text, tmp_path, write_sample};
use dxfaudit::audit::RULE_IDS;

fn count_of(s: &str, sub: &str) -> usize {
    s.matches(sub).count()
}

#[test]
fn out_json_shape() {
    let path = write_sample("json", "open_gap");
    let (code, text, _err) = run_cli(&["check", "--format", "json", &path]);
    assert_eq!(code, 1);
    assert!(text.starts_with("{\"files\":[{\"file\":"));
    assert!(text.contains("_open_gap.dxf\",\"units\":\"mm\",\"bbox\":["));
    assert!(text.contains("\"cut_length\":"));
    assert!(text.contains("\"contours\":1,\"closed\":0,\"open\":1"));
    assert!(text.contains("\"findings\":[{\"rule\":\"GEO001\",\"severity\":\"error\",\"entity\":2,\"handle\":\"1B\""));
    assert!(text.contains("\"x\":99.5000,\"y\":0.0000"));
    assert!(text.contains("\"summary\":{\"files\":1,\"errors\":3,\"warnings\":0}"));
    assert_eq!(count_of(&text, "{"), count_of(&text, "}"));
    assert_eq!(count_of(&text, "["), count_of(&text, "]"));
}

#[test]
fn out_text_summary_line() {
    let path = write_sample("text", "open_gap");
    let (code, text, _err) = run_cli(&["check", &path]);
    assert_eq!(code, 1);
    assert_eq!(last_line(&text), "1 file(s), 3 error(s), 0 warning(s)");
    assert!(text.contains(
        "_open_gap.dxf: GEO001 error: open contour end at (99.5000, 0.0000) (entity #2, handle 1B, layer CUT)"
    ));
    assert!(text.contains("_open_gap.dxf: GEO008 error: no closed contour in file\n"));
}

#[test]
fn out_exit_codes() {
    let clean = write_sample("codes", "clean_plate");
    let open = write_sample("codes", "open_gap");
    let bad = write_sample("codes", "not_dxf");
    assert_eq!(run_cli(&["check", &clean]).0, 0);
    assert_eq!(run_cli(&["check", &open]).0, 1);
    assert_eq!(run_cli(&["check", &bad]).0, 2);
    assert_eq!(run_cli(&["check"]).0, 2);
    assert_eq!(run_cli(&["bogus"]).0, 2);
    assert_eq!(run_cli(&["check", "--format", "xml", &clean]).0, 2);
    assert_eq!(run_cli(&["--version"]).0, 0);
    assert_eq!(run_cli(&["--version"]).1, "dxfaudit 1.0.0\n");
    assert_eq!(run_cli(&["--help"]).0, 0);
    assert_eq!(run_cli(&[]).0, 2);
}

#[test]
fn out_disable() {
    let path = write_sample("disable", "open_gap");
    let (code, text, _err) = run_cli(&["check", "--disable", "GEO001,GEO008", &path]);
    assert_eq!(code, 0);
    assert_eq!(last_line(&text), "1 file(s), 0 error(s), 0 warning(s)");
    let (code, _out, err) = run_cli(&["check", "--disable", "GEO999", &path]);
    assert_eq!(code, 2);
    assert!(err.starts_with("dxfaudit: unknown rule ID GEO999\n"));
}

#[test]
fn input_missing_file() {
    let (code, out, _err) = run_cli(&["check", "t_no_such_file.dxf"]);
    assert_eq!(code, 2);
    assert!(out.contains("t_no_such_file.dxf: DXF001 error: cannot read file\n"));
    let (code, _out, err) = run_cli(&["stats", "t_no_such_file.dxf"]);
    assert_eq!(code, 2);
    assert!(err.contains("DXF001 error: cannot read file"));
}

#[test]
fn input_empty_file() {
    let path = save_text("t_empty.dxf", "");
    let (code, out, _err) = run_cli(&["check", &path]);
    assert_eq!(code, 2);
    assert!(out.contains("t_empty.dxf: DXF001 error: not an ASCII DXF file\n"));
}

#[test]
fn input_bad_value() {
    let path = write_sample("badval", "clean_plate");
    for bad in ["abc", "0", "-1", ""] {
        let (code, _out, err) = run_cli(&["check", "--tol", bad, &path]);
        assert_eq!(code, 2, "--tol {}", bad);
        assert!(err.starts_with("dxfaudit: --tol needs a positive number\n"));
    }
    assert_eq!(run_cli(&["check", &path, "--tol"]).0, 2);
    assert_eq!(run_cli(&["check", "--layers", ",", &path]).0, 2);
    assert_eq!(run_cli(&["check", "--layers"]).0, 2);
}

#[test]
fn input_wrong_option() {
    let path = write_sample("wrongopt", "clean_plate");
    let (code, _out, err) = run_cli(&["check", "--warp", &path]);
    assert_eq!(code, 2);
    assert!(err.starts_with("dxfaudit: unknown option --warp\n"));
    assert!(err.contains("usage:"));
    assert_eq!(run_cli(&["check", "--extended", &path]).0, 2); // --extended is for demo only
    assert_eq!(run_cli(&["stats", &path, &path]).0, 2);
}

#[test]
fn tol_option_changes_snapping() {
    let mut w = dxfaudit::samples::DxfWriter::mm();
    w.line(common::p(0.0, 0.0), common::p(10.0, 0.0));
    w.line(common::p(10.002, 0.0), common::p(10.0, 10.0));
    w.line(common::p(10.0, 10.0), common::p(0.0, 0.0));
    let path = save_text("t_tol.dxf", &w.text());
    assert_eq!(run_cli(&["check", &path]).0, 1);
    assert_eq!(run_cli(&["check", "--tol", "0.01", &path]).0, 0);
}

#[test]
fn generate_writes_sample() {
    let out = tmp_path("t_gen.dxf");
    let (code, text, _err) = run_cli(&["generate", "branch", &out]);
    assert_eq!(code, 0);
    assert_eq!(text, format!("wrote {}\n", out));
    assert_eq!(read_text(&out), sample("branch"));
    let (code, _out, err) = run_cli(&["generate", "no_such_sample", &tmp_path("t_gen2.dxf")]);
    assert_eq!(code, 2);
    assert!(err.contains("unknown sample no_such_sample; names: clean_plate open_gap"));
    assert!(err.contains(" curves blocks layers\n"));
}

#[test]
fn demo_reports_every_rule() {
    let dir = tmp_path("t_demo");
    let (code, text, _err) = run_cli(&["demo", &dir]);
    assert_eq!(code, 0);
    assert!(last_line(&text).starts_with("9 file(s), "));
    assert_eq!(last_line(&text), "9 file(s), 14 error(s), 4 warning(s)");
    assert!(text.contains("/clean_plate.dxf: OK  bbox 100.0000 x 60.0000 mm  cut 361.6814 mm  pierces 3\n"));
    assert!(text.contains("/not_dxf.dxf: DXF001 error: not an ASCII DXF file\n"));
    for id in RULE_IDS.iter() {
        assert!(text.contains(&format!(" {} ", id)), "rule {}", id);
    }
    // A bad file inside a folder is an error finding.
    assert_eq!(run_cli(&["check", &dir]).0, 1);
}

#[test]
fn demo_extended() {
    let dir = tmp_path("t_demo_ext");
    let (code, text, _err) = run_cli(&["demo", &dir, "--extended"]);
    assert_eq!(code, 0);
    assert!(last_line(&text).starts_with("12 file(s), "));
    assert!(text.contains("/curves.dxf: GEO006 warning: ELLIPSE is not measured"));
    let dir2 = tmp_path("t_demo_ext2");
    let (code, text, _err) = run_cli(&[
        "demo",
        &dir2,
        "--extended",
        "--measure-curves",
        "--expand-blocks",
        "--ignore-layers",
        "DIM,NOTES",
    ]);
    assert_eq!(code, 0);
    assert!(text.contains("/curves.dxf: OK  bbox 100.0000 x 52.5000 mm"));
    assert!(text.contains("/blocks.dxf: OK  bbox 190.0000 x 100.0000 mm  cut 765.6637 mm  pierces 6\n"));
    assert_eq!(run_cli(&["check", "--extended", &dir]).0, 2);
    let out = tmp_path("t_gen_curves.dxf");
    assert_eq!(run_cli(&["generate", "curves", &out]).0, 0);
    assert_eq!(read_text(&out), sample("curves"));
}

#[test]
fn demo_too_many_dirs() {
    let (code, _out, err) = run_cli(&["demo", "a_dir", "b_dir"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("dxfaudit: demo needs DIR\n"));
}
