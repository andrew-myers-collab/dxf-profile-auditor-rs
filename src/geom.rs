//! Geometry: arcs, bulges, ellipses, splines, bounding box, endpoint graph, and area.

use std::collections::HashMap;
use std::f64::consts::PI;

/// A 2D point or vector in drawing units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

impl Vec2 {
    pub fn new(x: f64, y: f64) -> Vec2 {
        Vec2 { x, y }
    }
}

pub fn dist(a: Vec2, b: Vec2) -> f64 {
    (b.x - a.x).hypot(b.y - a.y)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Line,
    Arc,
    Curve,
}

/// One 2D profile piece: a straight line, a circular arc, or a measured curve.
#[derive(Clone, Debug)]
pub struct Segment {
    pub kind: Kind,
    pub p0: Vec2,
    pub p1: Vec2,
    pub center: Vec2,
    pub radius: f64,
    /// Signed radians, positive = counterclockwise (arcs only).
    pub sweep: f64,
    /// 1-based entity number in the ENTITIES section.
    pub entity: usize,
    /// Curve only: flattened points from p0 to p1.
    pub pts: Vec<Vec2>,
    /// Curve only: measured length.
    pub len: f64,
}

impl Segment {
    pub fn line(p0: Vec2, p1: Vec2) -> Segment {
        Segment {
            kind: Kind::Line,
            p0,
            p1,
            center: Vec2::default(),
            radius: 0.0,
            sweep: 0.0,
            entity: 0,
            pts: Vec::new(),
            len: 0.0,
        }
    }

    pub fn length(&self) -> f64 {
        match self.kind {
            Kind::Arc => self.sweep.abs() * self.radius,
            Kind::Curve => self.len,
            Kind::Line => dist(self.p0, self.p1),
        }
    }
}

/// A full circle. It is one closed contour by itself.
#[derive(Clone, Debug)]
pub struct Circle {
    pub center: Vec2,
    pub radius: f64,
    pub entity: usize,
}

fn start_angle(s: &Segment) -> f64 {
    (s.p0.y - s.center.y).atan2(s.p0.x - s.center.x)
}

fn on_circle(c: Vec2, r: f64, a: f64) -> Vec2 {
    Vec2::new(c.x + r * a.cos(), c.y + r * a.sin())
}

/// Arc from start to end angle in degrees. The sweep is (end - start) in (0, 360], counterclockwise.
pub fn make_arc(c: Vec2, r: f64, start_deg: f64, end_deg: f64, entity: usize) -> Segment {
    let mut sw = (end_deg - start_deg) % 360.0;
    if sw <= 0.0 {
        sw += 360.0;
    }
    let mut s = Segment::line(
        on_circle(c, r, start_deg * PI / 180.0),
        on_circle(c, r, end_deg * PI / 180.0),
    );
    s.kind = Kind::Arc;
    s.center = c;
    s.radius = r;
    s.sweep = sw * PI / 180.0;
    s.entity = entity;
    s
}

/// Bulge arc from a to b: theta = 4 atan(bulge), r = chord / (2 |sin(theta / 2)|).
pub fn make_bulge(a: Vec2, b: Vec2, bulge: f64, entity: usize) -> Segment {
    let c = dist(a, b);
    let theta = 4.0 * bulge.atan();
    let mut s = Segment::line(a, b);
    s.kind = Kind::Arc;
    s.entity = entity;
    s.sweep = theta;
    s.radius = c / (2.0 * (theta / 2.0).sin().abs());
    // Signed offset of the center from the chord midpoint, along the left normal of the chord.
    let h = c / (2.0 * (theta / 2.0).tan());
    let n = Vec2::new(-(b.y - a.y) / c, (b.x - a.x) / c);
    s.center = Vec2::new((a.x + b.x) / 2.0 + n.x * h, (a.y + b.y) / 2.0 + n.y * h);
    s
}

fn ellipse_at(c: Vec2, u: Vec2, v: Vec2, t: f64) -> Vec2 {
    let ct = t.cos();
    let st = t.sin();
    Vec2::new(c.x + ct * u.x + st * v.x, c.y + ct * u.y + st * v.y)
}

fn ellipse_speed(u: Vec2, v: Vec2, t: f64) -> f64 {
    let ct = t.cos();
    let st = t.sin();
    (-st * u.x + ct * v.x).hypot(-st * u.y + ct * v.y)
}

