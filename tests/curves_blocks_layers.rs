// Tests of --measure-curves (ELLIPSE, SPLINE), --expand-blocks (BLK001-BLK003), and the layer rules (LAY001).
mod common;

use std::f64::consts::PI;

use common::{
    assert_near, audit_opt, audit_sample, audit_text, blocks_on, count_rule, curves_on, message_of, p, rect_lines,
    rules_of, run_cli, sample, save_text, write_sample, EPS,
};
use dxfaudit::audit::count_errors;
use dxfaudit::geom::Vec2;
use dxfaudit::parse::Options;
use dxfaudit::report::fmt;
use dxfaudit::samples::{DxfWriter, EXTRA_SAMPLE_NAMES};

/// Closed-form length of the quadratic Bezier curve p0, p1, p2.
fn bezier2_length(p0: Vec2, p1: Vec2, p2: Vec2) -> f64 {
    let ax = p0.x - 2.0 * p1.x + p2.x;
    let ay = p0.y - 2.0 * p1.y + p2.y;
    let bx = p1.x - p0.x;
    let by = p1.y - p0.y;
    let a = ax * ax + ay * ay;
    let b = ax * bx + ay * by;
    let c = bx * bx + by * by;
    let k = c / a - (b / a) * (b / a);
    let f = |u: f64| {
        let q = (u * u + k).sqrt();
        u / 2.0 * q + k / 2.0 * (u + q).ln()
    };
    2.0 * a.sqrt() * (f(1.0 + b / a) - f(b / a))
}

fn square_block(w: &mut DxfWriter, name: &str, size: f64) {
    w.begin_block(name, p(0.0, 0.0));
    w.line(p(0.0, 0.0), p(size, 0.0));
    w.line(p(size, 0.0), p(size, size));
    w.line(p(size, size), p(0.0, size));
    w.line(p(0.0, size), p(0.0, 0.0));
    w.end_block();
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

// ---------- ELLIPSE ----------

#[test]
fn ellipse_full_circle_length() {
    let mut w = DxfWriter::mm();
    w.ellipse(p(3.0, 4.0), p(10.0, 0.0), 1.0, 0.0, 2.0 * PI);
    let r = audit_opt(&w.text(), &curves_on());
    assert_eq!(r.dwg.segments.len(), 1);
    assert_near(r.cut_length, 2.0 * PI * 10.0, 1e-6);
    assert_eq!(r.closed, 1);
    assert!(r.findings.is_empty());
    assert_near(r.bbox.xmin, -7.0, 1e-6); // bounding box from the flattened points
    assert_near(r.bbox.ymax, 14.0, 1e-6);
    assert_eq!(r.dwg.segments[0].pts.len(), 65); // 64 intervals per full turn
}

#[test]
fn ellipse_ratio_half_ramanujan() {
    let mut w = DxfWriter::mm();
    w.ellipse(p(0.0, 0.0), p(0.0, 10.0), 0.5, 0.0, 2.0 * PI); // major axis on Y
    let a = 10.0;
    let b = 5.0;
    let h = (a - b) * (a - b) / ((a + b) * (a + b));
    let ramanujan = PI * (a + b) * (1.0 + 3.0 * h / (10.0 + (4.0 - 3.0 * h).sqrt()));
    let r = audit_opt(&w.text(), &curves_on());
    assert_near(r.cut_length, ramanujan, 1e-4);
    assert_near(r.bbox.ymax, 10.0, 1e-6);
    assert_near(r.bbox.xmax, 5.0, 1e-6);
}

#[test]
fn ellipse_half_closes_with_line() {
    let mut w = DxfWriter::mm();
    w.ellipse(p(0.0, 0.0), p(10.0, 0.0), 0.5, 0.0, PI);
    w.line(p(-10.0, 0.0), p(10.0, 0.0));
    let r = audit_opt(&w.text(), &curves_on());
    assert_eq!(count_rule(&r, "GEO001"), 0);
    assert_eq!(r.closed, 1);
    assert!(r.findings.is_empty());
    assert_near(r.bbox.ymax, 5.0, 1e-6);
    assert_near(r.outer_area, 25.0 * PI, 0.5); // half of pi a b, less the flattening loss
    let mut m = DxfWriter::mm(); // extrusion (0,0,-1) puts the minor axis on the other side
    m.extrusion(0.0, 0.0, -1.0);
    m.ellipse(p(0.0, 0.0), p(10.0, 0.0), 0.5, 0.0, PI);
    let rm = audit_opt(&m.text(), &curves_on());
    assert_near(rm.bbox.ymin, -5.0, 1e-6);
    assert_near(rm.bbox.xmax, 10.0, 1e-6);
}

#[test]
fn ellipse_geo006_without_flag() {
    let mut w = DxfWriter::mm();
    w.ellipse(p(0.0, 0.0), p(10.0, 0.0), 0.5, 0.0, 2.0 * PI);
    let off = audit_text(&w.text());
    assert_eq!(count_rule(&off, "GEO006"), 1);
    assert_eq!(message_of(&off, "GEO006"), "ELLIPSE is not measured; cut length is too low");
    assert!(off.dwg.segments.is_empty());
    assert_eq!(count_rule(&audit_opt(&w.text(), &curves_on()), "GEO006"), 0);
}

#[test]
fn ellipse_json_cut_length() {
    let mut w = DxfWriter::mm();
    w.ellipse(p(0.0, 0.0), p(10.0, 0.0), 1.0, 0.0, 2.0 * PI);
    let path = save_text("t_ellipse.dxf", &w.text());
    let (code, text, _err) = run_cli(&["check", "--measure-curves", "--format", "json", &path]);
    assert_eq!(code, 0);
    assert!(text.contains("\"cut_length\":62.8319"));
    let (code, text, _err) = run_cli(&["check", "--format", "json", &path]);
    assert_eq!(code, 1); // not measured: no closed contour
    assert!(text.contains("\"cut_length\":0.0000"));
    let (code, text, _err) = run_cli(&["stats", "--measure-curves", &path]);
    assert_eq!(code, 0);
    assert!(text.contains("cut_length  62.8319"));
}

// ---------- SPLINE ----------

#[test]
fn spline_degree1_polygon() {
    let mut w = DxfWriter::mm();
    let ctrl = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0), p(0.0, 20.0)];
    w.spline(1, &[0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0], &ctrl, &[]);
    let r = audit_opt(&w.text(), &curves_on());
    assert_eq!(r.dwg.segments.len(), 1);
    assert_near(r.cut_length, 40.0, 1e-6);
    assert_eq!(count_rule(&r, "GEO006"), 0);
    assert_eq!(r.dwg.segments[0].pts.len(), 81); // 16 steps per control point
}

