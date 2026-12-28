fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=../assets/outube.ico");
        println!("cargo:rerun-if-changed=../assets/outube.rc");
        let _ = embed_resource::compile("../assets/outube.rc", embed_resource::NONE);
    }
}
