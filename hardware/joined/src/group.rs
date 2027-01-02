//! Parts side by side in two strips on one frame of bars.
use crate::part::*;
use anyhow::{Context, Result, ensure};
use cad::{M, block, glb::Meshes, overlap, union};
use rayon::prelude::*;
use std::sync::Arc;

/// Between the parts of a strip, and between the strips: room to turn a part.
const GAP: [f64; 2] = [3.0, 5.0];
/// Air between a bar and a wall that is seen or touched, where the bar has to pass under it.
const CLEAR: f64 = 1.5;
/// JLC3DP joins at most this many parts.
pub const MOST: usize = 10;
/// Each part must turn this far before it meets anything, if the freest is always taken first.
const FREE: f64 = 24.;
/// A part may lean this far before it stands on the bars. The weakest neck cracks at 5.3, a usual one at 12.
const LEAN: f64 = 8.;
/// The same for a part of less than `LIGHT` mm³. It is so short that it leans more before it meets a stop, but it takes
/// about 7 N at its edge to bend the neck so far.
const LIGHT: f64 = 200.;
const LEAN_LIGHT: f64 = 14.;
/// Air under what may stay on a part, at least.
const AWAY: f64 = 0.15;

/// One print file.
pub struct Group {
    pub name: String,
    pub parts: Vec<Arc<Part>>,
    /// All of it, resting on z = 0.
    pub body: M,
    solids: Vec<M>,
    frame: M,
    /// The same without the necks.
    bars: M,
    necks: Vec<[f64; 3]>,
}

struct Put<'a> {
    part: &'a Arc<Part>,
    turned: bool,
    at: [f64; 2],
}
impl Put<'_> {
    fn lay(&self, q: &M) -> M {
        let turn = if self.turned { 180. } else { 0. };
        q.rotate(0., 0., turn).translate(self.at[0], self.at[1], 0.)
    }
    /// The side of the part that lies to this side.
    fn side(&self, side: usize) -> usize {
        if self.turned { side ^ 1 } else { side }
    }
    fn reach(&self, side: usize) -> f64 {
        self.part.reach[self.side(side)]
    }
    fn neck(&self) -> [f64; 2] {
        let s = if self.turned { -1. } else { 1. };
        [0, 1].map(|i| self.at[i] + s * self.part.at[i])
    }
    fn end(&self) -> f64 {
        self.at[0] + self.reach(1)
    }
}

/// The first half of the parts from left to right, the second half in front of it from right to left. Walls that are
/// seen point outward.
fn lay(parts: &[Arc<Part>]) -> Vec<Vec<Put<'_>>> {
    let wide = |p: &Arc<Part>| p.reach[0] + p.reach[1] + GAP[0];
    let all: f64 = parts.iter().map(wide).sum();
    let (mut first, mut width) = (0, 0.);
    while first < parts.len() && (parts.len() < 4 || width + wide(&parts[first]) / 2. < all / 2.) {
        width += wide(&parts[first]);
        first += 1;
    }
    let (rear, front) = parts.split_at(first);
    let mut strips = vec![];
    for (strip, half) in [rear, front]
        .into_iter()
        .enumerate()
        .filter(|s| !s.1.is_empty())
    {
        let mut order: Vec<&Arc<Part>> = half.iter().collect();
        if strip == 1 {
            order.reverse();
        }
        let last = order.len() - 1;
        let outward = if strip == 0 { [3, 2] } else { [2, 3] };
        let mut row: Vec<Put> = vec![];
        for (i, part) in order.into_iter().enumerate() {
            let turned = if part.sees(outward[0]) {
                false
            } else if part.sees(outward[1]) {
                true
            } else if part.sees(0) {
                i != 0 && i == last
            } else if part.sees(1) {
                i == 0 && last > 0
            } else {
                strip == 1
            };
            let mut p = Put {
                part,
                turned,
                at: [0.; 2],
            };
            p.at[0] = row.last().map_or(0., |p| p.end() + GAP[0]) + p.reach(0);
            row.push(p);
        }
        // All middles lie in one line.
        let inward = if strip == 0 { 2 } else { 3 };
        let deep = row.iter().map(|p| p.reach(inward)).fold(0., f64::max) + GAP[1] / 2.;
        row.iter_mut()
            .for_each(|p| p.at[1] = if strip == 0 { deep } else { -deep });
        strips.push(row);
    }
    // The shorter strip in the middle of the longer one.
    if let [a, b] = &mut strips[..] {
        let end = |r: &[Put]| r.last().map_or(0., Put::end);
        let more = end(a) - end(b);
        let short = if more > 0. { b } else { a };
        short.iter_mut().for_each(|p| p.at[0] += more.abs() / 2.);
    }
    strips
}

