fn main() {
    println!("cargo:rerun-if-changed=assets/bram.ico");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        if let Some(sdk_dir) = find_windows_kits_bin_x64() {
            res.set_toolkit_path(&sdk_dir);
        }
        res.set_icon("assets/bram.ico");
        res.set("ProductName", "Bram Native — MONOLITH");
        res.set("FileDescription", "Bram Native — MONOLITH");
        res.set("CompanyName", "Bram");
        res.set("InternalName", "bram-native");
        res.set("OriginalFilename", "bram-native.exe");
        if let Err(err) = res.compile() {
            println!(
                "cargo:warning=Windows resource compiler (rc.exe) unavailable, skipping .ico embed: {err}"
            );
        }
    }
}

#[cfg(windows)]
fn find_windows_kits_bin_x64() -> Option<String> {
    let root = std::path::Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut dirs: Vec<std::path::PathBuf> = std::fs::read_dir(root)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path().join("x64")))
        .filter(|p| p.join("rc.exe").exists())
        .collect();
    dirs.sort();
    dirs.pop().map(|p| p.to_string_lossy().to_string())
}
