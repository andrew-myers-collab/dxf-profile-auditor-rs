// Rule tests: each rule fires on its input and does not fire on clean_plate.
mod common;

use std::f64::consts::PI;

use common::{
    assert_near, audit_sample, audit_text, clean_has_no, count_rule, p, rules_of, run_cli, write_sample,
};
use dxfaudit::report::fmt;
use dxfaudit::samples::{DxfWriter, SAMPLE_NAMES};

#[test]
fn rule_geo001_open_contour() {
    let r = audit_sample("open_gap");
    assert_eq!(count_rule(&r, "GEO001"), 2);
    assert_eq!(r.findings[0].entity, 2);
    assert!(clean_has_no("GEO001"));
}

#[test]
fn rule_geo002_duplicate() {
    assert_eq!(count_rule(&audit_sample("duplicates"), "GEO002"), 2);
    let mut arcs = DxfWriter::mm();
    arcs.arc(p(0.0, 0.0), 5.0, 0.0, 90.0);
    arcs.arc(p(0.0, 0.0), 5.0, 0.0, 90.0);
    assert_eq!(count_rule(&audit_text(&arcs.text()), "GEO002"), 1);
    // Same center, radius, and end points, other side of the circle: not a duplicate.
    let mut complement = DxfWriter::mm();
    complement.arc(p(0.0, 0.0), 5.0, 0.0, 90.0);
    complement.arc(p(0.0, 0.0), 5.0, 90.0, 0.0);
    let c = audit_text(&complement.text());
    assert_eq!(count_rule(&c, "GEO002"), 0);
    assert_eq!(c.closed, 1);
    let mut circles = DxfWriter::mm();
    circles.circle(p(1.0, 1.0), 3.0);
    circles.circle(p(1.0, 1.0), 3.0);
    let cr = audit_text(&circles.text());
    assert_eq!(count_rule(&cr, "GEO002"), 1);
    assert_eq!(cr.contours, 1);
    assert!(clean_has_no("GEO002"));
}

#[test]
fn rule_geo003_zero_length() {
    assert_eq!(count_rule(&audit_sample("zero_length"), "GEO003"), 2);
    let mut w = DxfWriter::mm(); // repeated vertex
    w.lwpoly(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)], &[], true);
    let r = audit_text(&w.text());
    assert_eq!(count_rule(&r, "GEO003"), 1);
    assert_eq!(r.closed, 1);
    assert!(clean_has_no("GEO003"));
}

#[test]
fn rule_geo004_near_miss() {
    let r = audit_sample("near_miss");
    assert_eq!(count_rule(&r, "GEO004"), 1);
    let f = r.findings.iter().find(|f| f.rule == "GEO004").unwrap();
    assert!(f.message.contains("0.0050"));
    assert!(!f.error);
    assert_eq!(count_rule(&audit_sample("open_gap"), "GEO004"), 0);
    assert!(clean_has_no("GEO004"));
}

#[test]
fn rule_geo005_branch() {
    assert_eq!(count_rule(&audit_sample("branch"), "GEO005"), 2);
    assert!(clean_has_no("GEO005"));
}

#[test]
fn rule_geo006_curve_not_measured() {
    assert_eq!(count_rule(&audit_sample("extras"), "GEO006"), 1);
    let mut w = DxfWriter::mm();
    w.other("ELLIPSE", p(0.0, 0.0));
    assert_eq!(count_rule(&audit_text(&w.text()), "GEO006"), 1);
    assert!(clean_has_no("GEO006"));
}

#[test]
fn rule_geo007_not_profile() {
    assert_eq!(count_rule(&audit_sample("extras"), "GEO007"), 1);
    let mut w = DxfWriter::mm();
    w.other("INSERT", p(0.0, 0.0));
    w.other("POINT", p(1.0, 1.0));
    assert_eq!(count_rule(&audit_text(&w.text()), "GEO007"), 2);
    assert!(clean_has_no("GEO007"));
}

