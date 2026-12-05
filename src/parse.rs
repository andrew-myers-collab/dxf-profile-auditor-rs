//! Read ASCII DXF text into segments, circles, and the findings found while reading.

use std::collections::HashMap;
use std::f64::consts::PI;

use crate::geom::{make_arc, make_bulge, make_ellipse, make_spline, Circle, Kind, Segment, Vec2};
use crate::report::fmt;

const DIR_TOL: f64 = 1e-6; // tolerance for unit extrusion vectors
const BULGE_TOL: f64 = 1e-9; // a smaller bulge is a straight line
const MAX_DEPTH: usize = 8; // deepest INSERT nesting that is expanded
const MAX_EXPANDED: i64 = 100000; // most block entities expanded in one file

/// Settings for one audit.
#[derive(Clone, Debug)]
pub struct Options {
    pub tol: f64,
    pub disabled: Vec<String>,
    /// --measure-curves: measure ELLIPSE and SPLINE.
    pub measure_curves: bool,
    /// --expand-blocks: expand INSERT from the BLOCKS section.
    pub expand_blocks: bool,
    /// --layers: only these layers form contours.
    pub layers: Vec<String>,
    /// --ignore-layers: leave these layers out (wins over `layers`).
    pub ignore_layers: Vec<String>,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            tol: 0.001,
            disabled: Vec::new(),
            measure_curves: false,
            expand_blocks: false,
            layers: Vec::new(),
            ignore_layers: Vec::new(),
        }
    }
}

/// One record of the ENTITIES section, as named in the file.
#[derive(Clone, Debug)]
pub struct Entity {
    pub kind: String,
    pub handle: String,
    pub layer: String,
}

/// One rule finding. Entity 0 = a finding for the whole file.
#[derive(Clone, Debug)]
pub struct Finding {
    pub rule: String,
    pub error: bool,
    pub entity: usize,
    pub message: String,
    pub x: f64,
    pub y: f64,
}

pub fn finding(rule: &str, error: bool, entity: usize, message: String, at: Vec2) -> Finding {
    Finding {
        rule: rule.to_string(),
        error,
        entity,
        message,
        x: at.x,
        y: at.y,
    }
}

/// Parse result: measured geometry plus the findings found while reading.
#[derive(Clone, Debug)]
pub struct Drawing {
    /// False: not an ASCII DXF file.
    pub ok: bool,
    /// -1: $INSUNITS is missing.
    pub units: i64,
    pub entities: Vec<Entity>,
    pub segments: Vec<Segment>,
    pub circles: Vec<Circle>,
    pub findings: Vec<Finding>,
}

impl Drawing {
    pub fn new() -> Drawing {
        Drawing {
            ok: true,
            units: -1,
            entities: Vec::new(),
            segments: Vec::new(),
            circles: Vec::new(),
            findings: Vec::new(),
        }
    }
}

impl Default for Drawing {
    fn default() -> Drawing {
        Drawing::new()
    }
}

/// A group-code record: type name plus its (code, value) pairs.
#[derive(Clone, Debug)]
struct Rec {
    kind: String,
    g: Vec<(i32, String)>,
}

#[derive(Clone, Copy, Debug)]
struct Vertex {
    p: Vec2,
    bulge: f64,
}

#[derive(Clone, Debug)]
struct Block {
    base: Vec2,
    recs: Vec<Rec>,
}

/// Affine map p' = (a x + b y + tx, c x + d y + ty). `identity` marks "no map at all".
#[derive(Clone, Copy, Debug)]
struct Xform {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    tx: f64,
    ty: f64,
    identity: bool,
}

impl Xform {
    fn ident() -> Xform {
        Xform {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            tx: 0.0,
            ty: 0.0,
            identity: true,
        }
    }

    fn apply(&self, p: Vec2) -> Vec2 {
        Vec2::new(
            self.a * p.x + self.b * p.y + self.tx,
            self.c * p.x + self.d * p.y + self.ty,
        )
    }

    fn linear(&self, p: Vec2) -> Vec2 {
        Vec2::new(self.a * p.x + self.b * p.y, self.c * p.x + self.d * p.y)
    }
}

