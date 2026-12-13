use std::path::PathBuf;
use std::process::Command;

fn main() {
    napi_build_ohos::setup();

    // M3: egui CJK 回退字体（Noto Sans SC 子集，OFL 许可，见 FONTS-OFL.txt）。
    // src/lib.rs 的 include_bytes! 在 build.rs 之后展开，因此这里下载的文件
    // 会在 rustc 编译 crate 前就位。CI runner（ubuntu-latest）网络畅通；
    // raw.githubusercontent.com 在构建机上可达。
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let font_path = manifest_dir.join("src").join("NotoSansSC-Regular.otf");
    if !font_path.exists() {
        const FONT_URL: &str = "https://github.com/notofonts/noto-cjk/raw/main/Sans/SubsetOTF/SC/NotoSansSC-Regular.otf";
        let status = Command::new("curl")
            .args(["-fL", "--retry", "3", "--retry-delay", "5", "-o"])
            .arg(&font_path)
            .arg(FONT_URL)
            .status()
            .unwrap_or_else(|err| panic!("failed to run curl to fetch the CJK font: {err}"));
        if !status.success() {
            panic!("failed to download the CJK font from {FONT_URL}");
        }
    }

    println!("cargo:rerun-if-changed=build.rs");
}