#[test]
fn rule_geo008_no_closed_contour() {
    assert_eq!(count_rule(&audit_sample("open_gap"), "GEO008"), 1);
    assert_eq!(count_rule(&audit_text(&DxfWriter::mm().text()), "GEO008"), 1); // empty file
    assert!(clean_has_no("GEO008"));
}

#[test]
fn rule_geo009_extrusion() {
    let r = audit_sample("extras");
    assert_eq!(count_rule(&r, "GEO009"), 1);
    assert_eq!(r.dwg.segments.len(), 4); // the 3D line is skipped
    assert!(clean_has_no("GEO009"));
}

#[test]
fn rule_unit001_units() {
    assert_eq!(count_rule(&audit_sample("extras"), "UNIT001"), 1);
    let mut w = DxfWriter::new(0);
    w.circle(p(0.0, 0.0), 1.0);
    let r = audit_text(&w.text());
    assert_eq!(count_rule(&r, "UNIT001"), 1);
    assert_eq!(r.units, "unitless");
    assert!(clean_has_no("UNIT001"));
}

#[test]
fn rule_dxf001_not_dxf() {
    let r = audit_sample("not_dxf");
    assert_eq!(rules_of(&r), vec!["DXF001".to_string()]);
    assert_eq!(r.findings[0].message, "not an ASCII DXF file");
    assert!(clean_has_no("DXF001"));
}

#[test]
fn rule_open_line_sample() {
    // samples/open_line.dxf: one LINE, so two open ends and no closed contour.
    let (code, out, _err) = run_cli(&["check", "samples/open_line.dxf"]);
    assert_eq!(code, 1);
    assert!(out.contains("samples/open_line.dxf: GEO001 error: open contour end at (0.0000, 0.0000)"));
    assert!(out.contains("samples/open_line.dxf: GEO008 error: no closed contour in file\n"));
    assert!(out.ends_with("1 file(s), 3 error(s), 0 warning(s)\n"));
}

#[test]
fn samples_expected_table() {
    let table: Vec<(&str, Vec<&str>)> = vec![
        ("clean_plate", vec![]),
        ("open_gap", vec!["GEO001", "GEO001", "GEO008"]),
        ("near_miss", vec!["GEO001", "GEO001", "GEO004", "GEO008"]),
        ("duplicates", vec!["GEO002", "GEO002"]),
        ("zero_length", vec!["GEO003", "GEO003"]),
        ("branch", vec!["GEO005", "GEO005"]),
        ("extras", vec!["GEO006", "GEO007", "GEO009", "UNIT001"]),
        ("mirrored_arc", vec![]),
        ("not_dxf", vec!["DXF001"]),
    ];
    assert_eq!(table.len(), SAMPLE_NAMES.len());
    for (name, want) in &table {
        let got = rules_of(&audit_sample(name));
        let want: Vec<String> = want.iter().map(|s| s.to_string()).collect();
        assert_eq!(got, want, "sample {}", name);
    }
}

#[test]
fn stats_clean_plate() {
    let r = audit_sample("clean_plate");
    assert_eq!(fmt(r.cut_length), "361.6814");
    assert_eq!(r.contours, 3);
    assert_eq!(r.closed, 3);
    assert_eq!(fmt(r.bbox.width()), "100.0000");
    assert_eq!(fmt(r.bbox.height()), "60.0000");
    // Rectangle minus the four corner pieces.
    assert_near(r.outer_area, 6000.0 - (4.0 - PI) * 25.0, 1e-6);
    let path = write_sample("stats", "clean_plate");
    let (code, text, _err) = run_cli(&["stats", &path]);
    assert_eq!(code, 0);
    assert!(text.contains("cut_length  361.6814"));
    assert!(text.contains("pierces     3"));
    let (code, text, _err) = run_cli(&["stats", "--format", "json", &path]);
    assert_eq!(code, 0);
    assert!(text.contains("\"findings\":[]"));
    assert!(text.contains("\"cut_length\":361.6814"));
    assert!(text.ends_with("\"summary\":{\"files\":1,\"errors\":0,\"warnings\":0}}\n"));
}