/// The map "outer after inner".
fn compose(o: &Xform, i: &Xform) -> Xform {
    let t = o.apply(Vec2::new(i.tx, i.ty));
    Xform {
        a: o.a * i.a + o.b * i.c,
        b: o.a * i.b + o.b * i.d,
        c: o.c * i.a + o.d * i.c,
        d: o.c * i.b + o.d * i.d,
        tx: t.x,
        ty: t.y,
        identity: o.identity && i.identity,
    }
}

/// Some((scale, mirror)) when the map keeps circles as circles (rotation, uniform scale, mirror).
fn similar(x: &Xform) -> Option<(f64, bool)> {
    let s1 = x.a * x.a + x.c * x.c;
    let s2 = x.b * x.b + x.d * x.d;
    let big = s1.max(s2);
    if !(big > 0.0) {
        return None;
    }
    if (s1 - s2).abs() > 1e-9 * big || (x.a * x.b + x.c * x.d).abs() > 1e-9 * big {
        return None;
    }
    Some((s1.sqrt(), x.a * x.d - x.b * x.c < 0.0))
}

fn is_ws(c: char) -> bool {
    c == ' ' || c == '\t' || c == '\r' || c == '\n'
}

fn upper(s: &str) -> String {
    s.to_ascii_uppercase()
}

/// Whole-string base-10 integer (an optional sign is allowed).
pub fn to_int(s: &str) -> Option<i32> {
    if s.is_empty() {
        return None;
    }
    match s.parse::<i64>() {
        Ok(v) => Some(v as i32),
        Err(_) => None,
    }
}

/// Number from the longest numeric prefix, like C `strtod`; 0 when there is none.
pub fn to_num(s: &str) -> f64 {
    let t = s.trim_start_matches(|c: char| is_ws(c) || c == '\x0b' || c == '\x0c');
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let sign_end = i;
    let mut digits = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        let rest = t[sign_end..].to_ascii_lowercase();
        let negative = sign_end == 1 && b[0] == b'-';
        let v = if rest.starts_with("inf") {
            f64::INFINITY
        } else if rest.starts_with("nan") {
            f64::NAN
        } else {
            return 0.0;
        };
        return if negative { -v } else { v };
    }
    let mut end = i;
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        let exp_start = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp_start {
            end = j;
        }
    }
    t[..end].parse::<f64>().unwrap_or(0.0)
}

/// First value of a group code, or "".
fn rec_str(r: &Rec, code: i32) -> String {
    for (c, v) in &r.g {
        if *c == code {
            return v.clone();
        }
    }
    String::new()
}

/// First value of a group code as a number, or the default.
fn rec_num(r: &Rec, code: i32, default: f64) -> f64 {
    for (c, v) in &r.g {
        if *c == code {
            return to_num(v);
        }
    }
    default
}

fn fail() -> Drawing {
    let mut d = Drawing::new();
    d.ok = false;
    d.findings.push(finding(
        "DXF001",
        true,
        0,
        "not an ASCII DXF file".to_string(),
        Vec2::default(),
    ));
    d
}

/// Read-only inputs of the reader.
struct Ctx {
    opt: Options,
    blocks: HashMap<String, Block>,
}

struct LeftOut {
    key: String,
    name: String,
    count: usize,
}

/// Turns entity records into geometry. Block entities go through the INSERT map.
struct Reader {
    segments: Vec<Segment>,
    circles: Vec<Circle>,
    findings: Vec<Finding>,
    left: Vec<LeftOut>,
    expanded: i64,
    stop: bool,
}

impl Reader {
    fn new() -> Reader {
        Reader {
            segments: Vec::new(),
            circles: Vec::new(),
            findings: Vec::new(),
            left: Vec::new(),
            expanded: 0,
            stop: false,
        }
    }

    fn add(&mut self, rule: &str, error: bool, ent: usize, msg: String, at: Vec2) {
        self.findings.push(finding(rule, error, ent, msg, at));
    }

