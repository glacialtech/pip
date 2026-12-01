fn main() {
    let root = std::path::Path::new("../frontend/skills")
        .canonicalize()
        .expect("bundled skills");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut files = Vec::new();
    collect_markdown(&root, &mut files);
    files.sort();
    let mut generated = String::from("pub static BUNDLED: &[(&str, &str)] = &[\n");
    for file in files {
        let key = file
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        generated.push_str(&format!("({:?}, include_str!({:?})),\n", key, file));
    }
    generated.push_str("];\n");
    let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(output.join("bundled_skills.rs"), generated).expect("write embedded skills");
    let renderer = std::path::Path::new("../frontend/renderer")
        .canonicalize()
        .expect("frontend renderer");
    emit_rerun_tree(&renderer);
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/icon.png");
    tauri_build::build();
}

fn emit_rerun_tree(dir: &std::path::Path) {
    println!("cargo:rerun-if-changed={}", dir.display());
    for entry in std::fs::read_dir(dir).expect("read frontend renderer") {
        let entry = entry.expect("renderer entry");
        let path = entry.path();
        if entry.file_type().expect("renderer file type").is_dir() {
            emit_rerun_tree(&path);
        } else {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
}

fn collect_markdown(dir: &std::path::Path, files: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read bundled skills") {
        let entry = entry.expect("skill entry");
        let kind = entry.file_type().expect("skill file type");
        if kind.is_dir() {
            collect_markdown(&entry.path(), files);
        } else if kind.is_file() && entry.path().extension().is_some_and(|ext| ext == "md") {
            files.push(entry.path());
        }
    }
}
