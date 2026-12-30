"""Gộp mọi thứ thành một exe: python pack.py <thư mục DroidDesk> <thư mục platform-tools> <droiddesk-studio.exe> <droiddesk.exe> <exe ra>"""
import hashlib, io, os, sys, zipfile

desk, adb, studio, cli, out = sys.argv[1:]
files = [(os.path.join(desk, f), f) for f in ("tinydroid-multi.exe", "LICENSE.txt", "NOTICE.txt")] + [(cli, "droiddesk.exe")]
files += [(os.path.join(adb, f), "adb/" + f) for f in ("adb.exe", "AdbWinApi.dll", "AdbWinUsbApi.dll", "NOTICE.txt")]
for r, _, fs in os.walk(os.path.join(desk, "image")):
    files += [(os.path.join(r, f), os.path.relpath(os.path.join(r, f), desk).replace(os.sep, "/")) for f in fs]
b = io.BytesIO()
with zipfile.ZipFile(b, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for src, name in sorted(files, key=lambda x: x[1]): z.write(src, name)
b = b.getvalue()
with open(studio, "rb") as f: exe = f.read()
assert not exe.endswith(b"DROIDDESK"), "exe này đã mang gói rồi"
with open(out, "wb") as f: f.write(exe + b + len(b).to_bytes(8, "little") + hashlib.sha256(b).hexdigest().encode() + b"DROIDDESK")
print(out, os.path.getsize(out) >> 20, "MB,", len(files), "tệp")
