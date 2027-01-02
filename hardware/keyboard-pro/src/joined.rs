//! The caps, doors and sliders of a keyboard in a few print files, see the crate `joined`.
use crate::{
    Design,
    caps::{self, SLOTS},
    case::{self, GROW, Unit},
    check, mx,
};
use anyhow::Result;
use cad::{M, block, union};
use joined::{Group, HIDDEN, Hold, Part, REST, Under};
use keyboard::prints::SLIDER;
use keycaps::Shape;
use rayon::prelude::*;
use std::sync::Arc;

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
    Part::at(
        &format!("cap-{}", s.name),
        solid,
        s.edges,
        under,
        at,
        face,
        Hold::Middle,
    )
}

pub fn files(designs: &[&Design]) -> Result<Vec<Group>> {
    let keys = designs
        .iter()
        .map(|d| d.keys())
        .collect::<Result<Vec<_>>>()?;
    let keys: Vec<_> = keys.into_iter().flatten().collect();
    let mut files = keyboard::joined::rows(&keys, &caps::SHAPES, cap)?;
    let units = designs
        .par_iter()
        .map(|d| case::build(d))
        .collect::<Result<Vec<_>>>()?;
    let small = units.iter().map(doors).collect::<Result<Vec<_>>>()?;
    let sliders = units.iter().map(|u| Ok(Arc::new(slider(u)?)));
    let mut small: Vec<_> = small.into_iter().flatten().collect();
    small.extend(sliders.collect::<Result<Vec<_>>>()?);
    files.extend(joined::small(vec![], small)?);
    Ok(files)
}

/// The doors of one case, as many as it needs of each print.
fn doors(u: &Unit) -> Result<Vec<Arc<Part>>> {
    let frame = u.site.case.frame;
    let inside: Vec<M> = check::parts(u)
        .into_iter()
        .filter(|p| p.0 != "doors")
        .map(|p| p.1)
        .collect();
    let inside = frame.world(&union(&inside));
    let mut all = vec![];
    for (name, bay) in u.site.design.doors.iter().zip(&u.site.bays) {
        if let Some(name) = name {
            let name = format!("{}{name}", u.site.design.prefix);
            let part = Arc::new(Part::door(&name, &frame.world(&bay.door), &inside)?);
            all.extend(std::iter::repeat_n(part, joined::count(&name)));
        }
    }
    Ok(all)
}
/// The slider, held behind its knob.
fn slider(u: &Unit) -> Result<Part> {
    let q = u.site.case.frame.to_floor(&u.slider).rotate(90., 0., 0.);
    let at = [u.site.design.switch - 0.75, 0.2 - keyboard::PORT_Z];
    Part::recessed(SLIDER, &q, None, at, HIDDEN)
}
