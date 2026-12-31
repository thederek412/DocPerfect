fn main() {
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/icon/icon.ico");
            if let Err(e) = res.compile() {
                panic!("failed to embed Windows icon: {e}");
            }
        }
    }
}