#[test]
fn spline_quadratic_bezier_length() {
    let mut w = DxfWriter::mm();
    w.spline(2, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0], &[p(0.0, 0.0), p(5.0, 2.0), p(10.0, 0.0)], &[]);
    let r = audit_opt(&w.text(), &curves_on());
    assert_near(r.cut_length, bezier2_length(p(0.0, 0.0), p(5.0, 2.0), p(10.0, 0.0)), 1e-3);
    // Rational form: a quarter circle of radius 10 from weights 1, sqrt(2)/2, 1.
    let mut q = DxfWriter::mm();
    let weights = [1.0, 2.0f64.sqrt() / 2.0, 1.0];
    q.spline(2, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0], &[p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)], &weights);
    let rq = audit_opt(&q.text(), &curves_on());
    assert_eq!(rq.dwg.segments.len(), 1);
    for pt in &rq.dwg.segments[0].pts {
        assert_near(pt.x.hypot(pt.y), 10.0, 1e-6);
    }
}

#[test]
fn spline_clamped_ends() {
    let mut w = DxfWriter::mm();
    let ctrl = [p(0.0, 0.0), p(10.0, 5.0), p(20.0, -5.0), p(30.0, 5.0), p(40.0, 0.0)];
    w.spline(3, &[0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 2.0, 2.0, 2.0], &ctrl, &[]);
    let r = audit_opt(&w.text(), &curves_on());
    assert_eq!(r.dwg.segments.len(), 1);
    let s = &r.dwg.segments[0];
    assert_near(s.p0.x, 0.0, EPS);
    assert_near(s.p0.y, 0.0, EPS);
    assert_near(s.p1.x, 40.0, EPS);
    assert_near(s.p1.y, 0.0, EPS);
    assert_eq!(count_rule(&r, "GEO001"), 2); // an open curve has two open ends
}

