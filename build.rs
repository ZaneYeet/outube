fn main() {
    println!("cargo:rerun-if-changed=assets/outube.rc");
    println!("cargo:rerun-if-changed=assets/outube.ico");
    #[cfg(target_os = "windows")]
    {
        let _ = embed_resource::compile("assets/outube.rc", embed_resource::NONE);
    }
}