/// The bars under one part: from its middle to every side, with the stops and the neck. To the sides of `next` they go on.
fn cross(p: &Put, next: [bool; 4], common: f64) -> Vec<M> {
    let (part, [x, y], h) = (p.part, p.at, BAR / 2.);
    let mut bars = vec![];
    let mut deep = common - BAR;
    for (side, goes_on) in next.into_iter().enumerate() {
        let own = p.side(side);
        let half = if side < 2 { h } else { ARM / 2. };
        let bar = |half: f64, from: f64, to: f64, low: f64, top: f64| {
            let [a, b, c, d] = field(side, half, from, to);
            block(x + a, x + b, y + c, y + d, low, top)
        };
        let stop = part.stop(own);
        let wall = part.reach[own];
        let to = if goes_on {
            wall + GAP[0] / 2. + 0.05
        } else {
            stop.map_or(h, |s| s.to)
        };
        let end = to.min(wall);
        let mut top = common.min(part.top(field(own, half, 0., end)));
        if goes_on && part.sees(own) {
            top = top.min(part.top(field(own, half, 0., wall)) + AIR - CLEAR);
        }
        deep = deep.min(top - BAR);
        bars.push(bar(half, -h, to, top - BAR, top));
        if let Some(s) = stop {
            if s.aside == 0. {
                bars.push(bar(s.half, s.from, s.to, top - BAR, s.top.max(top)));
            } else {
                // It has its own arm from the neck.
                let [u, v] = [0, 1].map(|i| part.at[i] * WAYS[own][i]);
                let under = part.top(beside(own, s.aside, half, u + v, s.to));
                let top = common.min(under);
                let arm = |half: f64, from: f64, top: f64| {
                    let aside = if p.turned { -s.aside } else { s.aside };
                    let [a, b, c, d] = beside(side, aside, half, from, s.to);
                    block(x + a, x + b, y + c, y + d, common - BAR, top)
                };
                bars.push(arm(half, u + v, top));
                bars.push(arm(s.half, s.from, s.top.max(top)));
            }
        }
        // The next part may have its bar at another height.
        if goes_on {
            bars.push(bar(half, to - 1., to, common - BAR, top));
        }
    }
    bars.push(block(x - h, x + h, y - h, y + h, deep, common));
    let [u, v] = p.neck();
    let foot = UNDER;
    let to = |a: f64, b: f64, more: f64| (a - more).min(b - foot)..(a + more).max(b + foot);
    let (wide, long) = (to(x, u, 0.), to(y, v, h));
    bars.push(block(
        wide.start,
        wide.end,
        long.start,
        long.end,
        common - BAR,
        common,
    ));
    if (u - x).abs() + foot > h && (v - y).abs() + foot > h {
        let wide = to(x, u, h);
        bars.push(block(
            wide.start,
            wide.end,
            long.start,
            long.end,
            common - BAR,
            common,
        ));
    }
    bars
}

