# DroidDesk Studio

Chạy và điều khiển nhiều máy ảo Android nhẹ cùng lúc trên Windows, từ một cửa sổ hoặc từ dòng lệnh để AI dùng được. Dựa trên [Tinydroid](https://github.com/zhinea/tinydroid) v0.11.5.

Đây là dự án không chính thức, không liên quan đến tác giả Tinydroid hay Google.

<p align="center">
  <img src="docs/studio-light.png" alt="DroidDesk Studio, giao diện sáng" width="49%">
  <img src="docs/studio-dark.png" alt="DroidDesk Studio, giao diện tối" width="49%">
</p>

<p align="center">
  <img src="docs/studio-wall.png" alt="Tường máy: mọi máy đang chạy trong một khung" width="80%">
</p>

| Thư mục | Nội dung |
|---|---|
| `studio/` | `droiddesk-studio.exe`: bảng điều khiển; `droiddesk.exe`: dòng lệnh |
| `tinydroid/` | bản vá trên Tinydroid v0.11.5: chạy nhiều máy cùng lúc, máy gập (`--fold`, `adb shell hinge 0-180`), hộp thoại và trang cài đặt quyền như Android 11 |

## Build

Cần Rust với target `x86_64-pc-windows-gnu` và mingw-w64.

```
cd studio
cargo test
cargo build --release
```

Tinydroid đã vá (chạy ở thư mục gốc của repo):

```
git clone https://github.com/zhinea/tinydroid tinydroid-src
cd tinydroid-src
git checkout v0.11.5
git apply ../tinydroid/tinydroid-v0.11.5.patch
git apply ../tinydroid/tinydroid-lib.patch   # engine thành thư viện: Studio gọi thẳng, không còn exe riêng
```

Tinydroid không còn build riêng: `studio/` phụ thuộc `../tinydroid-src/host` và chứa luôn engine, nên chỉ cần `cargo build --release` ở `studio/` như trên. Máy ảo là chính exe đó chạy lại với biến `DROIDDESK_ENGINE=1`.

Bản vá sửa cả phần Java, nên phải build lại `tinydroid.dex` trong `image/`: xem `docs/building.md` của Tinydroid.

## Gộp thành một exe

Từ một thư mục có `LICENSE.txt`, `NOTICE.txt` và `image` (từ gói Tinydroid v0.11.5 cho Windows, với `tinydroid.dex`, `home.apk` đã build lại):

```
python studio/pack.py <thư mục đó> <Android SDK>/platform-tools droiddesk-studio.exe droiddesk.exe "DroidDesk Studio.exe"
```

## Cài

Tải `DroidDesk-Studio.exe` ở [Releases](https://github.com/ngoconglinh/Android-Desk/releases/latest) rồi chạy, trên Windows 10 1803 trở lên. Lần chạy đầu nó tự bung Tinydroid, `droiddesk.exe` và `adb` ra `%LOCALAPPDATA%\DroidDesk`, cũng là nơi chứa các máy. Nếu cạnh exe đã có `devices.json` hay `tinydroid-multi.exe` thì nó dùng thư mục đó. Chạy bản exe mới thì phần chương trình được thay, máy và app giữ nguyên.

Muốn dùng từ terminal hay cho AI: bấm nút cài CLI trong cài đặt, hoặc chạy `droiddesk setup`. Gỡ: xóa exe và thư mục trên.

## Cài trên macOS

Tải `DroidDesk-Studio.dmg` ở [Releases](https://github.com/ngoconglinh/Android-Desk/releases/latest) (macOS 11 trở lên, chip Apple hay Intel), mở rồi kéo `DroidDesk Studio` vào Applications. App chưa được Apple ký, nên lần đầu bấm chuột phải rồi chọn Open, hoặc chạy `xattr -dr com.apple.quarantine "/Applications/DroidDesk Studio.app"`. Lần chạy đầu app tự bung Tinydroid, adb và image vào `~/Library/Application Support/DroidDesk`, máy và dữ liệu cũng nằm ở đó. Tạo lại .dmg: `sh studio/pack_mac.sh`.

Máy ảo không có cửa sổ riêng trên Mac: Studio hiện màn hình qua adb cho bấm, kéo, cuộn và gõ thẳng lên hình máy (chuột phải = Back). `droiddesk` dùng như trên Windows nhưng cần Studio đang chạy. Cách build và bản vá: [studio/MAC.md](studio/MAC.md), `tinydroid/tinydroid-mac.patch`.

## Dòng lệnh

```
droiddesk list
droiddesk start 2
droiddesk install 2 app.apk
droiddesk screen 2                      # đọc màn hình thành chữ và tọa độ
droiddesk tap 2 "Sign in"
droiddesk shot 2 anh.png
droiddesk record 2 15 video.mp4         # quay 15 giây, không tiếng
droiddesk create "máy thử" 1080x2400@420
droiddesk copy 2 "bản sao"              # cả app và dữ liệu
droiddesk rename 5 "tên mới"
droiddesk resize 5 1600x2560@320
droiddesk delete 5 "tên mới"
```

Chạy `droiddesk` không tham số để xem đủ lệnh. Nhân bản, sửa, xóa cần máy đang tắt. `screen`, `tap`, `text`, `key`, `swipe` chỉ dùng được với app debuggable, đúng theo giới hạn của Tinydroid.

## MCP

`droiddesk mcp` là máy chủ MCP qua stdin/stdout, mỗi lệnh ở trên là một công cụ; `shot` trả luôn ảnh. Thêm vào cấu hình của chương trình AI:

```json
{"mcpServers": {"droiddesk": {"command": "C:\\Users\\<tên>\\AppData\\Local\\DroidDesk\\droiddesk.exe", "args": ["mcp"]}}}
```

Với Claude Code: `claude mcp add -s user droiddesk -- <đường dẫn>\droiddesk.exe mcp`

Trên macOS: `droiddesk` nằm trong `~/Library/Application Support/DroidDesk` (Studio bung ra lần chạy đầu), và Studio phải đang mở.

```json
{"mcpServers": {"droiddesk": {"command": "/Users/<tên>/Library/Application Support/DroidDesk/droiddesk", "args": ["mcp"]}}}
```

```
claude mcp add -s user droiddesk -- "$HOME/Library/Application Support/DroidDesk/droiddesk" mcp
```

`"$HOME/Library/Application Support/DroidDesk/droiddesk" setup` thêm thư mục đó vào PATH (`~/.zprofile`) và cài skill cho Claude Code, Codex.

## Quyền

App xin quyền thì hiện hộp thoại như Android 11 ("While using the app", "Only this time", "Don't allow"). Giữ icon app rồi chọn App info để xem, thu hồi từng quyền và bật quyền đặc biệt: hiện trên app khác, sửa cài đặt hệ thống, cài app lạ, quyền truy cập sử dụng, mọi tệp. Từ dòng lệnh:

```
droiddesk tap 2 "While using the app"
droiddesk shell 2 "pm grant com.example.app android.permission.CAMERA"
droiddesk shell 2 "am start -a android.settings.APPLICATION_DETAILS_SETTINGS -d package:com.example.app"
```

Đây là luồng giao diện: máy vẫn không có camera, micro, vị trí hay cảm biến thật.

## Giấy phép

Tinydroid và bản vá trong `tinydroid/` theo [PolyForm Noncommercial 1.0.0](tinydroid/LICENSE): miễn phí cho mục đích phi thương mại, dùng trong kinh doanh cần mua giấy phép của tác giả Tinydroid.

> Required Notice: Copyright The Tinydroid Authors (https://github.com/zhinea/tinydroid)
>
> Required Notice: Tinydroid is free for noncommercial use. Business use needs a paid license: fadla@biome.id
