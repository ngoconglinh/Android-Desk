# Studio on macOS

Built and run on a Mac mini (arm64, macOS 27): `cd studio && cargo build --release` (the macOS SDK is needed to link, so no Windows cross-build).

Folder layout (Studio finds everything next to itself):

    droiddesk-studio  droiddesk
    tinydroid          # x86_64 build from tinydroid/tinydroid-mac.patch, runs under Rosetta
    image/             # Android image
    adb/adb            # platform-tools adb for mac (in a folder named adb)

Studio starts `tinydroid --serve 8079+n --net --adb ...` per device and shows the screen through adb screencap (view only) or the browser page. Devices need Studio running (droiddesk talks to it over panel.sock).