#[test]
fn spline_fit_points_keep_geo006() {
    let fit = "0\nSECTION\n2\nENTITIES\n0\nSPLINE\n5\n1A\n8\nCUT\n70\n8\n71\n3\n72\n0\n73\n0\n74\n2\n\
               11\n0.0\n21\n0.0\n31\n0.0\n11\n10.0\n21\n5.0\n31\n0.0\n0\nENDSEC\n0\nEOF\n";
    let r = audit_opt(fit, &curves_on());
    assert_eq!(count_rule(&r, "GEO006"), 1);
    assert!(message_of(&r, "GEO006").contains("fit-point spline is not measured"));
    assert!(r.dwg.segments.is_empty());
}

#[test]
fn spline_bad_data_extras() {
    let r = audit_opt(&sample("extras"), &curves_on());
    assert_eq!(count_rule(&r, "GEO006"), 1);
    assert!(message_of(&r, "GEO006").contains("bad spline data"));
    let mut w = DxfWriter::mm(); // 4 knots, but 3 control points of degree 2 need 6
    w.spline(2, &[0.0, 0.0, 1.0, 1.0], &[p(0.0, 0.0), p(5.0, 5.0), p(10.0, 0.0)], &[]);
    let b = audit_opt(&w.text(), &curves_on());
    assert!(message_of(&b, "GEO006").contains("bad spline data"));
    assert!(b.dwg.segments.is_empty());
}

// ---------- Blocks ----------

#[test]
fn block_inserted_square_closes() {
    let mut w = DxfWriter::mm();
    square_block(&mut w, "SQ", 10.0);
    w.insert("SQ", p(5.0, 5.0), 1.0, 1.0, 0.0);
    let r = audit_opt(&w.text(), &blocks_on());
    assert_eq!(r.closed, 1);
    assert!(r.findings.is_empty());
    assert_near(r.bbox.xmin, 5.0, EPS);
    assert_near(r.bbox.xmax, 15.0, EPS);
    assert_eq!(r.dwg.entities.len(), 1);
    assert_eq!(r.dwg.entities[0].handle, "1E"); // the INSERT handle
    for s in &r.dwg.segments {
        assert_eq!(s.entity, 1);
    }
    let off = audit_text(&w.text());
    assert_eq!(count_rule(&off, "GEO007"), 1);
    assert_eq!(count_rule(&off, "GEO008"), 1);
}

#[test]
fn block_rotation_90() {
    let mut w = DxfWriter::mm();
    w.begin_block("L", p(1.0, 0.0));
    w.line(p(1.0, 0.0), p(11.0, 0.0));
    w.arc(p(1.0, 0.0), 2.0, 0.0, 90.0);
    w.end_block();
    w.insert("L", p(5.0, 5.0), 1.0, 1.0, 90.0);
    let r = audit_opt(&w.text(), &blocks_on());
    assert_eq!(r.dwg.segments.len(), 2);
    let ln = &r.dwg.segments[0];
    let arc = &r.dwg.segments[1];
    assert_near(ln.p0.x, 5.0, EPS);
    assert_near(ln.p0.y, 5.0, EPS);
    assert_near(ln.p1.x, 5.0, EPS);
    assert_near(ln.p1.y, 15.0, EPS);
    assert_near(arc.center.x, 5.0, EPS);
    assert_near(arc.center.y, 5.0, EPS);
    assert_near(arc.p0.x, 5.0, EPS);
    assert_near(arc.p0.y, 7.0, EPS);
    assert_near(arc.p1.x, 3.0, EPS);
    assert_near(arc.p1.y, 5.0, EPS);
    assert_near(arc.sweep, PI / 2.0, EPS);
}

#[test]
fn block_scale_doubles_cut_length() {
    let mut one = DxfWriter::mm();
    let mut two = DxfWriter::mm();
    for w in [&mut one, &mut two] {
        w.begin_block("P", p(0.0, 0.0));
        w.lwpoly(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)], &[], true);
        w.circle(p(5.0, 5.0), 2.0);
        w.end_block();
    }
    one.insert("P", p(0.0, 0.0), 1.0, 1.0, 0.0);
    two.insert("P", p(0.0, 0.0), 2.0, 2.0, 0.0);
    let r1 = audit_opt(&one.text(), &blocks_on());
    let r2 = audit_opt(&two.text(), &blocks_on());
    assert_near(r1.cut_length, 40.0 + 4.0 * PI, 1e-9);
    assert_near(r2.cut_length, 2.0 * r1.cut_length, 1e-9);
    assert_eq!(r2.closed, 2);
    assert_near(r2.outer_area, 400.0, 1e-9);
}

