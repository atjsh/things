//! The caps, covers, doors and sliders of the Air keyboards in a few print files, see the crate `joined`.
use crate::{Case, bay::Bay, board, covers, keys::Key, prints::SLIDER};
use anyhow::{Context, Result};
use cad::{M, block, switch, union};
use joined::{Group, HIDDEN, Hold, Part, Under};
use keycaps::{SHAPES, SLOTS, Shape};
use rayon::prelude::*;
use std::sync::Arc;

/// Wider caps are long enough to be printed alone.
pub const WIDEST: f64 = 3.;
/// Travel of the switch with its tolerance.
const TRAVEL: f64 = 3.05;

/// The neck hangs from the roof beside the seat of the stem.
fn cap(s: &Shape) -> Result<Part> {
    let mut still = vec![switch::housing(90.).translate(s.dx, s.dy, 0.)];
    // Where a stabiliser stands.
    let stands = s.stems.into_iter().flatten();
    still.extend(stands.map(|x| block(x - 5., x + 5., s.dy - 9., s.dy + 9., 0., 9.)));
    let under = Under {
        still: union(&still),
        travel: TRAVEL,
    };
    let solid = keycaps::build(s, SLOTS[0].1);
    Part::find(
        &format!("cap-{}", s.name),
        solid,
        s.edges,
        under,
        Hold::Middle,
        |_| true,
    )
}

/// All but the widest caps of a keyboard by key, each made once from its shape. A keyboard with the same table has the
/// same files.
pub fn rows(keys: &[Key], shapes: &[Shape], cap: fn(&Shape) -> Result<Part>) -> Result<Vec<Group>> {
    let keys = keys.iter().filter(|k| !k.cover() && k.span < WIDEST);
    let keys: Vec<_> = keys.collect();
    let used = shapes
        .par_iter()
        .filter(|s| keys.iter().any(|k| k.cap == s.name));
    let parts = used.map(|s| Ok((s.name, Arc::new(cap(s)?))));
    let parts: Vec<_> = parts.collect::<Result<_>>()?;
    let part = |name: &str| {
        let found = parts.iter().find(|p| p.0 == name);
        found
            .map(|p| p.1.clone())
            .with_context(|| format!("No cap {name}"))
    };
    let keys = keys.iter().map(|k| Ok((k.id.clone(), part(&k.cap)?)));
    joined::rows(keys.collect::<Result<Vec<_>>>()?)
}

/// What one case adds to the caps, in its key frame.
pub struct Small<'a> {
    pub case: &'a Case,
    /// The covers with the names of their prints.
    pub covers: Vec<(String, &'a Key, M)>,
    /// The doors with the names of their prints.
    pub doors: Vec<(String, &'a Bay)>,
    /// Everything that is in the case before the covers and the doors.
    pub inside: M,
}

/// The neck hangs from the roof. What stays of it has to pass over everything on the way in.
fn cover(name: &str, key: &Key, lid: &M, inside: &M) -> Result<Part> {
    let b = lid.bounding_box().context("no cover")?;
    let ([x, y, z], [x2, y2, z2]) = (b.min(), b.max());
    let [u, v] = covers::way(key).map(|w| w * covers::SLIDE);
    let near = [x - u.abs(), x2 + u.abs(), y - v.abs(), y2 + v.abs()];
    let near = inside ^ &block(near[0], near[1], near[2], near[3], z - 3., z2);
    let steps = (0..=12).map(|i| f64::from(i) / 12.);
    let passed: Vec<_> = steps.map(|t| near.translate(t * u, t * v, 0.)).collect();
    let passed = &union(&passed) ^ &block(x, x2, y, y2, z - 3., z2);
    let middle = |q: &M| q.translate(-(x + x2) / 2., -(y + y2) / 2., -(z + z2) / 2.);
    // The narrowest ones have no room under their roof. They lie on the open side that the keys hide, and the neck
    // stands in their slot on the inside of the outer wall, a little deeper because of the catch.
    if x2 - x < 5. {
        let turn = if key.edges.contains('l') { 90. } else { -90. };
        let lay = |q: &M| middle(q).rotate(0., turn, 0.);
        let at = [(SLOT - (z + z2) / 2.) * f64::signum(turn), 0.];
        return Part::recessed(name, &lay(lid), Some(&lay(&passed)), at, 0.25);
    }
    let under = Under {
        still: middle(&passed),
        travel: 0.,
    };
    let lid = middle(lid);
    let roof = ROOF - (z + z2) / 2.;
    let clear = |at: [f64; 2]| (&lid ^ &joined::square(at, roof)).is_empty();
    Part::find(name, lid.clone(), &key.edges, under, Hold::Beside, clear)
}
/// The inside of the roof of a cover.
const ROOF: f64 = 8.0;
/// Middle of the height of the slot in the narrowest covers.
const SLOT: f64 = 6.1;

/// The slider, held beside its slot, where it runs along the inside of the rear wall.
fn slider() -> Result<Part> {
    let q = board::slider_print().rotate(90., 0., 0.);
    Part::recessed(SLIDER, &q, None, [3.4, -2.8], HIDDEN)
}

pub fn files(keys: &[Key], small: &[Small]) -> Result<Vec<Group>> {
    let (mut lids, mut doors) = (vec![], vec![]);
    for s in small {
        for (name, key, lid) in &s.covers {
            lids.push(Arc::new(cover(name, key, lid, &s.inside)?));
        }
        let inside = s.case.frame.world(&s.inside);
        for (name, bay) in &s.doors {
            let part = Arc::new(Part::door(name, &s.case.frame.world(&bay.door), &inside)?);
            doors.extend(std::iter::repeat_n(part, joined::count(name)));
        }
    }
    doors.extend(std::iter::repeat_n(Arc::new(slider()?), small.len()));
    let mut files = rows(keys, &SHAPES, cap)?;
    files.extend(joined::small(lids, doors)?);
    Ok(files)
}
