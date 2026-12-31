use std::fs;
use std::path::Path;

fn collect(root: &Path, dir: &Path, entries: &mut Vec<String>) {
    for entry in fs::read_dir(dir).expect("read bundled skills") {
        let entry = entry.expect("read bundle entry");
        let path = entry.path();
        let kind = entry.file_type().expect("read bundle file type");
        assert!(!kind.is_symlink(), "bundle cannot contain symlinks");
        if kind.is_dir() {
            collect(root, &path, entries);
        } else if kind.is_file() {
            entries.push(
                path.strip_prefix(root)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/"),
            );
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=bundles");
    let root = Path::new("bundles/skills");
    let mut files = Vec::new();
    collect(root, root, &mut files);
    files.sort();
    let mut generated = String::from("static FILES: &[(&str, &[u8])] = &[\n");
    for file in files {
        generated.push_str(&format!(
            "({file:?}, include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/bundles/skills/{file}\"))),\n"
        ));
    }
    generated.push_str("];\n");
    let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    fs::write(output.join("bundle_files.rs"), generated).expect("write embedded bundle index");
}
