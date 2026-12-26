//! Adapt rustc's x64 dlltool arguments to the LLVM librarian shipped with Rust.
use std::{env, fs, path::PathBuf, process::Command};

fn main() -> std::io::Result<()> {
    let args: Vec<_> = env::args_os().collect();
    let value = |key: &str| {
        let i = args
            .iter()
            .position(|v| v == key)
            .expect("missing dlltool flag");
        &args[i + 1]
    };
    assert_eq!(value("-m"), "i386:x86-64");
    let def = PathBuf::from(value("-d"));
    let out = PathBuf::from(value("-l"));
    let dll = value("-D").to_str().expect("invalid DLL name");
    let source = fs::read_to_string(&def)?;
    let input = def.with_extension("lld.def");
    if source.trim_start().starts_with("LIBRARY") {
        fs::write(&input, source)?;
    } else {
        fs::write(&input, format!("LIBRARY \"{dll}\"\n{source}"))?;
    }
    let status = Command::new(env!("VELOX_LLD"))
        .args(["-flavor", "link", "/lib", "/machine:x64"])
        .arg(format!("/def:{}", input.display()))
        .arg(format!("/out:{}", out.display()))
        .status()?;
    fs::remove_file(input)?;
    std::process::exit(status.code().unwrap_or(1))
}
