//! A small print that hangs on a neck in a place nobody sees, and the stops under it that carry it until it is
//! turned off by hand.
use crate::map::{Map, NONE, STEP};
use anyhow::{Context, Result};
use cad::{M, loft};
use rayon::prelude::*;
use std::f64::consts::TAU;

/// Thinnest place of the neck. JLC3DP joins parts only by more than 1.5.
pub const NECK: f64 = 1.6;
const LONG: f64 = 1.2;
/// The neck gets this much thicker toward the bars, so that it breaks right under the part.
const TAPER: f64 = 0.06;
/// Flares at the bars and at the part: height, and how much wider the radius gets.
const FOOT: [f64; 2] = [0.8, 0.29];
const HEAD: [f64; 2] = [0.3, 0.2];
const HIGH: f64 = FOOT[0] + LONG + HEAD[0];
/// What stays at most under the part when it is taken off.
pub const REST: f64 = 0.5;

/// Air between the bars and the part, and round the neck.
pub const AIR: f64 = 0.4;
const ROUND: f64 = 0.45;
/// Width and height of a bar, and the width of one that only carries a stop.
pub const BAR: f64 = 3.0;
pub const ARM: f64 = 2.0;
/// A stop beside a hole in a wall is half as wide as this.
const WIDE: f64 = 4.6;
const STOP: f64 = 1.6;
/// Bars end so far inside a wall that is seen or touched.
pub const INSIDE: f64 = 1.7;
/// A part can be turned so far before it meets the bars, in degrees.
pub const TURN: i32 = 26;

/// Radius of the neck by its height over the foot.
pub fn radius(z: f64) -> f64 {
    let flare = |up: f64, [high, wide]: [f64; 2]| {
        let u = (up / high).clamp(0., 1.);
        wide * (1. - (1. - u * u).sqrt())
    };
    let down = ((FOOT[0] + LONG - z) / LONG).clamp(0., 1.);
    let flares = flare(FOOT[0] - z, FOOT) + flare(z - FOOT[0] - LONG, HEAD);
    NECK / 2. + TAPER * down + flares
}

/// A neck under the height `face`, on a post from `low`.
pub fn neck([x, y]: [f64; 2], face: f64, low: f64) -> M {
    const STEPS: usize = 12;
    let ring = |r: f64| {
        let points = (0..24).map(|i| (TAU * (f64::from(i) + 0.5) / 24.).sin_cos());
        points.map(|(s, c)| [r * c, r * s]).collect::<Vec<_>>()
    };
    let foot = face - HIGH;
    let mut rings = vec![(ring(radius(0.)), low)];
    rings.extend(
        (0..=STEPS)
            .map(|i| HIGH * i as f64 / STEPS as f64)
            .map(|z| (ring(radius(z)), foot + z)),
    );
    // A little into the part, whose face may slope.
    rings.push((ring(radius(HIGH)), face + 0.2));
    loft(&rings).translate(x, y, 0.)
}

/// The walls of a part: left, right, front, rear.
pub const SIDES: [char; 4] = ['l', 'r', 'f', 'b'];
/// The same as unit vectors.
pub const WAYS: [[f64; 2]; 4] = [[-1., 0.], [1., 0.], [0., -1.], [0., 1.]];

/// What stands still under a part in the keyboard, and how far the part goes down to it.
#[derive(Clone)]
pub struct Under {
    pub still: M,
    pub travel: f64,
}

pub struct Part {
    /// Name of its print file.
    pub name: String,
    pub under: Under,
    /// With the side down where the neck is, its middle near the origin.
    pub solid: M,
    /// Walls that are seen or touched in the finished keyboard, of "lrfb".
    pub seen: String,
    /// Place of the neck and height of the face it hangs from.
    pub at: [f64; 2],
    pub face: f64,
    /// How far it reaches to each side.
    pub reach: [f64; 4],
    below: Below,
}

/// Lowest point of a part over every place.
struct Below {
    map: Map,
    wider: Vec<f64>,
    /// While it turns round its neck.
    swept: Vec<f64>,
}

/// A stop under a part.
#[derive(Clone, Copy)]
pub struct Stop {
    /// Half its width, and from and to outward.
    pub half: f64,
    pub from: f64,
    pub to: f64,
    pub top: f64,
}
/// A field along one of the `WAYS`: half its width, from and to outward.
pub fn field(side: usize, half: f64, from: f64, to: f64) -> [f64; 4] {
    match side {
        0 => [-to, -from, -half, half],
        1 => [from, to, -half, half],
        2 => [-half, half, -to, -from],
        _ => [-half, half, from, to],
    }
}

