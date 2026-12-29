fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=../../assets/quarkfold.ico");
        for name in [
            "qfold", "zip", "7z", "rar", "cab", "tar", "package", "comic",
        ] {
            println!("cargo:rerun-if-changed=../../assets/types/{name}.ico");
        }
        println!("cargo:rerun-if-changed=quarkfold.rc");
        embed_resource::compile("quarkfold.rc", embed_resource::NONE)
            .manifest_required()
            .expect("Compile the Windows icon resource");
    }
}
