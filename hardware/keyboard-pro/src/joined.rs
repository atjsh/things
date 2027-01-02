//! The caps of a keyboard in a few print files, see the crate `joined`.
use crate::{
    Design,
    caps::{self, SLOTS},
    case::GROW,
    mx,
};
use anyhow::Result;
use cad::{M, block};
use joined::{Group, Part, REST, Under};
use keycaps::Shape;

/// The neck stands on one quarter of the post of the stem. That ends a little higher and is filled out to a corner.
fn cap(s: &Shape) -> Result<Part> {
    let aside = match s.edges {
        e if e.contains('l') => GROW / 2.,
        e if e.contains('r') => -GROW / 2.,
        _ => 0.,
    };
    let stem = [s.dx + aside, s.dy];
    let (from, slot) = (1.70, SLOTS[0].1);
    // The quarter nearest to the middle of the cap.
    let way = stem.map(|v| if v > 0. { -1. } else { 1. });
    let at = [0, 1].map(|i| stem[i] + way[i] * from);
    let low = mx::HOUSING + 0.15;
    let face = low + REST;
    let quarter = |z: f64, top: f64| {
        let side = |i: usize| [slot / 2., 3.].map(|v| stem[i] + way[i] * v);
        let ([x, x2], [y, y2]) = (side(0), side(1));
        block(x.min(x2), x.max(x2), y.min(y2), y.max(y2), z, top)
    };
    let pad = M::cylinder(4.3, 1., 1., 48, false).translate(at[0], at[1], face);
    let solid = &(&caps::build(s, slot) - &quarter(low - 1., face)) + &(&pad ^ &quarter(0., 30.));
    // The housing of the switch, also of a make that is larger.
    let collar = block(-3.5, 3.5, -2.9, 2.9, mx::PLATE, 20.);
    let housing = &mx::housing() + &(&mx::upper([0.2, 0.3]) - &collar);
    let under = Under {
        still: housing.translate(stem[0], stem[1], 0.),
        travel: mx::TRAVEL + 0.15,
    };
    Part::at(&format!("cap-{}", s.name), solid, s.edges, under, at, face)
}

pub fn files(designs: &[&Design]) -> Result<Vec<Group>> {
    let keys = designs
        .iter()
        .map(|d| d.keys())
        .collect::<Result<Vec<_>>>()?;
    let keys: Vec<_> = keys.into_iter().flatten().collect();
    keyboard::joined::rows(&keys, &caps::SHAPES, cap)
}