impl Below {
    fn new(solid: &M, reach: [f64; 4]) -> Self {
        let map = Map::new(solid, (reach.into_iter().fold(0., f64::max) + 3.).ceil());
        let wider = map.wider();
        Self {
            map,
            wider,
            swept: vec![],
        }
    }
    fn swept(&self, at: [f64; 2]) -> Vec<f64> {
        let (map, n) = (&self.map, self.map.n);
        let turns: Vec<_> = (-TURN / 2..=TURN / 2)
            .map(|a| f64::from(2 * a).to_radians().sin_cos())
            .collect();
        let one = |k: usize| {
            let (x, y) = (map.at(k % n) - at[0], map.at(k / n) - at[1]);
            let low = |&(s, c): &(f64, f64)| {
                let place = [c * x - s * y + at[0], s * x + c * y + at[1]];
                let [i, j] = place.map(|v| ((v + map.half) / STEP).floor());
                let inside = [i, j].iter().all(|&i| i >= 0. && i < n as f64);
                if inside {
                    self.wider[i as usize + j as usize * n]
                } else {
                    NONE
                }
            };
            turns.iter().map(low).fold(NONE, f64::min)
        };
        (0..n * n).map(one).collect()
    }
    fn top(&self, swept: &[f64], field: [f64; 4]) -> f64 {
        let low = self.map.field(field, 0).map(|k| swept[k]);
        low.fold(NONE, f64::min) - AIR
    }
    /// Places of a stop where the part may come down on it, from the neck, with the way down to it. Without its border.
    fn meets(&self, at: [f64; 2], field: [f64; 4], top: f64) -> impl Iterator<Item = [f64; 3]> {
        let (map, n) = (&self.map, self.map.n);
        let place = move |k: usize| {
            [
                map.at(k % n) - at[0],
                map.at(k / n) - at[1],
                map.low[k] - top,
            ]
        };
        map.field(field, 1).map(place).filter(|p| p[2] < 20.)
    }
    /// The stop on one side that holds the part best. It ends at `end` at the latest.
    fn stop(&self, swept: &[f64], at: [f64; 2], side: usize, end: f64) -> Option<Stop> {
        let [u, v] = WAYS[side];
        let usual = if side < 2 { BAR } else { ARM } / 2.;
        let ends = (0..=((end - 2.4).max(0.) / STEP) as i32).map(|i| end - STEP * f64::from(i));
        let all = [usual, WIDE]
            .into_iter()
            .flat_map(|half| ends.clone().map(move |to| (half, to)));
        let rate = |(half, to): (f64, f64)| {
            let f = field(side, half, to - STOP, to);
            let top = self.top(swept, f);
            if top > 50. || to - u * at[0] - v * at[1] < 1. {
                return None;
            }
            let meets = self.meets(at, f, top);
            let lean = meets
                .map(|[x, y, gap]| gap / (u * x + v * y).max(0.1))
                .fold(9., f64::min);
            Some((
                lean + 1e-4 * half,
                Stop {
                    half,
                    from: to - STOP,
                    to,
                    top,
                },
            ))
        };
        let best = all.filter_map(rate).min_by(|a, b| a.0.total_cmp(&b.0));
        best.map(|b| b.1)
    }
    /// How far the part leans at most on its four stops, in degrees.
    fn lean(&self, at: [f64; 2], ends: [f64; 4]) -> f64 {
        let swept = self.swept(at);
        let stops =
            (0..4).filter_map(|side| Some((side, self.stop(&swept, at, side, ends[side])?)));
        let meets: Vec<_> = stops
            .flat_map(|(side, s)| self.meets(at, field(side, s.half, s.from, s.to), s.top))
            .collect();
        lean(&meets)
    }
}

/// How far a part leans at most, in degrees, until it stands on one of the places: from the neck, and the way down.
pub fn lean(meets: &[[f64; 3]]) -> f64 {
    let to = |i: i32| {
        let (s, c) = (f64::from(i) * 15.).to_radians().sin_cos();
        let outward = meets
            .iter()
            .map(|&[x, y, gap]| (c * x + s * y, gap))
            .filter(|m| m.0 > 0.4);
        outward
            .map(|(far, gap)| (gap / far).atan().to_degrees())
            .fold(90., f64::min)
    };
    (0..24).map(to).fold(0., f64::max)
}

