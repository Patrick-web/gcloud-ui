//! Packs every written lesson in docs/courses into the program, so that a new file needs no other change.

use std::{env, fs, path::PathBuf};

fn main() {
    let courses = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("set by cargo")).join("../../docs/courses");
    println!("cargo:rerun-if-changed={}", courses.display());
    let mut files = vec![];
    for dir in fs::read_dir(&courses).expect("the folder of the courses").flatten() {
        let Ok(inside) = fs::read_dir(dir.path()) else {
            continue;
        };
        println!("cargo:rerun-if-changed={}", dir.path().display());
        for file in inside.flatten().map(|f| f.path()) {
            if file.extension().is_some_and(|e| e == "md") {
                let id = format!(
                    "{}/{}",
                    dir.file_name().to_string_lossy(),
                    file.file_stem().expect("a file has a name").to_string_lossy()
                );
                files.push((id, file));
            }
        }
    }
    files.sort();
    let mut code = String::from("&[\n");
    for (id, file) in files {
        println!("cargo:rerun-if-changed={}", file.display());
        code.push_str(&format!(
            "    ({id:?}, include_str!({:?})),\n",
            file.display().to_string()
        ));
    }
    code.push_str("]\n");
    let out = PathBuf::from(env::var("OUT_DIR").expect("set by cargo")).join("lessons.rs");
    fs::write(out, code).expect("a folder cargo made");
}
