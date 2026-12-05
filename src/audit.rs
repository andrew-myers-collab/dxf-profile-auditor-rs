//! Apply the rules and compute the metrics for one file.

use std::f64::consts::PI;

use crate::geom::{build_graph, contour_area, dist, same_geometry, BBox, Vec2};
use crate::parse::{finding, parse_dxf, Drawing, Finding, Options};
use crate::report::fmt;

/// Rules of version 1.0.0 of the original.
pub const RULE_IDS: [&str; 10] = [
    "GEO001", "GEO002", "GEO003", "GEO004", "GEO005", "GEO006", "GEO007", "GEO008", "GEO009", "UNIT001",
];

/// Rules added after version 1.0.0 of the original (blocks and layers).
pub const EXTRA_RULE_IDS: [&str; 4] = ["BLK001", "BLK002", "BLK003", "LAY001"];

pub fn known_rule(id: &str) -> bool {
    RULE_IDS.iter().any(|r| *r == id) || EXTRA_RULE_IDS.iter().any(|r| *r == id)
}

/// The result for one file: metrics, findings, and the parsed drawing.
#[derive(Clone, Debug)]
pub struct Report {
    pub file: String,
    pub ok: bool,
    pub units: String,
    pub bbox: BBox,
    pub cut_length: f64,
    pub outer_area: f64,
    pub contours: usize,
    pub closed: usize,
    pub open: usize,
    pub findings: Vec<Finding>,
    pub dwg: Drawing,
    pub open_ends: Vec<Vec2>,
}

impl Report {
    pub fn new(file: &str) -> Report {
        Report {
            file: file.to_string(),
            ok: true,
            units: String::new(),
            bbox: BBox::new(),
            cut_length: 0.0,
            outer_area: 0.0,
            contours: 0,
            closed: 0,
            open: 0,
            findings: Vec::new(),
            dwg: Drawing::new(),
            open_ends: Vec::new(),
        }
    }
}

fn units_name(u: i64) -> String {
    if u == 4 {
        "mm".to_string()
    } else if u == 1 {
        "inch".to_string()
    } else if u <= 0 {
        "unitless".to_string()
    } else {
        format!("code {}", u)
    }
}

fn pt(p: Vec2) -> String {
    format!("({}, {})", fmt(p.x), fmt(p.y))
}

struct OpenEnd {
    p: Vec2,
    entity: usize,
}