/// Ellipse c + cos(t) u + sin(t) v for t from t0 to t0 + sweep.
/// Length by composite Simpson's rule (1024 intervals); 64 flattened points per full turn.
pub fn make_ellipse(c: Vec2, u: Vec2, v: Vec2, t0: f64, sweep: f64, entity: usize) -> Segment {
    let intervals: i64 = 1024;
    let h = sweep / intervals as f64;
    let mut sum = ellipse_speed(u, v, t0) + ellipse_speed(u, v, t0 + sweep);
    for i in 1..intervals {
        let weight = if i % 2 == 1 { 4.0 } else { 2.0 };
        sum += weight * ellipse_speed(u, v, t0 + i as f64 * h);
    }
    let mut n = (64.0 * sweep.abs() / (2.0 * PI) - 1e-9).ceil() as i64;
    if n < 2 {
        n = 2;
    }
    let mut pts: Vec<Vec2> = Vec::new();
    for i in 0..=n {
        pts.push(ellipse_at(c, u, v, t0 + sweep * i as f64 / n as f64));
    }
    let mut s = Segment::line(pts[0], pts[pts.len() - 1]);
    s.kind = Kind::Curve;
    s.entity = entity;
    s.len = (sum * h / 3.0).abs();
    s.pts = pts;
    s
}

/// De Boor's algorithm in homogeneous coordinates. The caller checks the data.
fn de_boor(p: usize, t: &[f64], ctrl: &[Vec2], w: &[f64], u: f64) -> Vec2 {
    let n = ctrl.len();
    // Last non-empty knot span [t[k], t[k+1]) that starts at or before u.
    let mut k = p;
    for i in p..n {
        if t[i] <= u && t[i] < t[i + 1] {
            k = i;
        }
    }
    let mut dx: Vec<f64> = vec![0.0; p + 1];
    let mut dy: Vec<f64> = vec![0.0; p + 1];
    let mut dw: Vec<f64> = vec![0.0; p + 1];
    for j in 0..=p {
        let i = j + k - p;
        let wi = if w.is_empty() { 1.0 } else { w[i] };
        dx[j] = ctrl[i].x * wi;
        dy[j] = ctrl[i].y * wi;
        dw[j] = wi;
    }
    for r in 1..=p {
        for j in (r..=p).rev() {
            let lo = t[j + k - p];
            let hi = t[j + 1 + k - r];
            let a = (u - lo) / (hi - lo);
            dx[j] = (1.0 - a) * dx[j - 1] + a * dx[j];
            dy[j] = (1.0 - a) * dy[j - 1] + a * dy[j];
            dw[j] = (1.0 - a) * dw[j - 1] + a * dw[j];
        }
    }
    Vec2::new(dx[p] / dw[p], dy[p] / dw[p])
}

/// B-spline by de Boor's algorithm (rational when weights are given), evaluated at
/// 16 * control-point-count steps. None for bad data.
pub fn make_spline(
    degree: i64,
    knots: &[f64],
    ctrl: &[Vec2],
    weights: &[f64],
    entity: usize,
) -> Option<Segment> {
    let n = ctrl.len() as i64;
    let p = degree;
    if p < 1 || p > n - 1 || knots.len() as i64 != n + p + 1 {
        return None;
    }
    if !weights.is_empty() && weights.len() as i64 != n {
        return None;
    }
    for w in weights {
        if !(*w > 0.0) {
            return None;
        }
    }
    for i in 1..knots.len() {
        // The negated test also rejects NaN.
        if !(knots[i] >= knots[i - 1]) {
            return None;
        }
    }
    let pu = p as usize;
    let nu = n as usize;
    let a = knots[pu];
    let b = knots[nu];
    if !(b - a > 0.0) {
        return None;
    }
    let steps = 16 * nu;
    let mut pts: Vec<Vec2> = Vec::new();
    for i in 0..=steps {
        let u = if i == steps {
            b
        } else {
            a + (b - a) * i as f64 / steps as f64
        };
        pts.push(de_boor(pu, knots, ctrl, weights, u));
    }
    let mut len = 0.0;
    for i in 1..pts.len() {
        len += dist(pts[i - 1], pts[i]);
    }
    let mut s = Segment::line(pts[0], pts[pts.len() - 1]);
    s.kind = Kind::Curve;
    s.entity = entity;
    s.len = len;
    s.pts = pts;
    Some(s)
}

