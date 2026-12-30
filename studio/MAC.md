# Studio on macOS

Cross-compiles from Windows up to the link step; linking needs the macOS SDK (AppKit, OpenGL, ... frameworks), so build on the Mac:

    rustup target add x86_64-apple-darwin   # or just build native on M1: no target needed
    cd studio && cargo build --release
    # next to the binaries put: tinydroid (from tinydroid-mac), image/, adb (platform-tools for mac)

Studio starts `tinydroid --serve 8079+n --net --adb ...` per device and shows the screen through adb screencap (view only) or the browser page.
