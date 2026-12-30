# Tinydroid macOS port
`tinydroid-mac.patch` (apply with `git apply` on tinydroid-src, same base as tinydroid-v0.11.5.patch): unix host fixes for macOS (host/src/unix/*, new page_mac.rs, one_mac.rs, main.rs, a64/trap.rs, fiber.rs).
Build: x86_64-apple-darwin, `--no-default-features`, via cargo-zigbuild; runs under Rosetta, interpreter-only.
Run: `./tinydroid --serve 8080 --net --adb`, open http://localhost:8080. `image/` must sit next to the binary.
