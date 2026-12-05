// Parser, geometry, chaining, and number format tests.
mod common;

use std::f64::consts::PI;

use common::{assert_near, audit_sample, audit_text, audit_tol, count_rule, p, rect_lines, EPS};
use dxfaudit::geom::{make_arc, make_bulge, Kind};
use dxfaudit::parse::{parse_dxf_tol, to_num};
use dxfaudit::report::fmt;
use dxfaudit::samples::{fmt_g12, DxfWriter};

const LINE_DXF: &str =
    "0\nSECTION\n2\nENTITIES\n0\nLINE\n5\n1A\n8\nCUT\n10\n0.0\n20\n0.0\n11\n10.0\n21\n0.0\n0\nENDSEC\n0\nEOF\n";

// ---------- Parser ----------

#[test]
fn parser_pairs() {
    let d = parse_dxf_tol(LINE_DXF, 0.001);
    assert!(d.ok);
    assert_eq!(d.units, -1);
    assert_eq!(d.entities.len(), 1);
    assert_eq!(d.segments.len(), 1);
    assert_eq!(d.entities[0].kind, "LINE");
    assert_eq!(d.entities[0].handle, "1A");
    assert_eq!(d.entities[0].layer, "CUT");
    assert_near(d.segments[0].p1.x, 10.0, EPS);
    assert_eq!(d.segments[0].entity, 1);
}

#[test]
fn parser_crlf_and_indent() {
    let t = format!("  {}", LINE_DXF.replace('\n', "\r\n")); // some writers indent the group codes
    let d = parse_dxf_tol(&t, 0.001);
    assert!(d.ok);
    assert_eq!(d.segments.len(), 1);
    assert_eq!(d.entities[0].layer, "CUT");
    assert_eq!(d.entities[0].handle, "1A");
}

#[test]
fn parser_header_units() {
    let mut mm = DxfWriter::new(4);
    mm.line(p(0.0, 0.0), p(1.0, 0.0));
    assert_eq!(parse_dxf_tol(&mm.text(), 0.001).units, 4);
    let mut inch = DxfWriter::new(1);
    inch.line(p(0.0, 0.0), p(1.0, 0.0));
    assert_eq!(audit_text(&inch.text()).units, "inch");
    assert_eq!(audit_sample("clean_plate").units, "mm");
    assert_eq!(parse_dxf_tol(LINE_DXF, 0.001).units, -1);
}

#[test]
fn parser_lwpolyline_bulge() {
    let mut w = DxfWriter::mm();
    w.lwpoly(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)], &[1.0, 0.0], false);
    let d = parse_dxf_tol(&w.text(), 0.001);
    assert_eq!(d.segments.len(), 2);
    assert_eq!(d.segments[0].kind, Kind::Arc);
    assert_near(d.segments[0].radius, 5.0, EPS);
    assert_near(d.segments[0].sweep, PI, EPS);
    assert_eq!(d.segments[1].kind, Kind::Line);
}

#[test]
fn parser_polyline_vertex_seqend() {
    let mut w = DxfWriter::mm();
    w.polyline(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)], &[], true);
    w.line(p(50.0, 50.0), p(60.0, 50.0));
    let d = parse_dxf_tol(&w.text(), 0.001);
    assert_eq!(d.entities.len(), 2); // VERTEX and SEQEND belong to the POLYLINE
    assert_eq!(d.segments.len(), 5);
    assert_eq!(d.segments[0].entity, 1);
    assert_eq!(d.segments[4].entity, 2);
    assert_eq!(audit_text(&w.text()).closed, 1);
}

#[test]
fn parser_bad_file() {
    let d = parse_dxf_tol("hello\nworld\n", 0.001);
    assert!(!d.ok);
    assert_eq!(d.findings.len(), 1);
    assert_eq!(d.findings[0].rule, "DXF001");
    assert!(!parse_dxf_tol("0\nSECTION\n2\n", 0.001).ok); // odd line count
    assert!(!parse_dxf_tol("", 0.001).ok);
    let r = audit_sample("not_dxf");
    assert!(!r.ok);
    assert_eq!(count_rule(&r, "DXF001"), 1);
}

#[test]
fn parser_number_prefix_like_strtod() {
    assert_eq!(to_num("12.5"), 12.5);
    assert_eq!(to_num("-3"), -3.0);
    assert_eq!(to_num("1e2"), 100.0);
    assert_eq!(to_num("2.5abc"), 2.5);
    assert_eq!(to_num("1e"), 1.0);
    assert_eq!(to_num(".5"), 0.5);
    assert_eq!(to_num("abc"), 0.0);
    assert_eq!(to_num(""), 0.0);
    assert!(to_num("inf").is_infinite());
}

