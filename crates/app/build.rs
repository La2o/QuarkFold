fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=../../assets/quarkfold.ico");
        println!("cargo:rerun-if-changed=quarkfold.rc");
        embed_resource::compile("quarkfold.rc", embed_resource::NONE)
            .manifest_required()
            .expect("Compile the Windows icon resource");
    }
}
