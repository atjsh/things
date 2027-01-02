//! Lowest and highest point of a solid over a grid of places.
use cad::M;

/// Width of a place.
pub const STEP: f64 = 0.2;
/// Height over a place without material.
pub const NONE: f64 = 99.;

pub struct Map {
    /// The grid reaches from -half to half in x and y.
    pub half: f64,
    pub n: usize,
    pub low: Vec<f64>,
    pub high: Vec<f64>,
}

/// Corners and triangles of a solid.
fn mesh(q: &M) -> Vec<[[f64; 3]; 3]> {
    let m = q.to_meshgl64();
    let n = m.num_prop();
    let p = m.vert_properties();
    let point = |i: u64| [0, 1, 2].map(|k| p[i as usize * n + k]);
    let corners = m.tri_verts();
    corners
        .chunks_exact(3)
        .map(|c| [point(c[0]), point(c[1]), point(c[2])])
        .collect()
}

impl Map {
    pub fn new(q: &M, half: f64) -> Self {
        let n = (2. * half / STEP).round() as usize;
        let (mut low, mut high) = (vec![NONE; n * n], vec![-NONE; n * n]);
        // Off the edges of the solid, which lie at round numbers.
        let first = -half + STEP / 2. + 0.00137;
        for [a, b, c] in mesh(q) {
            let det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            if det.abs() < 1e-12 {
                continue;
            }
            let places = |k: usize| {
                let from = a[k].min(b[k]).min(c[k]);
                let to = a[k].max(b[k]).max(c[k]);
                let from = ((from - first) / STEP).ceil().max(0.) as usize;
                from..(((to - first) / STEP).floor() + 1.).clamp(0., n as f64) as usize
            };
            for j in places(1) {
                for i in places(0) {
                    let (x, y) = (first + i as f64 * STEP, first + j as f64 * STEP);
                    let u = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / det;
                    let v = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / det;
                    if u >= 0. && v >= 0. && u + v <= 1. {
                        let z = a[2] + u * (b[2] - a[2]) + v * (c[2] - a[2]);
                        let k = i + j * n;
                        (low[k], high[k]) = (low[k].min(z), high[k].max(z));
                    }
                }
            }
        }
        Self { half, n, low, high }
    }
    /// Middle of a column or row.
    pub fn at(&self, i: usize) -> f64 {
        -self.half + STEP * (i as f64 + 0.5)
    }
    /// The places within a field, x from and to, y from and to. `less` leaves out so many at its border.
    pub fn field(&self, [x, x2, y, y2]: [f64; 4], less: usize) -> impl Iterator<Item = usize> {
        let i = |v: f64| ((v + self.half) / STEP).round().clamp(0., self.n as f64) as usize;
        let n = self.n;
        let (rows, columns) = (i(y)..i(y2), i(x)..i(x2));
        let inner = move |r: std::ops::Range<usize>| r.start + less..r.end.saturating_sub(less);
        inner(rows).flat_map(move |j| inner(columns.clone()).map(move |i| i + j * n))
    }
    /// The places within a circle.
    pub fn disc(&self, [x, y]: [f64; 2], r: f64) -> impl Iterator<Item = usize> {
        let inside = move |&k: &usize| {
            let (u, v) = (self.at(k % self.n) - x, self.at(k / self.n) - y);
            u.hypot(v) <= r
        };
        self.field([x - r, x + r, y - r, y + r].map(|v| v), 0)
            .filter(inside)
    }
    /// The same solid 0.4 mm larger to all sides, from below.
    pub fn wider(&self) -> Vec<f64> {
        let n = self.n as i32;
        let low = |i: i32, j: i32| {
            let inside = (0..n).contains(&i) && (0..n).contains(&j);
            if inside {
                self.low[(i + j * n) as usize]
            } else {
                NONE
            }
        };
        let near = |k: i32| {
            let around = (-2i32..=2).flat_map(|a| (-2i32..=2).map(move |b| (a, b)));
            let around = around.filter(|(a, b)| a.abs() + b.abs() < 4);
            let all = around.map(|(a, b)| low(k % n + a, k / n + b));
            all.fold(NONE, f64::min)
        };
        (0..n * n).map(near).collect()
    }
}
