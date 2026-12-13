use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-env-changed=OPENISLAND_RELEASE_REPO");
    if let Ok(repo) = env::var("OPENISLAND_RELEASE_REPO") {
        assert!(
            repo.split('/').count() == 2
                && repo.split('/').all(|s| !s.is_empty()
                    && !s.starts_with('.')
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))),
            "Expected GitHub owner/repository"
        );
    }
    println!("cargo:rerun-if-changed=../installer/setup.ico");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let script = out.join("icon.rc");
    let res = out.join("icon.res");
    fs::write(&script, "1 ICON \"../installer/setup.ico\"\n").unwrap();
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let rc = fs::read_dir(sdk)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join("x64/rc.exe"))
        .filter(|path| path.is_file())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    let status = Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg(script)
        .status()
        .expect("Install the Windows SDK resource compiler");
    assert!(status.success(), "Failed to embed Fold icon");
    println!("cargo:rustc-link-arg-bins={}", res.display());
}
