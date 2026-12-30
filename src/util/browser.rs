#[cfg(feature = "webbrowser")]
pub use webbrowser::open;

// stub for platforms webbrowser doesn't support, such as Horizon OS
#[cfg(target_os = "emscripten")]
pub fn open(url: &str) -> std::io::Result<()> {
    crate::framework::web::open_url(url);
    Ok(())
}

#[cfg(not(any(feature = "webbrowser", target_os = "horizon", target_os = "emscripten")))]
pub fn open(_url: &str) -> std::io::Result<()> {
    Ok(())
}

#[cfg(target_os = "horizon")]
pub fn open(url: &str) -> std::io::Result<()> {
    crate::framework::backend_horizon::web_open(url)
}
