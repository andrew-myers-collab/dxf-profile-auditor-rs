//! A small ASCII DXF writer and the built-in synthetic sample files.
//! All samples use layer CUT and handles 1A, 1B, ... The geometry is synthetic.

use std::f64::consts::PI;

use crate::geom::Vec2;

/// Format like C `printf("%.12g")`: 12 significant digits, no trailing zeros.
pub fn fmt_g12(v: f64) -> String {
    if v.is_nan() {
        return "nan".to_string();
    }
    if v.is_infinite() {
        return if v < 0.0 { "-inf".to_string() } else { "inf".to_string() };
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0".to_string() } else { "0".to_string() };
    }
    let sci = format!("{:.11e}", v);
    let epos = match sci.find('e') {
        Some(p) => p,
        None => return sci,
    };
    let exp: i32 = sci[epos + 1..].parse().unwrap_or(0);
    if exp < -4 || exp >= 12 {
        let mantissa = strip_zeros(&sci[..epos]);
        let sign = if exp < 0 { "-" } else { "+" };
        format!("{}e{}{:02}", mantissa, sign, exp.abs())
    } else {
        let prec = (11 - exp) as usize;
        strip_zeros(&format!("{:.*}", prec, v))
    }
}

fn strip_zeros(s: &str) -> String {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s.to_string()
    }
}

/// Writes simple ASCII DXF text: HEADER, optional BLOCKS, and ENTITIES.
pub struct DxfWriter {
    body: String,
    blocks: String,
    in_block: bool,
    layer: String,
    /// Negative: no $INSUNITS in the header.
    units: i64,
    next_handle: u32,
    has_ext: bool,
    ext: [f64; 3],
}

impl DxfWriter {
    pub fn new(units: i64) -> DxfWriter {
        DxfWriter {
            body: String::new(),
            blocks: String::new(),
            in_block: false,
            layer: "CUT".to_string(),
            units,
            next_handle: 0x1A,
            has_ext: false,
            ext: [0.0, 0.0, 1.0],
        }
    }

    /// A writer with $INSUNITS = 4 (mm).
    pub fn mm() -> DxfWriter {
        DxfWriter::new(4)
    }

    fn pair(&mut self, code: i32, value: &str) {
        let text = format!("{}\n{}\n", code, value);
        if self.in_block {
            self.blocks.push_str(&text);
        } else {
            self.body.push_str(&text);
        }
    }

    fn num(&mut self, code: i32, v: f64) {
        let s = fmt_g12(v);
        self.pair(code, &s);
    }

    fn begin(&mut self, kind: &str) {
        let handle = format!("{:X}", self.next_handle);
        self.next_handle += 1;
        let layer = self.layer.clone();
        self.pair(0, kind);
        self.pair(5, &handle);
        self.pair(8, &layer);
        if self.has_ext {
            let e = self.ext;
            self.num(210, e[0]);
            self.num(220, e[1]);
            self.num(230, e[2]);
            self.has_ext = false;
        }
    }

    /// Extrusion of the next entity only.
    pub fn extrusion(&mut self, x: f64, y: f64, z: f64) {
        self.ext = [x, y, z];
        self.has_ext = true;
    }

    /// Layer of the next entities (default CUT).
    pub fn layer(&mut self, name: &str) {
        self.layer = name.to_string();
    }

    /// The next entities go into this block.
    pub fn begin_block(&mut self, name: &str, base: Vec2) {
        self.in_block = true;
        self.pair(0, "BLOCK");
        self.pair(8, "0");
        self.pair(2, name);
        self.pair(70, "0");
        self.num(10, base.x);
        self.num(20, base.y);
    }

    pub fn end_block(&mut self) {
        self.pair(0, "ENDBLK");
        self.in_block = false;
    }

    pub fn insert(&mut self, name: &str, at: Vec2, sx: f64, sy: f64, rot_deg: f64) {
        self.begin("INSERT");
        self.pair(2, name);
        self.num(10, at.x);
        self.num(20, at.y);
        self.num(41, sx);
        self.num(42, sy);
        self.num(50, rot_deg);
    }

    pub fn ellipse(&mut self, c: Vec2, major: Vec2, ratio: f64, t0: f64, t1: f64) {
        self.begin("ELLIPSE");
        self.num(10, c.x);
        self.num(20, c.y);
        self.num(11, major.x);
        self.num(21, major.y);
        self.num(40, ratio);
        self.num(41, t0);
        self.num(42, t1);
    }