/// The rules that need the whole drawing, and the metrics.
fn analyze(d: &Drawing, tol: f64, r: &mut Report) {
    let segs = &d.segments;
    r.units = units_name(d.units);
    if d.units < 0 {
        r.findings.push(finding(
            "UNIT001",
            false,
            0,
            "$INSUNITS is missing; units are unknown".to_string(),
            Vec2::default(),
        ));
    } else if d.units == 0 {
        r.findings.push(finding(
            "UNIT001",
            false,
            0,
            "$INSUNITS is 0 (unitless)".to_string(),
            Vec2::default(),
        ));
    }

    // GEO002: a later copy is reported and left out of the contours.
    let mut used: Vec<bool> = vec![true; segs.len()];
    for i in 0..segs.len() {
        for j in 0..i {
            if used[j] && same_geometry(&segs[i], &segs[j], tol) {
                used[i] = false;
                let msg = format!("duplicate of entity #{}", segs[j].entity);
                r.findings.push(finding("GEO002", true, segs[i].entity, msg, segs[i].p0));
                break;
            }
        }
    }
    let circles = &d.circles;
    let mut circle_used: Vec<bool> = vec![true; circles.len()];
    for i in 0..circles.len() {
        for j in 0..i {
            let a = &circles[i];
            let b = &circles[j];
            if circle_used[j] && dist(a.center, b.center) <= tol && (a.radius - b.radius).abs() <= tol {
                circle_used[i] = false;
                let msg = format!("duplicate of entity #{}", b.entity);
                r.findings.push(finding("GEO002", true, a.entity, msg, a.center));
                break;
            }
        }
    }

    // Metrics. Cut length counts every measured entity, duplicates too.
    for s in segs {
        r.cut_length += s.length();
        r.bbox.add_segment(s);
    }
    for c in circles {
        r.cut_length += 2.0 * PI * c.radius;
        r.bbox.add_point(Vec2::new(c.center.x - c.radius, c.center.y - c.radius));
        r.bbox.add_point(Vec2::new(c.center.x + c.radius, c.center.y + c.radius));
    }

    let g = build_graph(segs, &used, tol);
    for c in &g.contours {
        r.contours += 1;
        if c.closed {
            r.closed += 1;
            let area = contour_area(&g, segs, c).abs();
            if r.outer_area < area {
                r.outer_area = area;
            }
        }
    }
    for i in 0..circles.len() {
        if !circle_used[i] {
            continue;
        }
        r.contours += 1;
        r.closed += 1;
        let area = PI * circles[i].radius * circles[i].radius;
        if r.outer_area < area {
            r.outer_area = area;
        }
    }
    r.open = r.contours - r.closed;

    // GEO001: one finding per node of degree 1.
    let mut ends: Vec<OpenEnd> = Vec::new();
    for s in 0..segs.len() {
        for e in 0..2 {
            let n = match g.end_node[s * 2 + e] {
                Some(n) => n,
                None => continue,
            };
            if g.node_ends[n].len() != 1 {
                continue;
            }
            let p = g.node_pos[n];
            ends.push(OpenEnd {
                p,
                entity: segs[s].entity,
            });
            r.open_ends.push(p);
            let msg = format!("open contour end at {}", pt(p));
            r.findings.push(finding("GEO001", true, segs[s].entity, msg, p));
        }
    }

    // GEO004: two open ends closer than 10 * tol but farther than tol.
    for i in 0..ends.len() {
        for j in (i + 1)..ends.len() {
            let gap = dist(ends[i].p, ends[j].p);
            if gap > tol && gap < 10.0 * tol {
                let msg = format!(
                    "near miss: open ends {} and {} are {} apart (entity #{})",
                    pt(ends[i].p),
                    pt(ends[j].p),
                    fmt(gap),
                    ends[j].entity
                );
                r.findings.push(finding("GEO004", false, ends[i].entity, msg, ends[i].p));
            }
        }
    }

    // GEO005: three or more entity ends meet at one node.
    for n in 0..g.node_ends.len() {
        let deg = g.node_ends[n].len();
        if deg >= 3 {
            let msg = format!("branch: {} entity ends meet at {}", deg, pt(g.node_pos[n]));
            let ent = segs[g.node_ends[n][0] / 2].entity;
            r.findings.push(finding("GEO005", true, ent, msg, g.node_pos[n]));
        }
    }

    if r.closed == 0 {
        r.findings.push(finding(
            "GEO008",
            true,
            0,
            "no closed contour in file".to_string(),
            Vec2::default(),
        ));
    }
}

/// Audit DXF text. `file` is the name used in the report.
pub fn audit(file: &str, text: &str, opt: &Options) -> Report {
    let dwg = parse_dxf(text, opt);
    let mut r = Report::new(file);
    r.ok = dwg.ok;
    r.findings = dwg.findings.clone();
    if r.ok {
        analyze(&dwg, opt.tol, &mut r);
    }
    r.dwg = dwg;
    r.findings.retain(|f| !opt.disabled.iter().any(|id| *id == f.rule));
    // Stable sort: findings of one rule keep their order.
    r.findings.sort_by(|a, b| a.rule.cmp(&b.rule));
    r
}

/// Read and audit one file. A file that cannot be read gives DXF001 "cannot read file".
pub fn audit_file(path: &str, opt: &Options) -> Report {
    match std::fs::read(path) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes).to_string();
            audit(path, &text, opt)
        }
        Err(_) => {
            let mut r = Report::new(path);
            r.ok = false;
            r.findings.push(finding(
                "DXF001",
                true,
                0,
                "cannot read file".to_string(),
                Vec2::default(),
            ));
            r
        }
    }
}

pub fn count_errors(r: &Report) -> usize {
    r.findings.iter().filter(|f| f.error).count()
}

pub fn count_warnings(r: &Report) -> usize {
    r.findings.len() - count_errors(r)
}
