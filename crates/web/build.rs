//! Lists the clubs with a crest. A logo in `web/logos` counts once `python tools/crests.py` has made its small pictures.
use std::{env, fs, path::Path};

fn main() {
    let web = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../web");
    let names = |folder: &str, ending: &str| -> Vec<String> {
        let dir = web.join(folder);
        println!("cargo:rerun-if-changed={}", dir.display());
        let mut all: Vec<String> = fs::read_dir(dir).unwrap().filter_map(|e| e.unwrap().file_name().to_str()?.strip_suffix(ending).map(String::from)).collect();
        all.sort();
        all
    };
    let (logos, small, large) = (names("logos", ".png"), names("crests", "-s.webp"), names("crests", ".webp"));
    if let Some(id) = logos.iter().find(|id| !small.contains(id) || !large.contains(id)) {
        panic!("web/crests has no pictures of {id}. Run: python tools/crests.py");
    }
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("logos.rs"), format!("pub const LOGOS: &[&str] = &{small:?};")).unwrap();
}