impl Group {
    pub fn new(name: &str, parts: &[Arc<Part>]) -> Result<Self> {
        ensure!(
            (1..=MOST).contains(&parts.len()),
            "{name}: {} parts",
            parts.len()
        );
        let strips = lay(parts);
        let h = BAR / 2.;
        // The bars run in one height under everything but the walls that are seen.
        let level = |p: &Part| {
            let end = |side: usize| p.reach[side] - if p.sees(side) { 2. * INSIDE } else { 0. };
            let along = p.top([-end(0), end(1), -h, h]);
            let across = p.top([-h, h, -end(2).min(3.), end(3).min(3.)]);
            along.min(across).min(free(p.face))
        };
        // Two bars join the strips: the outermost that run under both.
        let mut joints = vec![];
        if let [a, b] = &strips[..] {
            let under = |x: f64, r: &[Put]| x > r[0].at[0] - 6. && x < r[r.len() - 1].at[0] + 6.;
            let all = [(a, b), (b, a)].into_iter();
            let xs = all.flat_map(|(r, o)| r.iter().map(|p| p.at[0]).filter(move |&x| under(x, o)));
            let (from, to) = xs.fold((f64::MAX, f64::MIN), |m, x| (m.0.min(x), m.1.max(x)));
            ensure!(
                to > from,
                "{name}: no place for the bars between the strips"
            );
            joints = vec![from, to];
        }
        let over = |p: &Put, inward: usize| {
            let (s, side) = (if p.turned { -1. } else { 1. }, p.side(inward));
            let tops = joints.iter().filter_map(|x| {
                let u = s * (x - p.at[0]);
                let [low, high] = [[-p.part.reach[2], 0.], [0., p.part.reach[3]]][side - 2];
                let part = -p.part.reach[0] - h..p.part.reach[1] + h;
                part.contains(&u)
                    .then(|| p.part.still([u - h, u + h, low, high]))
            });
            tops.fold(f64::MAX, f64::min)
        };
        let common = parts.iter().map(|p| level(p)).fold(f64::MAX, f64::min);
        let inward = strips.iter().zip([2, 3]);
        let common = inward
            .flat_map(|(row, side)| row.iter().map(move |p| (p, side)))
            .map(|(p, side)| over(p, side))
            .fold(common, f64::min);
        let mut bars: Vec<(M, bool)> = vec![];
        for row in &strips {
            for (i, p) in row.iter().enumerate() {
                let own = cross(p, [i > 0, i + 1 < row.len(), false, false], common);
                bars.extend(own.into_iter().map(|q| (q, false)));
                let neck = neck(p.part.at, p.part.face, common - BAR / 2.);
                bars.push((p.lay(&neck), true));
            }
        }
        if let [a, b] = &strips[..] {
            for &x in &joints {
                let (y, z) = (b[0].at[1], common - BAR);
                let bar = block(x - h, x + h, y, a[0].at[1], z, common);
                bars.push((bar, false));
            }
        }
        let all: Vec<_> = strips.iter().flatten().collect();
        let solids: Vec<M> = all.iter().map(|p| p.lay(&p.part.solid)).collect();
        let bare: Vec<M> = bars.iter().filter(|b| !b.1).map(|b| b.0.clone()).collect();
        let frame = union(&bars.into_iter().map(|b| b.0).collect::<Vec<_>>());
        let body = &union(&solids) + &frame;
        let low = body.bounding_box().context("an empty file")?.min()[2];
        let place = |p: &&Put| {
            let [x, y] = p.neck();
            [x, y, p.part.face]
        };
        Ok(Self {
            name: name.into(),
            parts: all.iter().map(|p| p.part.clone()).collect(),
            body: body.translate(0., 0., -low),
            solids,
            frame,
            bars: union(&bare),
            necks: all.iter().map(place).collect(),
        })
    }

    /// For the guide: a part turned in place, and the others on the bars.
    pub fn turned(&self, i: usize, by: f64) -> Meshes {
        let [x, y, _] = self.necks[i];
        let part = (self.solids[i].translate(-x, -y, 0.).rotate(0., 0., by)).translate(x, y, 0.);
        let rest = self.solids.iter().enumerate().filter(|s| s.0 != i);
        let mut all: Meshes = rest.map(|(k, q)| (format!("Cap/{k}"), q.into())).collect();
        all.insert("Bars".into(), (&self.frame).into());
        all.insert("Turned".into(), (&part).into());
        all
    }

    /// The frame without the neck of one part.
    fn others(&self, i: usize) -> M {
        let [x, y, z] = self.necks[i];
        let own = M::cylinder(1.5, 1.4, 1.4, 32, false).translate(x, y, z - 1.2);
        &self.frame - &own
    }