// ---------- Geometry ----------

#[test]
fn geom_arc_endpoints() {
    let s = make_arc(p(1.0, 2.0), 2.0, 0.0, 90.0, 1);
    assert_near(s.p0.x, 3.0, EPS);
    assert_near(s.p0.y, 2.0, EPS);
    assert_near(s.p1.x, 1.0, EPS);
    assert_near(s.p1.y, 4.0, EPS);
    assert_near(s.sweep, PI / 2.0, EPS);
    assert_near(s.length(), PI, EPS);
}

#[test]
fn geom_sweep_wrap() {
    assert_near(make_arc(p(0.0, 0.0), 1.0, 350.0, 10.0, 1).sweep, 20.0 * PI / 180.0, EPS);
    assert_near(make_arc(p(0.0, 0.0), 1.0, 90.0, 90.0, 1).sweep, 2.0 * PI, EPS); // equal angles: full circle
    assert_near(make_arc(p(0.0, 0.0), 1.0, -90.0, 450.0, 1).sweep, PI, EPS);
}

#[test]
fn geom_bulge_radius_length() {
    let s = make_bulge(p(0.0, 0.0), p(10.0, 0.0), 1.0, 1);
    assert_near(s.radius, 5.0, EPS);
    assert_near(s.length(), 5.0 * PI, EPS);
    assert_near(s.center.x, 5.0, EPS);
    assert_near(s.center.y, 0.0, EPS);
    let q = make_bulge(p(0.0, 0.0), p(10.0, 0.0), (PI / 8.0).tan(), 1);
    assert_near(q.radius, 10.0 / 2.0f64.sqrt(), EPS);
    assert_near(q.sweep, PI / 2.0, EPS);
    assert_near(q.center.y, 5.0, EPS);
    let n = make_bulge(p(0.0, 0.0), p(10.0, 0.0), -(PI / 8.0).tan(), 1);
    assert_near(n.sweep, -PI / 2.0, EPS);
    assert_near(n.center.y, -5.0, EPS);
}

#[test]
fn geom_circle_length() {
    let mut w = DxfWriter::mm();
    w.circle(p(3.0, 3.0), 4.0);
    let r = audit_text(&w.text());
    assert_near(r.cut_length, 8.0 * PI, EPS);
    assert_near(r.bbox.xmin, -1.0, EPS);
    assert_near(r.bbox.ymax, 7.0, EPS);
}

#[test]
fn geom_bbox_arc_extremes() {
    let mut w = DxfWriter::mm();
    w.arc(p(0.0, 0.0), 10.0, 45.0, 135.0);
    let r = audit_text(&w.text());
    assert_near(r.bbox.ymax, 10.0, EPS);
    assert_near(r.bbox.ymin, 10.0 * (PI / 4.0).sin(), EPS);
    assert_near(r.bbox.xmin, -10.0 * (PI / 4.0).cos(), EPS);
    assert_near(r.bbox.xmax, 10.0 * (PI / 4.0).cos(), EPS);
    let mut w2 = DxfWriter::mm();
    w2.arc(p(0.0, 0.0), 10.0, 315.0, 45.0); // crosses 0 degrees
    let r2 = audit_text(&w2.text());
    assert_near(r2.bbox.xmax, 10.0, EPS);
    assert_near(r2.bbox.ymax, 10.0 * (PI / 4.0).sin(), EPS);
}

#[test]
fn geom_mirrored_arc() {
    let mut w = DxfWriter::mm();
    w.extrusion(0.0, 0.0, -1.0);
    w.arc(p(-20.0, 0.0), 10.0, 90.0, 180.0);
    let d = parse_dxf_tol(&w.text(), 0.001);
    assert_eq!(d.segments.len(), 1);
    assert_near(d.segments[0].center.x, 20.0, EPS);
    assert_near(d.segments[0].p0.x, 30.0, EPS);
    assert_near(d.segments[0].p0.y, 0.0, EPS);
    assert_near(d.segments[0].p1.x, 20.0, EPS);
    assert_near(d.segments[0].p1.y, 10.0, EPS);
    let r = audit_sample("mirrored_arc");
    assert!(r.findings.is_empty());
    assert_eq!(r.closed, 1);
}

#[test]
fn geom_shoelace_square() {
    let mut w = DxfWriter::mm();
    w.polyline(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)], &[], true);
    assert_near(audit_text(&w.text()).outer_area, 100.0, EPS);
    let mut cw = DxfWriter::mm(); // clockwise order gives the same absolute area
    cw.lwpoly(&[p(0.0, 0.0), p(0.0, 10.0), p(10.0, 10.0), p(10.0, 0.0)], &[], true);
    assert_near(audit_text(&cw.text()).outer_area, 100.0, EPS);
}

