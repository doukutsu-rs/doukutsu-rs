use std::env;

#[cfg(target_os = "windows")]
extern crate winres;

fn main() {
    let target = env::var("TARGET").unwrap_or_else(|e| panic!("{}", e));
    let host = env::var("HOST").unwrap_or_else(|e| panic!("{}", e));

    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(target_os = "windows")]
    if target.contains("windows") {
        let mut res = winres::WindowsResource::new();
        res.set_icon("res/crabsue-icon.ico");
        res.compile().unwrap();

        if target.contains("i686") {
            // hack
            println!("cargo:rustc-link-arg=/FORCE:MULTIPLE");
            println!("cargo:rustc-link-lib=shlwapi");
        }
    }

    if target.contains("darwin") {
        println!("cargo:rustc-env=MACOSX_DEPLOYMENT_TARGET=10.15");
        println!("cargo:rustc-link-arg=-weak_framework");
        println!("cargo:rustc-link-arg=GameController");
        println!("cargo:rustc-link-arg=-weak_framework");
        println!("cargo:rustc-link-arg=CoreHaptics");
    }

    if target.contains("emscripten") {
        for flag in [
            "-sUSE_SDL=2",
            "-sMIN_WEBGL_VERSION=2",
            "-sMAX_WEBGL_VERSION=2",
            "-sFULL_ES3=1",
            "-sGL_ENABLE_GET_PROC_ADDRESS=1",
            "-sALLOW_MEMORY_GROWTH=1",
            "-sINITIAL_MEMORY=134217728",
            "-sSTACK_SIZE=4194304",
            "-sFORCE_FILESYSTEM=1",
            "-sINVOKE_RUN=0",
            "-sEXIT_RUNTIME=0",
            "-sEXPORTED_RUNTIME_METHODS=FS,callMain",
            "-sEXPORTED_FUNCTIONS=_main,_host_reset,_host_fullscreen",
            "-sENVIRONMENT=web",
            "-O3",
        ] {
            println!("cargo:rustc-link-arg={}", flag);
        }
    }

    if target.contains("android") {
        println!("cargo:rustc-link-lib=dylib=GLESv2");
        println!("cargo:rustc-link-lib=dylib=EGL");
    }

    #[cfg(any(target_os = "freebsd", target_os = "netbsd", target_os = "openbsd"))]
    if env::var_os("CARGO_FEATURE_BACKEND_SDL").is_some() {
        println!("cargo:rustc-link-lib=usbhid");

        let mut linked_libusb = false;
        if target == host {
            linked_libusb = pkg_config::Config::new().probe("libusb-1.0").is_ok();
        }

        if !linked_libusb && target.contains("freebsd") {
            println!("cargo:rustc-link-lib=usb");
        }
    }
}