    /// The parts that hold together only by their necks, that come off by hand, and that stand on the bars until then.
    /// One line on the whole, or what is wrong.
    pub fn check(&self) -> Result<String> {
        let (name, n) = (&self.name, self.solids.len());
        ensure!(self.body.decompose().len() == 1, "{name}: not one body");
        let near = |i: usize| {
            let (q, label) = (&self.solids[i], &self.parts[i].name);
            let gap = self.others(i).min_gap(q, 1.);
            ensure!(
                gap > ASIDE - 0.02,
                "{name}: a bar only {gap:.2} from {label}"
            );
            let under = self.others(i).min_gap(&q.translate(0., 0., 0.02 - AIR), 1.);
            ensure!(under > 0., "{name}: a bar too close under {label}");
            let [x, y, face] = self.necks[i];
            ensure!(
                overlap(&thin([x, y], face), &self.bars) < 0.01,
                "{name}: a bar at the neck of {label}"
            );
            let meets = self.solids[..i].iter().any(|o| overlap(q, o) > 1e-6);
            ensure!(!meets, "{name}: {label} meets another part");
            Ok(())
        };
        (0..n).into_par_iter().try_for_each(near)?;
        let leans: Vec<_> = (0..n).into_par_iter().map(|i| self.lean(i)).collect();
        for (i, lean) in leans.iter().enumerate() {
            let light = self.solids[i].volume() < LIGHT;
            let most = if light { LEAN_LIGHT } else { LEAN };
            let label = &self.parts[i].name;
            ensure!(*lean < most, "{name}: {label} leans by {lean:.1} degrees");
        }
        let lean = leans.into_iter().fold(0., f64::max);
        let (turn, last) = self.free();
        ensure!(turn >= FREE, "{name}: {last} turns only by {turn} degrees");
        let air = self
            .parts
            .par_iter()
            .map(|p| p.air())
            .reduce(|| f64::MAX, f64::min);
        ensure!(
            air > AWAY,
            "{name}: only {air:.2} under what stays on a part"
        );
        let b = self.body.bounding_box().context("an empty file")?;
        let size = [0, 1, 2].map(|i| b.max()[i] - b.min()[i]);
        let volume = self.body.volume() / 1000.;
        Ok(format!(
            "{name}: {n} parts, {size:.1?} mm, {volume:.2} cm3, the least turn {turn:.0} and the most lean {lean:.1} degrees, air {air:.2}"
        ))
    }

    fn lean(&self, i: usize) -> f64 {
        use crate::map::Map;
        let [x, y, _] = self.necks[i];
        let b = self.solids[i].bounding_box().expect("a part");
        let far = [
            b.max()[0] - x,
            x - b.min()[0],
            b.max()[1] - y,
            y - b.min()[1],
        ];
        let half = far.into_iter().fold(0., f64::max) + 1.;
        let map = |q: &M| Map::new(&q.translate(-x, -y, 0.), half);
        let (part, frame) = (map(&self.solids[i]), map(&self.frame));
        let n = part.n;
        let meets = (0..n * n)
            .map(|k| [part.at(k % n), part.at(k / n), part.low[k] - frame.high[k]])
            .filter(|[x, y, gap]| x.hypot(*y) > 1.6 && (0. ..50.).contains(gap));
        crate::part::lean(&meets.collect::<Vec<_>>())
    }

    /// The least turn of a part, in degrees, if the freest is always taken first.
    fn free(&self) -> (f64, &str) {
        let turn = |i: usize, left: &[usize]| {
            let ([x, y, _], q) = (self.necks[i], &self.solids[i]);
            let beside = left
                .iter()
                .filter(|&&j| j != i)
                .map(|&j| self.solids[j].clone());
            let around: Vec<_> = beside.chain([self.others(i)]).collect();
            let around = union(&around);
            let free = |by: f64| {
                let q = q
                    .translate(-x, -y, 0.)
                    .rotate(0., 0., by)
                    .translate(x, y, 0.);
                overlap(&q, &around) < 0.01
            };
            let way = |s: f64| {
                (1..=15)
                    .map(|a| 2. * f64::from(a))
                    .take_while(|a| free(s * a))
                    .last()
            };
            way(1.).into_iter().chain(way(-1.)).fold(0., f64::max)
        };
        let mut left: Vec<usize> = (0..self.solids.len()).collect();
        let mut least = (f64::MAX, "");
        while !left.is_empty() {
            let turns: Vec<f64> = left.par_iter().map(|&i| turn(i, &left)).collect();
            let most = turns.iter().copied().fold(0., f64::max);
            if most < least.0 {
                let i = turns.iter().position(|&t| t == most).expect("one of them");
                least = (most, &self.parts[left[i]].name);
            }
            // All that have room enough come off now, and if none has, the freest.
            let enough = most.min(FREE);
            let mut turns = turns.iter();
            left.retain(|_| turns.next().is_some_and(|&t| t < enough));
        }
        least
    }
}
