//! The caps, doors and sliders of a keyboard in a few print files, see the crate `joined`.
use crate::{
    Design,
    case::{self, Unit},
    check, frame,
    prints::shared_cap,
    stack::*,
};
use anyhow::{Context, Result};
use cad::{M, block, union};
use joined::{Group, HIDDEN, Hold, Part, Under};
use keyboard::{joined::WIDEST, prints::SLIDER};
use rayon::prelude::*;
use std::sync::Arc;

/// The neck stands in the ring that presses the dome, so far from its middle at most.
const RING: f64 = 1.;
/// Highest part of a dome over the sheet, a cone.
const DOME: [f64; 3] = [4.2, 4.6, 2.7];

/// The caps of one board by key.
fn caps(u: &Unit) -> Result<Vec<(String, Arc<Part>)>> {
    let (site, mut kinds) = (&u.site, vec![]);
    for (k, (_, q, own)) in site.real().zip(&u.caps).filter(|k| k.0.span < WIDEST) {
        let own_file = || format!("{}cap-{}", site.design.prefix, k.id);
        let name = shared_cap(&site.cap(k), *own).unwrap_or_else(own_file);
        kinds.push((k, name, q));
    }
    let one = |(k, name, q): &(&keyboard::keys::Key, String, &M)| {
        let [x, y] = site.design.dome(k);
        let [low, wide, narrow] = DOME;
        let dome = M::cylinder(low, wide, narrow, 48, false).translate(x, y, SHEET_TOP);
        let tube = &u.deck ^ &block(x - 8., x + 8., y - 8., y + 8., -9., 30.);
        let under = Under {
            still: (&tube + &dome).translate(-k.x, -k.y, 0.),
            travel: STROKE,
        };
        let inside = |[a, b]: [f64; 2]| (a + k.x - x).hypot(b + k.y - y) < RING;
        let part = Part::find(
            name,
            q.translate(-k.x, -k.y, 0.),
            &k.edges,
            under,
            Hold::Middle,
            inside,
        )?;
        Ok((k.id.clone(), Arc::new(part)))
    };
    kinds.par_iter().map(one).collect()
}

fn doors(u: &Unit) -> Result<Vec<Arc<Part>>> {
    let inside: Vec<M> = check::fixed(u)
        .into_iter()
        .filter(|p| !p.0.starts_with("door "))
        .map(|p| p.1)
        .collect();
    let inside = frame().world(&union(&inside));
    let one = |(cell, door): (&crate::Cell, &M)| {
        let name = if cell.side < 0. {
            "door-left"
        } else {
            "door-right"
        };
        Ok(Arc::new(Part::door(name, &frame().world(door), &inside)?))
    };
    u.site
        .design
        .cells()
        .iter()
        .zip(&u.doors)
        .map(one)
        .collect()
}
/// The slider, held behind its knob.
fn slider() -> Result<Part> {
    let q = case::slider(0.).rotate(90., 0., 0.);
    let rear = q.bounding_box().context("no slider")?.max()[1];
    Part::recessed(SLIDER, &q, None, [0., rear - 1.9], HIDDEN)
}

pub fn files(designs: &[&Design]) -> Result<Vec<Group>> {
    let units = designs
        .par_iter()
        .map(|d| case::build(d))
        .collect::<Result<Vec<_>>>()?;
    let keys = units.iter().map(caps).collect::<Result<Vec<_>>>()?;
    let mut files = joined::rows(keys.into_iter().flatten())?;
    let doors = units.iter().map(doors).collect::<Result<Vec<_>>>()?;
    let mut small: Vec<_> = doors.into_iter().flatten().collect();
    if !small.is_empty() {
        small.extend(std::iter::repeat_n(Arc::new(slider()?), units.len()));
    }
    files.extend(joined::small(vec![], small)?);
    Ok(files)
}
