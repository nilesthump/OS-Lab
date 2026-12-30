use std::{env, path::PathBuf, process::Command};
fn main() {
    for path in [
        "kernel.ld",
        "user/main.rs",
        "user/experiments.rs",
        "user/user.ld",
        "user/dynamic_lib.rs",
        "user/dynamic_main.rs",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let out = dir.join("user.elf");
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
    dynamic(&dir);
}

// The bare-metal target does not supply a C runtime, a sysroot loader, or
// a host cross linker. Rust emits two PIC objects, then its bundled LLD
// produces an ELF shared library and a separate, dependent PIE.
fn dynamic(dir: &std::path::Path) {
    let rustc = env::var_os("RUSTC").unwrap();
    let sysroot = Command::new(&rustc)
        .args(["--print", "sysroot"])
        .output()
        .expect("rustc sysroot");
    assert!(sysroot.status.success(), "cannot query sysroot");
    let lld = PathBuf::from(String::from_utf8(sysroot.stdout).unwrap().trim())
        .join("lib/rustlib")
        .join(env::var_os("HOST").unwrap())
        .join("bin")
        .join(format!("rust-lld{}", env::consts::EXE_SUFFIX));
    let object = |name: &str| {
        let path = dir.join(format!("{name}.o"));
        let status = Command::new(&rustc)
            .args([
                "--edition=2021",
                "--target=riscv64gc-unknown-none-elf",
                "--crate-type=lib",
                "--emit=obj",
                "-Copt-level=s",
                "-Cpanic=abort",
                "-Crelocation-model=pic",
            ])
            .arg(format!("user/{name}.rs"))
            .arg("-o")
            .arg(&path)
            .status()
            .expect("compile PIC object");
        assert!(status.success(), "failed to compile {name}");
        path
    };
    let linker = || {
        let mut cmd = Command::new(&lld);
        cmd.args([
            "-flavor",
            "gnu",
            "-m",
            "elf64lriscv",
            "--hash-style=sysv",
            "-z",
            "now",
            "-z",
            "max-page-size=4096",
            "--no-relax",
            "--no-undefined",
            "--no-dynamic-linker",
            "--strip-all",
        ]);
        cmd
    };
    let lib = dir.join("liblesson.so");
    let status = linker()
        .args(["-shared", "-soname", "liblesson.so"])
        .arg(object("dynamic_lib"))
        .arg("-o")
        .arg(&lib)
        .status()
        .expect("link shared object");
    assert!(status.success(), "shared object link failed");
    let status = linker()
        .args(["-pie", "-e", "_start"])
        .arg(object("dynamic_main"))
        .arg(&lib)
        .arg("-o")
        .arg(dir.join("dynhello"))
        .status()
        .expect("link PIE");
    assert!(status.success(), "PIE link failed");
}