fn arc_mid(s: &Segment) -> Vec2 {
    on_circle(s.center, s.radius, start_angle(s) + s.sweep / 2.0)
}

/// True when two segments have the same geometry within tol (a reversed copy counts).
pub fn same_geometry(a: &Segment, b: &Segment, tol: f64) -> bool {
    if a.kind != b.kind {
        return false;
    }
    let same_ends = (dist(a.p0, b.p0) <= tol && dist(a.p1, b.p1) <= tol)
        || (dist(a.p0, b.p1) <= tol && dist(a.p1, b.p0) <= tol);
    if !same_ends {
        return false;
    }
    match a.kind {
        Kind::Line => true,
        Kind::Curve => {
            if a.pts.len() != b.pts.len() {
                return false;
            }
            let same_dir = dist(a.p0, b.p0) <= tol;
            let n = a.pts.len();
            for i in 0..n {
                let j = if same_dir { i } else { n - 1 - i };
                if dist(a.pts[i], b.pts[j]) > tol {
                    return false;
                }
            }
            true
        }
        // The midpoint check keeps an arc apart from its complement.
        Kind::Arc => {
            dist(a.center, b.center) <= tol
                && (a.radius - b.radius).abs() <= tol
                && dist(arc_mid(a), arc_mid(b)) <= tol
        }
    }
}

/// Axis-aligned bounding box. Zero size until the first point.
#[derive(Clone, Debug)]
pub struct BBox {
    pub xmin: f64,
    pub ymin: f64,
    pub xmax: f64,
    pub ymax: f64,
    pub empty: bool,
}

impl BBox {
    pub fn new() -> BBox {
        BBox {
            xmin: 0.0,
            ymin: 0.0,
            xmax: 0.0,
            ymax: 0.0,
            empty: true,
        }
    }

    pub fn width(&self) -> f64 {
        self.xmax - self.xmin
    }

    pub fn height(&self) -> f64 {
        self.ymax - self.ymin
    }

    pub fn add_point(&mut self, p: Vec2) {
        if self.empty {
            self.xmin = p.x;
            self.xmax = p.x;
            self.ymin = p.y;
            self.ymax = p.y;
            self.empty = false;
            return;
        }
        self.xmin = self.xmin.min(p.x);
        self.xmax = self.xmax.max(p.x);
        self.ymin = self.ymin.min(p.y);
        self.ymax = self.ymax.max(p.y);
    }

    /// End points, curve points, and each axis extreme (0, 90, 180, 270 degrees) inside an arc sweep.
    pub fn add_segment(&mut self, s: &Segment) {
        self.add_point(s.p0);
        self.add_point(s.p1);
        for p in &s.pts {
            self.add_point(*p);
        }
        if s.kind != Kind::Arc {
            return;
        }
        let a0 = start_angle(s);
        for k in 0..4 {
            let ax = k as f64 * PI / 2.0;
            let diff = if s.sweep > 0.0 { ax - a0 } else { a0 - ax };
            let mut d = diff % (2.0 * PI);
            if d < 0.0 {
                d += 2.0 * PI;
            }
            if d <= s.sweep.abs() {
                self.add_point(on_circle(s.center, s.radius, ax));
            }
        }
    }
}

impl Default for BBox {
    fn default() -> BBox {
        BBox::new()
    }
}

/// A connected group of segments. Closed when every node has degree 2.
#[derive(Clone, Debug)]
pub struct Contour {
    pub segs: Vec<usize>,
    pub closed: bool,
}

/// Endpoint graph. An "end" is segment * 2 + (0 for p0, 1 for p1).
#[derive(Clone, Debug)]
pub struct Graph {
    pub node_pos: Vec<Vec2>,
    pub node_ends: Vec<Vec<usize>>,
    /// None when the segment is not used.
    pub end_node: Vec<Option<usize>>,
    pub contours: Vec<Contour>,
}

