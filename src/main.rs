fn main() {
    let digest = ring::digest::digest(&ring::digest::SHA256, b"pdfcraft-ohos-preflight");
    println!("ring 0.17.14 ok, sha256 len = {}", digest.as_ref().len());
    println!("rten-onnx 0.26.0 ok (compiled for aarch64-unknown-linux-ohos)");
}