    pub fn spline(&mut self, degree: i32, knots: &[f64], ctrl: &[Vec2], weights: &[f64]) {
        self.begin("SPLINE");
        // 8 = planar, 4 = rational.
        self.pair(70, if weights.is_empty() { "8" } else { "12" });
        self.pair(71, &degree.to_string());
        self.pair(72, &knots.len().to_string());
        self.pair(73, &ctrl.len().to_string());
        self.pair(74, "0");
        for k in knots {
            self.num(40, *k);
        }
        for i in 0..ctrl.len() {
            self.num(10, ctrl[i].x);
            self.num(20, ctrl[i].y);
            self.num(30, 0.0);
            if i < weights.len() {
                self.num(41, weights[i]);
            }
        }
    }

    pub fn line(&mut self, a: Vec2, b: Vec2) {
        self.begin("LINE");
        self.num(10, a.x);
        self.num(20, a.y);
        self.num(11, b.x);
        self.num(21, b.y);
    }

    pub fn arc(&mut self, c: Vec2, r: f64, start_deg: f64, end_deg: f64) {
        self.begin("ARC");
        self.num(10, c.x);
        self.num(20, c.y);
        self.num(40, r);
        self.num(50, start_deg);
        self.num(51, end_deg);
    }

    pub fn circle(&mut self, c: Vec2, r: f64) {
        self.begin("CIRCLE");
        self.num(10, c.x);
        self.num(20, c.y);
        self.num(40, r);
    }

    pub fn lwpoly(&mut self, pts: &[Vec2], bulges: &[f64], closed: bool) {
        self.begin("LWPOLYLINE");
        self.pair(90, &pts.len().to_string());
        self.pair(70, if closed { "1" } else { "0" });
        for i in 0..pts.len() {
            self.num(10, pts[i].x);
            self.num(20, pts[i].y);
            if i < bulges.len() && bulges[i].abs() > 0.0 {
                self.num(42, bulges[i]);
            }
        }
    }

    /// Old-style POLYLINE with VERTEX records and SEQEND.
    pub fn polyline(&mut self, pts: &[Vec2], bulges: &[f64], closed: bool) {
        self.begin("POLYLINE");
        self.pair(66, "1");
        self.pair(70, if closed { "1" } else { "0" });
        for i in 0..pts.len() {
            self.begin("VERTEX");
            self.num(10, pts[i].x);
            self.num(20, pts[i].y);
            if i < bulges.len() && bulges[i].abs() > 0.0 {
                self.num(42, bulges[i]);
            }
        }
        self.begin("SEQEND");
    }

    /// Any other entity type with only a position (TEXT also gets a text value).
    pub fn other(&mut self, kind: &str, at: Vec2) {
        self.begin(kind);
        self.num(10, at.x);
        self.num(20, at.y);
        if kind == "TEXT" {
            self.pair(1, "DEMO TEXT");
        }
    }

    pub fn text(&self) -> String {
        let mut s = String::from("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n");
        if self.units >= 0 {
            s.push_str(&format!("9\n$INSUNITS\n70\n{}\n", self.units));
        }
        s.push_str("0\nENDSEC\n");
        if !self.blocks.is_empty() {
            s.push_str("0\nSECTION\n2\nBLOCKS\n");
            s.push_str(&self.blocks);
            s.push_str("0\nENDSEC\n");
        }
        s.push_str("0\nSECTION\n2\nENTITIES\n");
        s.push_str(&self.body);
        s.push_str("0\nENDSEC\n0\nEOF\n");
        s
    }
}

/// The 9 demo samples, in demo order.
pub const SAMPLE_NAMES: [&str; 9] = [
    "clean_plate",
    "open_gap",
    "near_miss",
    "duplicates",
    "zero_length",
    "branch",
    "extras",
    "mirrored_arc",
    "not_dxf",
];

/// Samples added after version 1.0.0 of the original (written by `demo DIR --extended`).
pub const EXTRA_SAMPLE_NAMES: [&str; 3] = ["curves", "blocks", "layers"];