    /// A finding at a block-local point: the point goes through the INSERT map.
    fn note(&mut self, rule: &str, error: bool, ent: usize, msg: String, x: &Xform, local: Vec2) {
        let at = x.apply(local);
        self.add(rule, error, ent, msg, at);
    }

    /// LAY001: one warning for each left-out layer, in the order first seen.
    fn finish(&mut self) {
        let mut out: Vec<Finding> = Vec::new();
        for l in &self.left {
            out.push(finding(
                "LAY001",
                false,
                0,
                format!("layer {}: {} entity(s) left out", l.name, l.count),
                Vec2::default(),
            ));
        }
        self.findings.extend(out);
    }

    /// Layer names compare without case. --ignore-layers wins over --layers.
    fn keep_layer(&mut self, opt: &Options, layer: &str) -> bool {
        let name = if layer.is_empty() { "0".to_string() } else { layer.to_string() };
        let key = upper(&name);
        let listed = opt.layers.is_empty() || opt.layers.iter().any(|l| upper(l) == key);
        let ignored = opt.ignore_layers.iter().any(|l| upper(l) == key);
        if listed && !ignored {
            return true;
        }
        for l in self.left.iter_mut() {
            if l.key == key {
                l.count += 1;
                return false;
            }
        }
        self.left.push(LeftOut { key, name, count: 1 });
        false
    }

    /// Map a line or arc piece to world coordinates and keep it.
    fn emit(&mut self, tol: f64, seg: Segment, x: &Xform, ent: usize) {
        let mut s = seg;
        if !x.identity {
            if s.kind == Kind::Arc {
                match similar(x) {
                    Some((scale, mirror)) => {
                        s.center = x.apply(s.center);
                        s.radius *= scale;
                        if mirror {
                            s.sweep = -s.sweep;
                        }
                    }
                    None => {
                        let at = s.center;
                        self.note(
                            "BLK002",
                            true,
                            ent,
                            "non-uniform INSERT scale on an arc; arc skipped".to_string(),
                            x,
                            at,
                        );
                        return;
                    }
                }
            }
            s.p0 = x.apply(s.p0);
            s.p1 = x.apply(s.p1);
            if s.length() < tol {
                let msg = format!("zero length after INSERT scale (length {})", fmt(s.length()));
                let at = s.p0;
                self.add("GEO003", true, ent, msg, at);
                return;
            }
        }
        s.entity = ent;
        self.segments.push(s);
    }

    /// Turn polyline vertices into line and bulge-arc segments.
    fn poly(&mut self, tol: f64, v: &[Vertex], closed: bool, ent: usize, x: &Xform) {
        let n = v.len();
        let count = if closed {
            n
        } else if n > 0 {
            n - 1
        } else {
            0
        };
        for i in 0..count {
            let a = v[i].p;
            let b = v[(i + 1) % n].p;
            let len = crate::geom::dist(a, b);
            if len < tol {
                let msg = format!("zero-length polyline segment (length {})", fmt(len));
                self.note("GEO003", true, ent, msg, x, a);
                continue;
            }
            if v[i].bulge.abs() < BULGE_TOL {
                self.emit(tol, Segment::line(a, b), x, ent);
            } else {
                self.emit(tol, make_bulge(a, b, v[i].bulge, ent), x, ent);
            }
        }
    }

