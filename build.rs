fn main() {
    println!("cargo:rerun-if-changed=assets");
    let mut res = winresource::WindowsResource::new();
    res.set_icon_with_id("assets/icon.ico", "1");
    res.set("ProductName", "Clawd").set("FileDescription", "Clawd desktop pet");
    if let Err(e) = res.compile() {
        println!("cargo:warning=no icon embedded: {e}");
    }
}
