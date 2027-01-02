//! Caps, covers, doors and sliders of both halves in a few print files.
use crate::case::*;
use anyhow::Result;
use cad::{M, union};
use joined::Group;
use keyboard::{board, joined::Small, prints};
use rayon::prelude::*;

pub fn files() -> Result<Vec<Group>> {
    let halves: Vec<_> = [0, 1].into_par_iter().map(half).collect();
    let cases = [0, 1].map(case);
    let small = |r: usize| {
        let (case, half) = (&cases[r], &halves[r]);
        let (pcb, bodies, solder) = board::carrier(case, r == 1, shift(r));
        let own = [&half.base, &half.deck, &pcb, &solder];
        let cells = half.bays.iter();
        let cells = cells.flat_map(|b| [&b.holder, &b.coin, &b.wire, &b.screw, &b.nut]);
        let inside = own.into_iter().chain(half.parts.values()).chain(cells);
        let inside: Vec<M> = inside.chain(bodies.values()).cloned().collect();
        let covers = rows(r).filter(|k| k.cover());
        let covers = covers.map(|k| {
            let own = || format!("cover-{}", k.id);
            let name = if k.cap.is_empty() {
                own()
            } else {
                prints::cover(k)
            };
            (name, k, lid(k))
        });
        let doors = match r {
            0 => vec![("left-door-1", 0), ("left-door-2-x2", 1)],
            _ => vec![("right-door-2", 1)],
        };
        let doors = doors
            .into_iter()
            .map(|(name, i)| (name.into(), &half.bays[i]));
        Small {
            case,
            covers: covers.collect(),
            doors: doors.collect(),
            inside: union(&inside),
        }
    };
    keyboard::joined::files(&KEYS, &[0, 1].map(small))
}
