fn main() {
    let icon = "../mtr-oudia-gpui/assets/icon.ico";
    println!("cargo:rerun-if-changed={icon}");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon(icon);
        if let Err(err) = res.compile() {
            panic!("failed to embed Windows icon resource: {err}");
        }
    }
}