    /// ELLIPSE: center and major axis are world points; the extrusion sign sets the minor axis side.
    fn ellipse(&mut self, tol: f64, r: &Rec, ent: usize, x: &Xform, flip: bool) {
        let c = Vec2::new(rec_num(r, 10, 0.0), rec_num(r, 20, 0.0));
        let mj = Vec2::new(rec_num(r, 11, 0.0), rec_num(r, 21, 0.0));
        let ratio = rec_num(r, 40, 1.0);
        let t0 = rec_num(r, 41, 0.0);
        let t1 = rec_num(r, 42, 2.0 * PI);
        if !mj.x.is_finite() || !mj.y.is_finite() || !t0.is_finite() || !t1.is_finite() || !(ratio > 0.0) {
            let msg = "bad ellipse data; ELLIPSE is not measured, cut length is too low".to_string();
            self.note("GEO006", false, ent, msg, x, c);
            return;
        }
        let major = mj.x.hypot(mj.y);
        if major < tol {
            let msg = format!("ELLIPSE major axis {} is below tolerance", fmt(major));
            self.note("GEO003", true, ent, msg, x, c);
            return;
        }
        // Minor axis = perp(major) * ratio, perp(x, y) = (-y, x).
        let mut mn = Vec2::new(-mj.y * ratio, mj.x * ratio);
        if flip {
            mn = Vec2::new(-mn.x, -mn.y);
        }
        // Sweep in (0, 2 pi]; a sweep below 1e-9 rad is a full turn.
        let mut sw = (t1 - t0) % (2.0 * PI);
        if sw < 0.0 {
            sw += 2.0 * PI;
        }
        if sw <= 1e-9 {
            sw += 2.0 * PI;
        }
        let s = make_ellipse(x.apply(c), x.linear(mj), x.linear(mn), t0, sw, ent);
        if s.length() < tol {
            let msg = format!("zero-length ellipse (length {})", fmt(s.length()));
            self.note("GEO003", true, ent, msg, x, c);
            return;
        }
        self.segments.push(s);
    }

    /// SPLINE: 71 degree, 72 knot count, 73 control point count, 40 knots, 41 weights, 10/20 control points.
    fn spline(&mut self, tol: f64, r: &Rec, ent: usize, x: &Xform) {
        let degree = to_int(&rec_str(r, 71)).unwrap_or(0);
        let nk = to_int(&rec_str(r, 72)).unwrap_or(-1);
        let nc = to_int(&rec_str(r, 73)).unwrap_or(-1);
        let mut knots: Vec<f64> = Vec::new();
        let mut weights: Vec<f64> = Vec::new();
        let mut ctrl: Vec<Vec2> = Vec::new();
        let mut fit = false;
        for (code, value) in &r.g {
            let code = *code;
            if code == 40 {
                knots.push(to_num(value));
            } else if code == 41 {
                weights.push(to_num(value));
            } else if code == 10 {
                ctrl.push(Vec2::new(to_num(value), 0.0));
            } else if code == 20 && !ctrl.is_empty() {
                let last = ctrl.len() - 1;
                ctrl[last].y = to_num(value);
            } else if code == 11 {
                fit = true;
            }
        }
        let at = Vec2::new(
            rec_num(r, 10, rec_num(r, 11, 0.0)),
            rec_num(r, 20, rec_num(r, 21, 0.0)),
        );
        if ctrl.is_empty() && fit {
            let msg = "fit-point spline is not measured; cut length is too low".to_string();
            self.note("GEO006", false, ent, msg, x, at);
            return;
        }
        // A B-spline maps point by point under an affine map.
        let world: Vec<Vec2> = ctrl.iter().map(|p| x.apply(*p)).collect();
        let counts_ok = nk as i64 == knots.len() as i64 && nc as i64 == world.len() as i64;
        let built = if counts_ok {
            make_spline(degree as i64, &knots, &world, &weights, ent)
        } else {
            None
        };
        let s = match built {
            Some(s) => s,
            None => {
                let msg = "bad spline data; SPLINE is not measured, cut length is too low".to_string();
                self.note("GEO006", false, ent, msg, x, at);
                return;
            }
        };
        if s.length() < tol {
            let msg = format!("zero-length spline (length {})", fmt(s.length()));
            let p0 = s.p0;
            self.add("GEO003", true, ent, msg, p0);
            return;
        }
        self.segments.push(s);
    }