#[test]
fn geom_area_with_bulge() {
    let mut w = DxfWriter::mm();
    // Half disk on the right side.
    w.lwpoly(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)], &[0.0, 1.0, 0.0, 0.0], true);
    let r = audit_text(&w.text());
    assert_near(r.outer_area, 100.0 + 12.5 * PI, EPS);
    assert_near(r.cut_length, 30.0 + 5.0 * PI, EPS);
    assert_near(r.bbox.xmax, 15.0, EPS);
}

// ---------- Chaining ----------

#[test]
fn chain_closed_rectangle() {
    let r = audit_text(&rect_lines(100.0));
    assert_eq!(r.contours, 1);
    assert_eq!(r.closed, 1);
    assert_eq!(r.open, 0);
    assert!(r.findings.is_empty());
}

#[test]
fn chain_open_l_shape() {
    let mut w = DxfWriter::mm();
    w.line(p(0.0, 0.0), p(10.0, 0.0));
    w.line(p(10.0, 0.0), p(10.0, 10.0));
    let r = audit_text(&w.text());
    assert_eq!(r.contours, 1);
    assert_eq!(r.closed, 0);
    assert_eq!(r.open, 1);
    assert_eq!(r.open_ends.len(), 2);
    assert_eq!(count_rule(&r, "GEO001"), 2);
}

#[test]
fn chain_snap_within_tol() {
    let mut w = DxfWriter::mm();
    w.line(p(0.0, 0.0), p(10.0, 0.0));
    w.line(p(10.0005, 0.0), p(10.0, 10.0));
    w.line(p(10.0, 10.0), p(0.0, 0.0));
    let r = audit_text(&w.text());
    assert_eq!(r.closed, 1);
    assert_eq!(count_rule(&r, "GEO001"), 0);
}

#[test]
fn chain_no_snap_beyond_tol() {
    let mut w = DxfWriter::mm();
    w.line(p(0.0, 0.0), p(10.0, 0.0));
    w.line(p(10.002, 0.0), p(10.0, 10.0));
    w.line(p(10.0, 10.0), p(0.0, 0.0));
    let r = audit_text(&w.text());
    assert_eq!(r.closed, 0);
    assert_eq!(count_rule(&r, "GEO001"), 2);
    assert_eq!(count_rule(&r, "GEO004"), 1);
    assert_eq!(audit_tol(&w.text(), 0.01).closed, 1); // a larger tol closes it
}

#[test]
fn chain_circle_alone() {
    let mut w = DxfWriter::mm();
    w.circle(p(0.0, 0.0), 2.0);
    let r = audit_text(&w.text());
    assert_eq!(r.contours, 1);
    assert_eq!(r.closed, 1);
    assert_near(r.outer_area, 4.0 * PI, EPS);
    assert!(r.findings.is_empty());
}

#[test]
fn chain_branch() {
    let mut w = DxfWriter::mm();
    w.line(p(0.0, 0.0), p(10.0, 0.0));
    w.line(p(0.0, 0.0), p(0.0, 10.0));
    w.line(p(0.0, 0.0), p(-10.0, 0.0));
    let r = audit_text(&w.text());
    assert_eq!(r.contours, 1);
    assert_eq!(r.closed, 0);
    assert_eq!(count_rule(&r, "GEO005"), 1);
    assert_eq!(count_rule(&r, "GEO001"), 3);
}

// ---------- Number format ----------

#[test]
fn fmt_four_decimals() {
    assert_eq!(fmt(1.0), "1.0000");
    assert_eq!(fmt(-2.5), "-2.5000");
    assert_eq!(fmt(-0.00001), "0.0000");
    assert_eq!(fmt(361.681409), "361.6814");
}

#[test]
fn fmt_g12_like_printf() {
    // Expected strings are C printf("%.12g") results.
    assert_eq!(fmt_g12(0.0), "0");
    assert_eq!(fmt_g12(100.0), "100");
    assert_eq!(fmt_g12(-1.0), "-1");
    assert_eq!(fmt_g12(99.995), "99.995");
    assert_eq!(fmt_g12((PI / 8.0).tan()), "0.414213562373");
    assert_eq!(fmt_g12(PI), "3.14159265359");
    assert_eq!(fmt_g12(2.0 * PI), "6.28318530718");
    assert_eq!(fmt_g12(0.0001), "0.0001");
    assert_eq!(fmt_g12(0.00001), "1e-05");
    assert_eq!(fmt_g12(123456789012345.0), "1.23456789012e+14");
    assert_eq!(fmt_g12(2.0f64.sqrt() / 2.0), "0.707106781187");
}
