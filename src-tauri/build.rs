use std::path::PathBuf;
use std::process::Command;

fn resolve_git_commit() -> String {
    println!("cargo:rerun-if-env-changed=ECKY_GIT_COMMIT");
    if let Ok(value) = std::env::var("ECKY_GIT_COMMIT") {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

    if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
        let git_dir = PathBuf::from(&manifest_dir).join("../.git");
        let head_path = git_dir.join("HEAD");
        if head_path.is_file() {
            println!("cargo:rerun-if-changed={}", head_path.display());
            if let Ok(head_contents) = std::fs::read_to_string(&head_path) {
                if let Some(reference) = head_contents.trim().strip_prefix("ref:") {
                    let ref_path = git_dir.join(reference.trim());
                    if ref_path.is_file() {
                        println!("cargo:rerun-if-changed={}", ref_path.display());
                    }
                    let packed_refs = git_dir.join("packed-refs");
                    if packed_refs.is_file() {
                        println!("cargo:rerun-if-changed={}", packed_refs.display());
                    }
                }
            }
        }
    }

    let output = Command::new("git")
        .args(["rev-parse", "--short=7", "HEAD"])
        .output();
    match output {
        Ok(out) if out.status.success() => {
            let sha = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !sha.is_empty() {
                return sha;
            }
        }
        _ => {}
    }

    "unknown".to_string()
}

fn main() {
    println!("cargo:rustc-env=ECKY_GIT_COMMIT={}", resolve_git_commit());
    tauri_build::build()
}