    /// INSERT maps a block point p to insert + R(rotation) * (S * (p - base)).
    #[allow(clippy::too_many_arguments)]
    fn insert(&mut self, ctx: &Ctx, r: &Rec, ent: usize, x: &Xform, layer: &str, depth: usize, mirror: bool) {
        if self.stop {
            return;
        }
        let name = rec_str(r, 2);
        let at = Vec2::new(rec_num(r, 10, 0.0), rec_num(r, 20, 0.0));
        let at_ocs = Vec2::new(if mirror { -at.x } else { at.x }, at.y);
        if depth + 1 > MAX_DEPTH {
            let msg = format!(
                "block nesting is deeper than {} levels at block {}; not expanded",
                MAX_DEPTH, name
            );
            self.note("BLK001", true, ent, msg, x, at_ocs);
            return;
        }
        let blk = match ctx.blocks.get(&upper(&name)) {
            Some(b) => b,
            None => {
                let msg = format!("block {} is not defined", name);
                self.note("BLK003", true, ent, msg, x, at_ocs);
                return;
            }
        };
        let sx = rec_num(r, 41, 1.0);
        let sy = rec_num(r, 42, 1.0);
        let rot = rec_num(r, 50, 0.0) * PI / 180.0;
        let cs = rot.cos();
        let sn = rot.sin();
        let base = blk.base;
        let a = cs * sx;
        let b = -sn * sy;
        let c = sn * sx;
        let d = cs * sy;
        let mut local = Xform {
            a,
            b,
            c,
            d,
            tx: at.x - (a * base.x + b * base.y),
            ty: at.y - (c * base.x + d * base.y),
            identity: false,
        };
        if mirror {
            // Extrusion (0,0,-1): the insert point and the block are in the OCS.
            let mut m = Xform::ident();
            m.a = -1.0;
            m.identity = false;
            local = compose(&m, &local);
        }
        let full = compose(x, &local);
        for k in 0..blk.recs.len() {
            let kind = blk.recs[k].kind.as_str();
            if kind == "VERTEX" || kind == "SEQEND" {
                continue;
            }
            self.expanded += 1;
            if self.expanded > MAX_EXPANDED {
                self.stop = true;
                let msg = format!("block expansion stopped after {} entities", MAX_EXPANDED);
                self.note("BLK001", true, ent, msg, x, at_ocs);
                return;
            }
            self.entity(ctx, &blk.recs, k, ent, &full, layer, depth + 1);
            if self.stop {
                return;
            }
        }
    }

