//! Lists the logo files, so that adding one to `web/logos` is all it takes to show it.
use std::{env, fs, path::Path};

fn main() {
    let dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../web/logos");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<String> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).filter(|f| f.ends_with(".png") || f.ends_with(".svg")).collect();
    files.sort();
    let rows: String = files.iter().map(|f| format!("({:?}, {f:?}), ", f.split('.').next().unwrap())).collect();
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("logos.rs"), format!("pub const LOGOS: &[(&str, &str)] = &[{rows}];")).unwrap();
}