fn p(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

fn rect(w: &mut DxfWriter) {
    w.line(p(0.0, 0.0), p(100.0, 0.0));
    w.line(p(100.0, 0.0), p(100.0, 60.0));
    w.line(p(100.0, 60.0), p(0.0, 60.0));
    w.line(p(0.0, 60.0), p(0.0, 0.0));
}

/// DXF text of a named sample, or None for an unknown name.
pub fn sample_dxf(name: &str) -> Option<String> {
    let mut w = DxfWriter::new(if name == "extras" { -1 } else { 4 });
    match name {
        "clean_plate" => {
            let b = (PI / 8.0).tan(); // 90 degree corner arc
            let pts = [
                p(5.0, 0.0),
                p(95.0, 0.0),
                p(100.0, 5.0),
                p(100.0, 55.0),
                p(95.0, 60.0),
                p(5.0, 60.0),
                p(0.0, 55.0),
                p(0.0, 5.0),
            ];
            w.lwpoly(&pts, &[0.0, b, 0.0, b, 0.0, b, 0.0, b], true);
            w.circle(p(20.0, 30.0), 4.0);
            w.circle(p(80.0, 30.0), 4.0);
        }
        "open_gap" | "near_miss" => {
            let gap_x = if name == "open_gap" { 99.5 } else { 99.995 };
            w.line(p(0.0, 60.0), p(0.0, 0.0));
            w.line(p(0.0, 0.0), p(gap_x, 0.0));
            w.line(p(100.0, 0.0), p(100.0, 60.0));
            w.line(p(100.0, 60.0), p(0.0, 60.0));
        }
        "duplicates" => {
            rect(&mut w);
            w.line(p(0.0, 0.0), p(100.0, 0.0)); // same line twice
            w.line(p(0.0, 60.0), p(100.0, 60.0)); // reversed copy
        }
        "zero_length" => {
            rect(&mut w);
            w.line(p(50.0, 30.0), p(50.0, 30.0));
            w.arc(p(20.0, 20.0), 0.0, 0.0, 90.0);
        }
        "branch" => {
            w.line(p(0.0, 0.0), p(50.0, 0.0));
            w.line(p(50.0, 0.0), p(100.0, 0.0));
            w.line(p(100.0, 0.0), p(100.0, 60.0));
            w.line(p(100.0, 60.0), p(50.0, 60.0));
            w.line(p(50.0, 60.0), p(0.0, 60.0));
            w.line(p(0.0, 60.0), p(0.0, 0.0));
            w.line(p(50.0, 0.0), p(50.0, 60.0)); // T-joints at both ends
            w.circle(p(25.0, 30.0), 4.0);
        }
        "extras" => {
            let pts = [p(0.0, 0.0), p(100.0, 0.0), p(100.0, 60.0), p(0.0, 60.0)];
            w.lwpoly(&pts, &[], true);
            w.other("SPLINE", p(10.0, 10.0));
            w.other("TEXT", p(10.0, 50.0));
            w.extrusion(1.0, 0.0, 0.0);
            w.line(p(20.0, 20.0), p(40.0, 20.0));
        }
        "mirrored_arc" => {
            // In the OCS the arc is at x = -20; after the mirror it closes the quarter disk.
            w.line(p(20.0, 0.0), p(30.0, 0.0));
            w.line(p(20.0, 0.0), p(20.0, 10.0));
            w.extrusion(0.0, 0.0, -1.0);
            w.arc(p(-20.0, 0.0), 10.0, 90.0, 180.0);
        }
        "curves" => {
            // Half ellipse on top, cubic spline below, full ellipse as a hole. Needs --measure-curves.
            w.ellipse(p(50.0, 0.0), p(50.0, 0.0), 0.6, 0.0, PI);
            let ctrl = [p(0.0, 0.0), p(25.0, -30.0), p(75.0, -30.0), p(100.0, 0.0)];
            w.spline(3, &[0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], &ctrl, &[]);
            w.ellipse(p(50.0, 5.0), p(15.0, 0.0), 0.4, 0.0, 2.0 * PI);
        }
        "blocks" => {
            // A plate block with two nested hole inserts, placed twice. Needs --expand-blocks.
            w.begin_block("HOLE", p(0.0, 0.0));
            w.circle(p(0.0, 0.0), 4.0);
            w.end_block();
            w.begin_block("PLATE", p(0.0, 0.0));
            rect(&mut w);
            w.insert("HOLE", p(20.0, 30.0), 1.0, 1.0, 0.0);
            w.insert("HOLE", p(80.0, 30.0), 1.5, 1.5, 0.0);
            w.end_block();
            w.insert("PLATE", p(10.0, 10.0), 1.0, 1.0, 0.0);
            w.insert("PLATE", p(200.0, 10.0), 1.0, 1.0, 90.0);
        }
        "layers" => {
            // A plate on CUT, a dimension line on DIM, and a note on NOTES. Use --ignore-layers DIM,NOTES.
            rect(&mut w);
            w.layer("DIM");
            w.line(p(0.0, -10.0), p(100.0, -10.0));
            w.layer("NOTES");
            w.other("TEXT", p(10.0, 50.0));
        }
        "not_dxf" => {
            return Some("This is a plain text file, not a DXF drawing.\nDEMO-1001\n".to_string());
        }
        _ => return None,
    }
    Some(w.text())
}