    /// Read record k of `recs` (the ENTITIES section or a block) as entity number `ent`.
    #[allow(clippy::too_many_arguments)]
    fn entity(&mut self, ctx: &Ctx, recs: &[Rec], k: usize, ent: usize, x: &Xform, parent_layer: &str, depth: usize) {
        let r = &recs[k];
        let tol = ctx.opt.tol;
        let mut layer = rec_str(r, 8);
        // Layer 0 in a block takes the INSERT layer.
        if depth > 0 && (layer.is_empty() || layer == "0") {
            layer = parent_layer.to_string();
        }
        if !self.keep_layer(&ctx.opt, &layer) {
            return;
        }
        let at = Vec2::new(rec_num(r, 10, 0.0), rec_num(r, 20, 0.0));
        let t = r.kind.as_str();

        let curve = t == "SPLINE" || t == "ELLIPSE";
        if curve && !ctx.opt.measure_curves {
            let msg = format!("{} is not measured; cut length is too low", t);
            self.note("GEO006", false, ent, msg, x, at);
            return;
        }
        let expand = t == "INSERT" && ctx.opt.expand_blocks;
        let not_profile = matches!(t, "TEXT" | "MTEXT" | "DIMENSION" | "INSERT" | "HATCH" | "POINT");
        if !expand && not_profile {
            let msg = format!("{} is not part of the cut profile", t);
            self.note("GEO007", false, ent, msg, x, at);
            return;
        }
        let profile = matches!(t, "LINE" | "ARC" | "CIRCLE" | "LWPOLYLINE" | "POLYLINE");
        if !curve && !expand && !profile {
            return;
        }

        let ex = rec_num(r, 210, 0.0);
        let ey = rec_num(r, 220, 0.0);
        let ez = rec_num(r, 230, 1.0);
        let flat = ex.abs() < DIR_TOL && ey.abs() < DIR_TOL;
        if !flat || ((ez - 1.0).abs() >= DIR_TOL && (ez + 1.0).abs() >= DIR_TOL) {
            let msg = format!(
                "extrusion ({}, {}, {}) is not (0,0,1) or (0,0,-1); entity skipped",
                fmt(ex),
                fmt(ey),
                fmt(ez)
            );
            self.note("GEO009", true, ent, msg, x, at);
            return;
        }
        if expand {
            self.insert(ctx, r, ent, x, &layer, depth, ez < 0.0);
            return;
        }
        if t == "ELLIPSE" {
            self.ellipse(tol, r, ent, x, ez < 0.0);
            return;
        }
        if t == "SPLINE" {
            self.spline(tol, r, ent, x);
            return;
        }
        // Extrusion (0,0,-1) mirrors X in the OCS. LINE points are world coordinates.
        let m = if ez < 0.0 && t != "LINE" { -1.0 } else { 1.0 };

        if t == "LINE" {
            let s = Segment::line(at, Vec2::new(rec_num(r, 11, 0.0), rec_num(r, 21, 0.0)));
            if s.length() < tol {
                let msg = format!("zero-length line (length {})", fmt(s.length()));
                self.note("GEO003", true, ent, msg, x, at);
            } else {
                self.emit(tol, s, x, ent);
            }
        } else if t == "ARC" || t == "CIRCLE" {
            let c = Vec2::new(m * at.x, at.y);
            let rad = rec_num(r, 40, 0.0);
            if rad < tol {
                let msg = format!("{} radius {} is below tolerance", t, fmt(rad));
                self.note("GEO003", true, ent, msg, x, c);
                return;
            }
            if t == "CIRCLE" {
                let mut ci = Circle {
                    center: c,
                    radius: rad,
                    entity: ent,
                };
                if !x.identity {
                    match similar(x) {
                        Some((scale, _mirror)) => {
                            ci.center = x.apply(c);
                            ci.radius = rad * scale;
                            if ci.radius < tol {
                                let msg = format!(
                                    "CIRCLE radius {} is below tolerance after INSERT scale",
                                    fmt(ci.radius)
                                );
                                let at2 = ci.center;
                                self.add("GEO003", true, ent, msg, at2);
                                return;
                            }
                        }
                        None => {
                            let msg = "non-uniform INSERT scale on a circle; circle skipped".to_string();
                            self.note("BLK002", true, ent, msg, x, c);
                            return;
                        }
                    }
                }
                self.circles.push(ci);
                return;
            }
            let mut sa = rec_num(r, 50, 0.0);
            let mut ea = rec_num(r, 51, 0.0);
            if m < 0.0 {
                let ns = 180.0 - ea;
                ea = 180.0 - sa;
                sa = ns;
            }
            let a = make_arc(c, rad, sa, ea, ent);
            if a.length() < tol {
                let msg = format!("zero-length arc (length {})", fmt(a.length()));
                let p0 = a.p0;
                self.note("GEO003", true, ent, msg, x, p0);
            } else {
                self.emit(tol, a, x, ent);
            }
        } else {
            let flags = to_int(&rec_str(r, 70)).unwrap_or(0);
            let mut v: Vec<Vertex> = Vec::new();
            if t == "LWPOLYLINE" {
                for (code, value) in &r.g {
                    let code = *code;
                    if code == 10 {
                        v.push(Vertex {
                            p: Vec2::new(m * to_num(value), 0.0),
                            bulge: 0.0,
                        });
                    } else if code == 20 && !v.is_empty() {
                        let last = v.len() - 1;
                        v[last].p.y = to_num(value);
                    } else if code == 42 && !v.is_empty() {
                        let last = v.len() - 1;
                        v[last].bulge = m * to_num(value);
                    }
                }
            } else {
                let mut j = k + 1;
                while j < recs.len() && recs[j].kind == "VERTEX" {
                    v.push(Vertex {
                        p: Vec2::new(m * rec_num(&recs[j], 10, 0.0), rec_num(&recs[j], 20, 0.0)),
                        bulge: m * rec_num(&recs[j], 42, 0.0),
                    });
                    j += 1;
                }
            }
            self.poly(tol, &v, (flags & 1) != 0, ent, x);
        }
    }
}

