fn main() {
    // OH_Pasteboard (API 13+): the system clipboard over UDMF unified data.
    // Library names per the C API docs (oh_pasteboard.h / udmf.h): libpasteboard.so, libudmf.so.
    println!("cargo:rustc-link-lib=pasteboard");
    println!("cargo:rustc-link-lib=udmf");
}