#[test]
fn block_depth_nine_blk001() {
    let mut deep = DxfWriter::mm(); // B1 inserts B2 ... B8 inserts B9: nine INSERT levels
    for i in 1..=8 {
        deep.begin_block(&format!("B{}", i), p(0.0, 0.0));
        deep.insert(&format!("B{}", i + 1), p(0.0, 0.0), 1.0, 1.0, 0.0);
        deep.end_block();
    }
    square_block(&mut deep, "B9", 10.0);
    deep.insert("B1", p(0.0, 0.0), 1.0, 1.0, 0.0);
    let r = audit_opt(&deep.text(), &blocks_on());
    assert_eq!(count_rule(&r, "BLK001"), 1);
    assert!(r.dwg.segments.is_empty());

    let mut ok = DxfWriter::mm(); // eight INSERT levels are expanded
    for i in 1..=7 {
        ok.begin_block(&format!("B{}", i), p(0.0, 0.0));
        ok.insert(&format!("B{}", i + 1), p(1.0, 0.0), 1.0, 1.0, 0.0);
        ok.end_block();
    }
    square_block(&mut ok, "B8", 10.0);
    ok.insert("B1", p(0.0, 0.0), 1.0, 1.0, 0.0);
    let r8 = audit_opt(&ok.text(), &blocks_on());
    assert_eq!(count_rule(&r8, "BLK001"), 0);
    assert_eq!(r8.closed, 1);
    assert_near(r8.bbox.xmin, 7.0, EPS); // seven nested offsets of 1

    let mut selfref = DxfWriter::mm(); // a block that inserts itself stops at depth 8
    selfref.begin_block("SELF", p(0.0, 0.0));
    selfref.line(p(0.0, 0.0), p(1.0, 0.0));
    selfref.insert("SELF", p(0.0, 0.0), 1.0, 1.0, 0.0);
    selfref.end_block();
    selfref.insert("SELF", p(0.0, 0.0), 1.0, 1.0, 0.0);
    let rs = audit_opt(&selfref.text(), &blocks_on());
    assert_eq!(count_rule(&rs, "BLK001"), 1);
    assert_eq!(rs.dwg.segments.len(), 8);
}

#[test]
fn block_missing_blk003() {
    let mut w = DxfWriter::mm();
    w.insert("NOPE", p(3.0, 4.0), 1.0, 1.0, 0.0);
    let r = audit_opt(&w.text(), &blocks_on());
    assert_eq!(count_rule(&r, "BLK003"), 1);
    assert!(message_of(&r, "BLK003").contains("NOPE"));
    assert_eq!(count_rule(&r, "GEO007"), 0);
    assert_eq!(count_errors(&r), 2); // BLK003 and GEO008
}

#[test]
fn block_nonuniform_circle_blk002() {
    let mut w = DxfWriter::mm();
    w.begin_block("C", p(0.0, 0.0));
    w.circle(p(0.0, 0.0), 5.0);
    w.arc(p(0.0, 0.0), 5.0, 0.0, 90.0);
    w.line(p(0.0, 0.0), p(10.0, 0.0));
    w.end_block();
    w.insert("C", p(0.0, 0.0), 2.0, 1.0, 0.0);
    let r = audit_opt(&w.text(), &blocks_on());
    assert_eq!(count_rule(&r, "BLK002"), 2); // the circle and the arc
    assert!(r.dwg.circles.is_empty());
    assert_eq!(r.dwg.segments.len(), 1);
    assert_near(r.cut_length, 20.0, 1e-9); // the line still scales

    let mut m = DxfWriter::mm(); // a mirror (-1, 1) keeps circles round
    m.begin_block("C", p(0.0, 0.0));
    m.circle(p(3.0, 0.0), 5.0);
    m.end_block();
    m.insert("C", p(0.0, 0.0), -1.0, 1.0, 0.0);
    let rm = audit_opt(&m.text(), &blocks_on());
    assert_eq!(count_rule(&rm, "BLK002"), 0);
    assert_eq!(rm.dwg.circles.len(), 1);
    assert_near(rm.dwg.circles[0].center.x, -3.0, EPS);

    let path = save_text("t_blk002.dxf", &w.text());
    // GEO001 and GEO008 stay.
    assert_eq!(run_cli(&["check", "--expand-blocks", "--disable", "BLK002", &path]).0, 1);
    assert_eq!(run_cli(&["check", "--disable", "BLK004", &path]).0, 2);
}