/// Parse DXF text. A file that is not ASCII DXF gives `ok = false` and one DXF001 finding.
pub fn parse_dxf(text: &str, opt: &Options) -> Drawing {
    // Split into trimmed lines; accept \r\n and \n.
    let mut lines: Vec<String> = text.split('\n').map(|l| l.trim_matches(is_ws).to_string()).collect();
    while !lines.is_empty() && lines[lines.len() - 1].is_empty() {
        lines.pop();
    }
    if lines.is_empty() || lines.len() % 2 != 0 {
        return fail();
    }
    let mut pairs: Vec<(i32, String)> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let code = match to_int(&lines[i]) {
            Some(c) => c,
            None => return fail(),
        };
        pairs.push((code, lines[i + 1].clone()));
        i += 2;
    }

    // Walk the sections. Keep $INSUNITS, the BLOCKS records, and the ENTITIES records.
    let mut d = Drawing::new();
    let mut has_section = false;
    let mut section = String::new();
    let mut recs: Vec<Rec> = Vec::new();
    let mut brecs: Vec<Rec> = Vec::new();
    let mut i = 0;
    while i < pairs.len() {
        let code = pairs[i].0;
        let v = pairs[i].1.clone();
        if code == 0 && v == "SECTION" {
            has_section = true;
            section.clear();
            if i + 1 < pairs.len() && pairs[i + 1].0 == 2 {
                i += 1;
                section = pairs[i].1.clone();
            }
            i += 1;
            continue;
        }
        if code == 0 && v == "ENDSEC" {
            section.clear();
            i += 1;
            continue;
        }
        if section == "HEADER" && code == 9 && v == "$INSUNITS" {
            let mut j = i + 1;
            while j < pairs.len() && pairs[j].0 != 9 && pairs[j].0 != 0 {
                if pairs[j].0 == 70 {
                    d.units = match to_int(&pairs[j].1) {
                        Some(u) => u as i64,
                        None => 0,
                    };
                }
                j += 1;
            }
        } else if section == "ENTITIES" || section == "BLOCKS" {
            let out = if section == "ENTITIES" { &mut recs } else { &mut brecs };
            if code == 0 {
                out.push(Rec { kind: v, g: Vec::new() });
            } else if let Some(last) = out.last_mut() {
                last.g.push((code, v));
            }
        }
        i += 1;
    }
    if !has_section {
        return fail();
    }

    // Blocks by upper-case name: base point (10/20) and the records up to ENDBLK.
    let mut blocks: HashMap<String, Block> = HashMap::new();
    let mut current: Option<String> = None;
    for r in brecs {
        if r.kind == "BLOCK" {
            let key = upper(&rec_str(&r, 2));
            let base = Vec2::new(rec_num(&r, 10, 0.0), rec_num(&r, 20, 0.0));
            blocks.insert(key.clone(), Block { base, recs: Vec::new() });
            current = Some(key);
        } else if r.kind == "ENDBLK" {
            current = None;
        } else if let Some(key) = &current {
            if let Some(b) = blocks.get_mut(key) {
                b.recs.push(r);
            }
        }
    }

    let ctx = Ctx {
        opt: opt.clone(),
        blocks,
    };
    let mut reader = Reader::new();
    let ident = Xform::ident();
    for k in 0..recs.len() {
        let r = &recs[k];
        if r.kind == "VERTEX" || r.kind == "SEQEND" {
            continue; // read with their POLYLINE
        }
        d.entities.push(Entity {
            kind: r.kind.clone(),
            handle: rec_str(r, 5),
            layer: rec_str(r, 8),
        });
        let ent = d.entities.len();
        reader.entity(&ctx, &recs, k, ent, &ident, "0", 0);
    }
    reader.finish();
    d.segments = reader.segments;
    d.circles = reader.circles;
    d.findings = reader.findings;
    d
}

/// Parse with only a tolerance (all other options off).
pub fn parse_dxf_tol(text: &str, tol: f64) -> Drawing {
    let opt = Options {
        tol,
        ..Options::default()
    };
    parse_dxf(text, &opt)
}
