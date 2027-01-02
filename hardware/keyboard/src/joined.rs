//! The caps of the Air keyboards in a few print files, see the crate `joined`.
use crate::keys::Key;
use anyhow::{Context, Result};
use cad::{block, switch, union};
use joined::{Group, Part, Under};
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
    Part::find(&format!("cap-{}", s.name), solid, s.edges, under, |_| true)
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

pub fn files(keys: &[Key]) -> Result<Vec<Group>> {
    rows(keys, &SHAPES, cap)
}
