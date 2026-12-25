// On Windows the app brings Microsoft's C++ runtime for llama.cpp's server: its releases need it, and a freshly installed
// Windows does not have it (`llama::RUNTIME`). It comes from the Visual Studio Build Tools that build the app.
use std::path::{Path, PathBuf};

const FILES: [&str; 3] = ["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=VCToolsRedistDir");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let arch = if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("aarch64") { "arm64" } else { "x64" };
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let from = runtime(arch);
    if from.is_none() {
        let missing = format!("no Visual C++ runtime for {arch} in the Visual Studio Build Tools");
        assert!(std::env::var_os("CI").is_none(), "{missing}");
        println!("cargo:warning={missing}: built-in summaries only run where Windows already has it");
    }
    for file in FILES {
        // Empty where there is none: the server then takes what Windows has.
        let bytes = from.as_ref().and_then(|dir| std::fs::read(dir.join(file)).ok()).unwrap_or_default();
        std::fs::write(out.join(file), bytes).unwrap();
    }
}

/// The newest `VC\Redist\MSVC\<version>\<arch>\Microsoft.VC<n>.CRT`.
fn runtime(arch: &str) -> Option<PathBuf> {
    let versions = match std::env::var_os("VCToolsRedistDir") {
        Some(dir) => vec![PathBuf::from(dir)],
        // …\VC\Tools\MSVC\<version>\bin\Host<arch>\<arch>\cl.exe
        None => folders(&find_msvc_tools::find_tool(arch, "cl.exe")?.path().ancestors().nth(7)?.join("Redist").join("MSVC")),
    };
    versions.iter().rev().flat_map(|v| folders(&v.join(arch))).find(|d| d.to_string_lossy().ends_with(".CRT") && d.join(FILES[0]).is_file())
}

fn folders(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    found.sort();
    found
}