fn reach(solid: &M) -> Result<[f64; 4]> {
    let b = solid.bounding_box().context("an empty part")?;
    let (min, max) = (b.min(), b.max());
    Ok([-min[0], max[0], -min[1], max[1]])
}
/// Where the bars end on each side.
fn ends(seen: &str, reach: [f64; 4]) -> [f64; 4] {
    [0, 1, 2, 3].map(|i| reach[i] - if seen.contains(SIDES[i]) { INSIDE } else { 0. })
}

impl Part {
    /// With its neck at a known place.
    pub fn at(
        name: &str,
        solid: M,
        seen: &str,
        under: Under,
        at: [f64; 2],
        face: f64,
    ) -> Result<Self> {
        let reach = reach(&solid)?;
        let mut below = Below::new(&solid, reach);
        below.swept = below.swept(at);
        Ok(Self {
            name: name.into(),
            under,
            solid,
            seen: seen.into(),
            at,
            face,
            reach,
            below,
        })
    }
    /// With its neck on the flat place that `allowed` has and where the part leans least.
    pub fn find(
        name: &str,
        solid: M,
        seen: &str,
        under: Under,
        allowed: impl Fn([f64; 2]) -> bool + Sync,
    ) -> Result<Self> {
        let reach = reach(&solid)?;
        let below = Below::new(&solid, reach);
        let map = &below.map;
        let still = Map::new(&under.still, map.half);
        let fits = |at: [f64; 2]| {
            let low = |r: f64| map.disc(at, r).map(|k| map.low[k]);
            let (least, most) =
                low(radius(HIGH)).fold((NONE, -NONE), |m, z| (m.0.min(z), m.1.max(z)));
            let post = low(radius(0.) + ROUND).fold(NONE, f64::min);
            if most - least > 0.12 || least > 50. || post < least - 0.9 {
                return None;
            }
            let high = still.disc(at, radius(HIGH) + 0.3).map(|k| still.high[k]);
            let air = least - REST - under.travel - high.fold(-NONE, f64::max);
            (air > 0.3).then_some((at, least))
        };
        let steps = |k: usize| {
            let n = (reach[2 * k].max(reach[2 * k + 1]) / 0.4) as i32;
            (-n..=n).map(|i| 0.4 * f64::from(i))
        };
        let places = steps(0).flat_map(|x| steps(1).map(move |y| [x, y]));
        let places: Vec<_> = places.filter(|&p| allowed(p)).collect();
        let ends = ends(seen, reach);
        let rate = |&at: &[f64; 2]| {
            let (at, face) = fits(at)?;
            Some((below.lean(at, ends) + 0.05 * at[0].hypot(at[1]), at, face))
        };
        let best = places
            .par_iter()
            .filter_map(rate)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let (_, at, face) = best.with_context(|| format!("{name}: no place for a neck"))?;
        Self::at(name, solid, seen, under, at, face)
    }
    pub fn sees(&self, side: usize) -> bool {
        self.seen.contains(SIDES[side])
    }
    /// How high a bar may stand in a field, so that the part keeps its air while it turns.
    pub fn top(&self, field: [f64; 4]) -> f64 {
        self.below.top(&self.below.swept, field)
    }
    pub fn stop(&self, side: usize) -> Option<Stop> {
        let end = ends(&self.seen, self.reach)[side];
        self.below.stop(&self.below.swept, self.at, side, end)
    }
    /// Least air under what may stay on the part, over the whole travel, straight and leaning to eight sides.
    pub fn air(&self) -> f64 {
        let r = radius(HIGH);
        let rest = M::cylinder(REST, r, r, 32, false);
        let rest = rest.translate(self.at[0], self.at[1], self.face - REST);
        let pose = |lean: i32| {
            let (turn, by) = (f64::from(lean) * 45., if lean == 8 { 0. } else { 1.5 });
            let q = rest
                .translate(0., 0., -self.face)
                .rotate(0., 0., -turn)
                .rotate(0., by, 0.);
            q.rotate(0., 0., turn).translate(0., 0., self.face)
        };
        let gap = |(lean, step): (i32, i32)| {
            let down = self.under.travel * f64::from(step) / 8.;
            pose(lean)
                .translate(0., 0., -down)
                .min_gap(&self.under.still, 3.)
        };
        let poses = (0..=8).flat_map(|lean| (0..=8).map(move |step| (lean, step)));
        poses.map(gap).fold(f64::MAX, f64::min)
    }
}