// ---------- Layers ----------

#[test]
fn layer_left_out_lay001() {
    let o = Options {
        ignore_layers: strings(&["DIM", "NOTES"]),
        ..Options::default()
    };
    let r = audit_opt(&sample("layers"), &o);
    assert_eq!(rules_of(&r), strings(&["LAY001", "LAY001"]));
    assert_eq!(r.contours, 1);
    assert_eq!(r.closed, 1);
    assert_near(r.cut_length, 320.0, 1e-9);
    assert_near(r.bbox.ymin, 0.0, 1e-9); // the DIM line at y = -10 is not in the box
    let only = Options {
        layers: strings(&["CUT"]),
        ..Options::default()
    };
    assert_eq!(rules_of(&audit_opt(&sample("layers"), &only)), strings(&["LAY001", "LAY001"]));
}

#[test]
fn layer_count_in_message() {
    let mut w = DxfWriter::mm();
    w.lwpoly(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)], &[], true);
    w.layer("DIM");
    w.line(p(0.0, -5.0), p(10.0, -5.0));
    w.line(p(0.0, -6.0), p(10.0, -6.0));
    w.other("TEXT", p(0.0, -7.0));
    let o = Options {
        layers: strings(&["cut"]), // names compare without case
        ..Options::default()
    };
    let r = audit_opt(&w.text(), &o);
    assert_eq!(count_rule(&r, "LAY001"), 1);
    assert_eq!(message_of(&r, "LAY001"), "layer DIM: 3 entity(s) left out");
    assert_eq!(r.closed, 1);
    assert_eq!(r.findings.len(), 1);
}

#[test]
fn layer_ignore_wins() {
    let o = Options {
        layers: strings(&["CUT"]),
        ignore_layers: strings(&["cut"]),
        ..Options::default()
    };
    let r = audit_opt(&rect_lines(100.0), &o);
    assert_eq!(count_rule(&r, "LAY001"), 1);
    assert_eq!(message_of(&r, "LAY001"), "layer CUT: 4 entity(s) left out");
    assert_eq!(count_rule(&r, "GEO008"), 1);
    assert!(r.dwg.segments.is_empty());
}

#[test]
fn layer_no_flag_unchanged() {
    assert_eq!(rules_of(&audit_sample("layers")), strings(&["GEO001", "GEO001", "GEO007"]));
    let path = write_sample("layers", "layers");
    assert_eq!(run_cli(&["check", &path]).0, 1);
    let (code, text, _err) = run_cli(&["check", "--ignore-layers", "DIM,NOTES", &path]);
    assert_eq!(code, 0);
    assert!(text.contains("_layers.dxf: LAY001 warning: layer DIM: 1 entity(s) left out\n"));
    assert!(text.ends_with("1 file(s), 0 error(s), 2 warning(s)\n"));
}

// ---------- Extra samples ----------

#[test]
fn extra_samples_expected() {
    assert_eq!(EXTRA_SAMPLE_NAMES.to_vec(), vec!["curves", "blocks", "layers"]);
    assert_eq!(rules_of(&audit_sample("curves")), strings(&["GEO006", "GEO006", "GEO006", "GEO008"]));
    let c = audit_opt(&sample("curves"), &curves_on());
    assert!(c.findings.is_empty());
    assert_eq!(c.closed, 2);
    assert_near(c.cut_length, 309.9117, 1e-3);
    assert_eq!(rules_of(&audit_sample("blocks")), strings(&["GEO007", "GEO007", "GEO008"]));
    let b = audit_opt(&sample("blocks"), &blocks_on());
    assert!(b.findings.is_empty());
    assert_eq!(b.closed, 6);
    assert_near(b.cut_length, 640.0 + 40.0 * PI, 1e-6);
    assert_eq!(fmt(b.bbox.width()), "190.0000");
    assert_eq!(fmt(b.bbox.height()), "100.0000");
}
