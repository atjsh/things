//! Small prints joined to one body, because printing services charge a least price for each file. Every part hangs on
//! one thin neck in a place nobody sees and comes off with a turn of the hand. Here is only what holds them; the parts
//! and the places of their necks are with the keyboards.
mod group;
mod map;
mod part;
use anyhow::{Context, Result, ensure};
pub use group::Group;
pub use part::{Part, REST, Under};
use rayon::prelude::*;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

/// The files of a keyboard from its parts by key, as `L21` for the left half, row 2. Each row of a half is one file. The
/// short front rows of both halves go together.
pub fn rows(parts: impl IntoIterator<Item = (String, Arc<Part>)>) -> Result<Vec<Group>> {
    let mut rows: Vec<(String, Vec<Arc<Part>>)> = vec![];
    for (id, part) in parts {
        let name = match (&id[..1], &id[1..2]) {
            (_, "4") => "caps-front".to_owned(),
            ("L", row) => format!("caps-left-{row}"),
            (_, row) => format!("caps-right-{row}"),
        };
        match rows.iter_mut().find(|r| r.0 == name) {
            Some(row) => row.1.push(part),
            None => rows.push((name, vec![part])),
        }
    }
    rows.par_iter()
        .map(|(name, parts)| Group::new(name, parts))
        .collect()
}

fn path(root: &str, name: &str) -> PathBuf {
    Path::new(root)
        .join("enclosure/joined")
        .join(format!("{name}.stl"))
}

/// What is in each file, for the website.
fn list(files: &[Group]) -> Result<String> {
    let names = |f: &Group| f.parts.iter().map(|p| p.name.clone()).collect();
    let all: BTreeMap<&str, Vec<String>> = files.iter().map(|f| (&*f.name, names(f))).collect();
    Ok(serde_json::to_string_pretty(&all)? + "\n")
}

/// Writes the files of a keyboard into the folder `joined` of its enclosure.
pub fn write(root: &str, files: &[Group]) -> Result<()> {
    std::fs::create_dir_all(path(root, "").with_file_name(""))?;
    for f in files {
        cad::write(path(root, &f.name), &f.body)?;
        println!(
            "{:14} {:2} parts {:8.1} mm³",
            f.name,
            f.parts.len(),
            f.body.volume()
        );
    }
    std::fs::write(path(root, "parts").with_extension("json"), list(files)?)?;
    // The drawing of the guides is that of the Split Keyboard Pro.
    let shown = files.iter().find(|f| f.name == "caps-left-2");
    let shown = shown.context("no row for the drawing")?;
    let model = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../var/manual/joined.glb");
    std::fs::create_dir_all(model.with_file_name(""))?;
    cad::glb::write(&model, &shown.turned(shown.parts.len() - 1, 18.))
}

/// The published files are current, each is one body, holds its parts and lets them come off by hand.
pub fn check(root: &str, files: &[Group]) -> Result<()> {
    let old = std::fs::read_to_string(path(root, "parts").with_extension("json"))?;
    ensure!(old == list(files)?, "{root}: parts.json is not current");
    for f in files {
        println!("{}", f.check()?);
        let path = path(root, &f.name);
        let old = cad::read(&path)?;
        let apart = (&old - &f.body).volume().abs() + (&f.body - &old).volume().abs();
        ensure!(
            apart < 0.05,
            "{} is not current: {apart:.3} mm³ apart",
            path.display()
        );
        cad::walls::shell(&path)?;
    }
    Ok(())
}
