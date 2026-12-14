fn main() {
    napi_build_ohos::setup();
    println!("cargo:rerun-if-changed=build.rs");
}
