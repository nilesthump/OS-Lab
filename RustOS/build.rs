use std::{env, path::PathBuf, process::Command};
fn main() {
    for path in ["kernel.ld", "user/main.rs", "user/user.ld"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("user.elf");
    let result = Command::new(env::var_os("RUSTC").unwrap())
        .args([
            "--edition=2021",
            "--crate-name",
            "oslab_user",
            "--target",
            "riscv64gc-unknown-none-elf",
            "-Cpanic=abort",
            "-Copt-level=s",
            "-Clink-arg=-Tuser/user.ld",
            "-Cstrip=symbols",
            "user/main.rs",
            "-o",
        ])
        .arg(out)
        .status()
        .expect("run rustc for user image");
    assert!(result.success(), "user image compilation failed");
}
