// Golden tests: the port output must equal the output of the original (see golden/README.md).
mod common;

use common::{normalize, read_text, run_cli, tmp_path};
use dxfaudit::samples::{sample_dxf, EXTRA_SAMPLE_NAMES, SAMPLE_NAMES};

const GOLDEN_DIR: &str = "golden/demo-out";

/// Port output with the golden folder prefix changed to the prefix of the original run.
fn as_original(text: &str) -> String {
    normalize(text).replace("golden/demo-out/", "demo-out/")
}

fn expected_demo() -> String {
    read_text("golden/expected/demo.txt")
}

/// The lines of the original demo output for one file.
fn expected_lines_for(name: &str) -> Vec<String> {
    let prefix = format!("demo-out/{}.dxf:", name);
    expected_demo()
        .lines()
        .filter(|l| l.starts_with(&prefix))
        .map(|l| l.to_string())
        .collect()
}

/// Check one golden file by itself: the finding and stats lines and the exit code.
fn golden_file(name: &str, want_code: i32) {
    let path = format!("{}/{}.dxf", GOLDEN_DIR, name);
    let (code, out, _err) = run_cli(&["check", &path]);
    let got = as_original(&out);
    let mut lines: Vec<String> = got.lines().map(|l| l.to_string()).collect();
    let summary = lines.pop().unwrap_or_default();
    assert!(summary.starts_with("1 file(s), "), "summary line: {}", summary);
    assert_eq!(lines, expected_lines_for(name), "file {}", name);
    assert_eq!(code, want_code, "exit code of {}", name);
}

#[test]
fn golden_demo_folder_text() {
    let (code, out, _err) = run_cli(&["check", GOLDEN_DIR]);
    assert_eq!(as_original(&out), expected_demo());
    assert_eq!(code, 1); // not_dxf in a folder is an error finding, not exit 2
}

#[test]
fn golden_clean_plate() {
    golden_file("clean_plate", 0);
}

#[test]
fn golden_open_gap() {
    golden_file("open_gap", 1);
}

#[test]
fn golden_near_miss() {
    golden_file("near_miss", 1);
}

#[test]
fn golden_duplicates() {
    golden_file("duplicates", 1);
}

#[test]
fn golden_zero_length() {
    golden_file("zero_length", 1);
}

#[test]
fn golden_branch() {
    golden_file("branch", 1);
}

#[test]
fn golden_extras() {
    golden_file("extras", 1);
}

#[test]
fn golden_mirrored_arc() {
    golden_file("mirrored_arc", 0);
}

#[test]
fn golden_not_dxf() {
    golden_file("not_dxf", 2);
}

#[test]
fn golden_open_gap_json() {
    let (code, out, _err) = run_cli(&["check", "--format", "json", "golden/demo-out/open_gap.dxf"]);
    assert_eq!(as_original(&out), read_text("golden/expected/open_gap.json"));
    assert_eq!(code, 1);
}

#[test]
fn golden_extended_prefixes() {
    let (code, out, _err) = run_cli(&[
        "check",
        "--measure-curves",
        "--expand-blocks",
        "--ignore-layers",
        "DIM,NOTES",
        "golden/extended",
    ]);
    let got = normalize(&out).replace("golden/extended/", "extended/");
    for want in read_text("golden/expected/extended_prefixes.txt").lines() {
        assert!(
            got.lines().any(|l| l.starts_with(want)),
            "no output line starts with: {}\noutput:\n{}",
            want,
            got
        );
    }
    // With all three flags each extra sample is clean apart from the LAY001 warnings.
    assert!(got.ends_with("3 file(s), 0 error(s), 2 warning(s)\n"), "{}", got);
    assert_eq!(code, 0);
}

#[test]
fn generate_matches_golden_inputs() {
    for name in SAMPLE_NAMES.iter() {
        let want = read_text(&format!("golden/demo-out/{}.dxf", name));
        assert_eq!(sample_dxf(name).unwrap(), want, "sample {}", name);
    }
    for name in EXTRA_SAMPLE_NAMES.iter() {
        let want = read_text(&format!("golden/extended/{}.dxf", name));
        assert_eq!(sample_dxf(name).unwrap(), want, "sample {}", name);
    }
}

#[test]
fn demo_output_equals_golden() {
    let dir = tmp_path("golden_demo");
    let (code, out, _err) = run_cli(&["demo", &dir]);
    assert_eq!(code, 0);
    let prefix = format!("{}/", dir.replace('\\', "/"));
    let got = normalize(&out).replace(&prefix, "demo-out/");
    assert_eq!(got, expected_demo());
}
