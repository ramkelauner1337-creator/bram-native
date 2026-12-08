fn main() {
    println!("cargo:rerun-if-env-changed=VITE_SUPABASE_URL");
    println!("cargo:rerun-if-env-changed=VITE_SUPABASE_PUBLISHABLE_KEY");
    if let Ok(url) = std::env::var("VITE_SUPABASE_URL") {
        println!("cargo:rustc-env=BRAM_EMBED_SUPABASE_URL={url}");
    }
    if let Ok(key) = std::env::var("VITE_SUPABASE_PUBLISHABLE_KEY") {
        println!("cargo:rustc-env=BRAM_EMBED_SUPABASE_KEY={key}");
    }
    slint_build::compile("ui/app.slint").unwrap();
}
