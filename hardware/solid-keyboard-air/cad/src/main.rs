//! cargo run --release -p solid-keyboard-air-cad -- prints | joined | check | check-joined | assembly | caps | guide | web
mod assembly;
mod case;
mod check;
mod guide;
mod holds;
mod places;
mod web;
use anyhow::{Result, ensure};
use cad::{M, union};
use clap::{Parser, Subcommand};
use keyboard::{
    covers::{self, BEAMS},
    joined::Small,
};
use std::path::{Path, PathBuf};

pub fn enclosure() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../enclosure")
}
pub fn stl(name: &str) -> PathBuf {
    enclosure().join("stl").join(format!("{name}.stl"))
}

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

#[derive(Parser)]
struct Args {
    /// Limit parallel CAD jobs (default: available cores).
    #[arg(long, global = true)]
    jobs: Option<std::num::NonZeroUsize>,
    #[command(subcommand)]
    job: Job,
}
#[derive(Subcommand)]
enum Job {
    /// Regenerate the published STL files.
    Prints,
    /// Check the print files and that no two parts of the case meet.
    Check,
    /// Check how it goes together, its screws, and the tables in ../manual.
    Assembly,
    /// Regenerate the print files with several small parts in one body.
    Joined,
    /// Check these files: that the parts hold and come off by hand.
    CheckJoined,
    /// Check the keycaps against the published deck and the covers.
    Caps,
    /// Prepare the drawings and 3D steps of the guides. Needs kicad-cli.
    Guide {
        /// Only the model, with nothing simplified, for the drawings with dimensions.
        #[arg(long)]
        exact: bool,
    },
    /// Prepare the website model for hardware/keyboard/web_model.py. Run after guide.
    Web,
}

/// The print files of the case in the desk frame. Keycaps, slider and covers are shared.
pub fn prints() -> Result<Vec<(String, M)>> {
    let frame = case::case().frame;
    let mut out = vec![];
    for (i, (name, beam)) in BEAMS.into_iter().enumerate() {
        let solid = case::build(0., beam)?;
        out.push((name.to_owned(), frame.world(&solid.deck)));
        if i == 0 {
            out.push(("base".into(), frame.world(&solid.base)));
            for (n, bay) in solid.bays.iter().enumerate() {
                out.push((format!("door-{}", n + 1), frame.world(&bay.door)));
            }
        }
    }
    Ok(out)
}

fn keys() -> Result<Vec<keyboard::keys::Key>> {
    keyboard::keys::keys(enclosure().join("keys.csv"))
}

/// Caps, covers, doors and slider in a few files.
fn joined_files() -> Result<Vec<joined::Group>> {
    let (case, keys) = (case::case(), keys()?);
    let solid = case::build(0.2, BEAMS[0].1)?;
    let covers = keys.iter().filter(|k| k.cover());
    let covers = covers.map(|k| (keyboard::prints::cover(k), k, covers::lid(k, None)));
    let doors = solid.bays.iter().enumerate();
    let doors = doors.map(|(i, bay)| (format!("door-{}", i + 1), bay));
    let others = solid.others.iter().filter(|p| !p.0.starts_with("cover "));
    let others: Vec<M> = others.map(|p| p.1.clone()).collect();
    let small = Small {
        case: &case,
        covers: covers.collect(),
        doors: doors.collect(),
        inside: &(&solid.base + &solid.deck) + &union(&others),
    };
    keyboard::joined::files(&keys, &[small])
}

fn main() -> Result<()> {
    let args = Args::parse();
    if let Some(n) = args.jobs {
        rayon::ThreadPoolBuilder::new()
            .num_threads(n.get())
            .build_global()?;
    }
    match args.job {
        Job::Prints => {
            std::fs::create_dir_all(enclosure().join("stl"))?;
            for (name, q) in prints()? {
                ensure!(
                    q.status().is_ok() && q.decompose().len() == 1,
                    "{name} is not one closed solid"
                );
                cad::write(stl(&name), &q)?;
                println!("{name:10} {:9.1} mm³", q.volume());
            }
            Ok(())
        }
        Job::Check => check::parts(),
        Job::Assembly => assembly::check(),
        Job::Caps => check::caps(),
        Job::Joined => joined::write(ROOT, &joined_files()?),
        Job::CheckJoined => joined::check(ROOT, &joined_files()?),
        Job::Guide { exact } => {
            if exact {
                cad::keep_exact();
            }
            guide::write()
        }
        Job::Web => web::write(),
    }
}