fn find_root(parent: &mut Vec<usize>, start: usize) -> usize {
    let mut i = start;
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Snap end points into a grid with cell size tol. Points within tol share one node;
/// the 3 x 3 neighbor cells are searched.
pub fn build_graph(segs: &[Segment], used: &[bool], tol: f64) -> Graph {
    let mut g = Graph {
        node_pos: Vec::new(),
        node_ends: Vec::new(),
        end_node: vec![None; segs.len() * 2],
        contours: Vec::new(),
    };
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for s in 0..segs.len() {
        if !used[s] {
            continue;
        }
        for e in 0..2 {
            let p = if e == 1 { segs[s].p1 } else { segs[s].p0 };
            let cx = (p.x / tol).floor() as i64;
            let cy = (p.y / tol).floor() as i64;
            let mut found: Option<usize> = None;
            'search: for dx in -1i64..=1 {
                for dy in -1i64..=1 {
                    let key = (cx.wrapping_add(dx), cy.wrapping_add(dy));
                    if let Some(list) = grid.get(&key) {
                        for &n in list {
                            if dist(g.node_pos[n], p) <= tol {
                                found = Some(n);
                                break 'search;
                            }
                        }
                    }
                }
            }
            let node = match found {
                Some(n) => n,
                None => {
                    let n = g.node_pos.len();
                    g.node_pos.push(p);
                    g.node_ends.push(Vec::new());
                    grid.entry((cx, cy)).or_insert_with(Vec::new).push(n);
                    n
                }
            };
            let end = s * 2 + e;
            g.node_ends[node].push(end);
            g.end_node[end] = Some(node);
        }
    }

    // A contour is a connected component of segments (union-find over shared nodes).
    let mut parent: Vec<usize> = (0..segs.len()).collect();
    for ends in &g.node_ends {
        for i in 1..ends.len() {
            let to = find_root(&mut parent, ends[0] / 2);
            let from = find_root(&mut parent, ends[i] / 2);
            parent[from] = to;
        }
    }

    let mut contour_of_root: HashMap<usize, usize> = HashMap::new();
    for s in 0..segs.len() {
        if !used[s] {
            continue;
        }
        let root = find_root(&mut parent, s);
        let idx = match contour_of_root.get(&root) {
            Some(&i) => i,
            None => {
                let i = g.contours.len();
                contour_of_root.insert(root, i);
                g.contours.push(Contour {
                    segs: Vec::new(),
                    closed: false,
                });
                i
            }
        };
        g.contours[idx].segs.push(s);
    }

    for ci in 0..g.contours.len() {
        let mut closed = true;
        for &s in &g.contours[ci].segs {
            for e in 0..2 {
                match g.end_node[s * 2 + e] {
                    Some(n) => {
                        if g.node_ends[n].len() != 2 {
                            closed = false;
                        }
                    }
                    None => closed = false,
                }
            }
        }
        g.contours[ci].closed = closed;
    }
    g
}

/// Signed area of a closed contour: shoelace over the nodes, plus 0.5 r^2 (theta - sin theta)
/// for each arc, plus the area between each flattened curve and its chord.
pub fn contour_area(g: &Graph, segs: &[Segment], c: &Contour) -> f64 {
    if c.segs.is_empty() {
        return 0.0;
    }
    let mut s = c.segs[0];
    let mut out: usize = 1; // leave segment s by this end
    let mut area = 0.0;
    for _ in 0..c.segs.len() {
        let (from, to) = match (g.end_node[s * 2 + (1 - out)], g.end_node[s * 2 + out]) {
            (Some(f), Some(t)) => (f, t),
            _ => break,
        };
        let a = g.node_pos[from];
        let b = g.node_pos[to];
        area += 0.5 * (a.x * b.y - b.x * a.y);
        let sg = &segs[s];
        if sg.kind == Kind::Arc {
            let th = if out == 1 { sg.sweep } else { -sg.sweep };
            area += 0.5 * sg.radius * sg.radius * (th - th.sin());
        } else if sg.kind == Kind::Curve && sg.pts.len() > 1 {
            // Area between the flattened curve and its chord, signed by the walk direction.
            let mut extra = 0.0;
            for i in 1..sg.pts.len() {
                extra += 0.5 * (sg.pts[i - 1].x * sg.pts[i].y - sg.pts[i].x * sg.pts[i - 1].y);
            }
            let f = sg.pts[0];
            let l = sg.pts[sg.pts.len() - 1];
            extra -= 0.5 * (f.x * l.y - l.x * f.y);
            area += if out == 1 { extra } else { -extra };
        }
        let mut next: Option<usize> = None;
        for &k in &g.node_ends[to] {
            if k != s * 2 + out {
                next = Some(k);
                break;
            }
        }
        match next {
            Some(k) => {
                s = k / 2;
                out = 1 - k % 2;
            }
            None => break,
        }
    }
    area
}
