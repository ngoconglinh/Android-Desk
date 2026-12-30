---
name: droiddesk
description: Control the DroidDesk Studio virtual Android devices (Tinydroid) on this Windows PC from the command line - create, clone, rename, resize, delete, list, start, stop, read the screen as text, tap, type, swipe, screenshot, record video, install an APK, open an app, run adb shell. Use when the user asks to test, run, install, open or look at an app on a virtual device or "máy ảo", names DroidDesk, Tinydroid or one of its devices, or says "chạy trên máy ảo", "mở máy ảo", "tạo máy ảo", "xóa máy ảo", "nhân bản máy ảo", "sửa máy ảo", "chụp màn hình máy ảo", "quay video máy ảo".
---

# DroidDesk

Tool: `{EXE}` (also `droiddesk` in terminals opened after setup). Run it without arguments for the full list of commands.
A device is its number or its name from `list`. Exit code 0 is success; errors go to stderr.

```
droiddesk list                     number, name, size, adb serial, on/off
droiddesk start 2                  returns when the device can be used; opens the DroidDesk window if needed
droiddesk install 2 app.apk
droiddesk open 2 com.example.app
droiddesk screen 2                 one line per element: "x,y  text  #id  [click]"
droiddesk tap 2 "Sign in"          by text, description or id; or: tap 2 540 1200
droiddesk text 2 "xin chào"        types into the focused field
droiddesk key 2 back               back, home, enter, del, or any keyevent name or number
droiddesk swipe 2 540 1600 540 400 [ms]
droiddesk shot 2 [file.png]        prints the path of the picture
droiddesk record 2 [seconds] [file.mp4]   screen video without sound, 10 s if not given; prints the path when done
droiddesk shell 2 "logcat -d -t 200"
droiddesk stop 2
droiddesk create "test login" [1080x2400@420]    prints the new device's line, number first; it is off
droiddesk copy 2 "test copy"       clone with all apps and data; prints the clone's line. Large devices take minutes
droiddesk rename 5 "new name"
droiddesk resize 5 1600x2560@320   screen size and dpi; apps and data are kept
droiddesk delete 5 "test login"    number AND exact name; the device must be off; cannot be undone
```

## How to work

1. `list`, then `start` a device that is off. Leave devices that were already on running when you finish; stop the ones you started.
2. Act, then run `screen` again. Never reuse coordinates after the screen changed.
3. Prefer `screen` to `shot`: it is cheaper and gives exact coordinates. Use `shot` to judge how something looks.
4. Need a clean device, or must not touch the user's data? `create` one, or `copy` theirs to test with the same apps and data, and `delete` it when you finish. `copy`, `rename`, `resize` and `delete` need the device off; do not stop a device the user is using just for that, ask. At most 16 devices. Sizes: phone 720x1280@320 or 1080x2400@420, foldable 1840x2208@420, tablet 1600x2560@320 or 2560x1600@320.
5. To film something you do: run `record` in the background with enough seconds, act, then wait for it to end by itself. Do not kill it, or the video is lost (Ctrl+C in a terminal is fine).
6. Foldable device: `shell N "hinge 90"` (0 closed, 180 open). Rotate the app in front: `shell N "rotate 1"` (0-3), after `open`; each app keeps its own.
7. Permissions work as on an Android 11 phone; see below.
8. Anything else works through adb with the serial from `list`, or `android` CLI.

## Permissions

An app that asks for camera, microphone, location, phone, storage, contacts, calendar, SMS, call logs, body sensors or physical activity gets the dialog of Android 11. `screen` reads it and `tap` answers it:

```
droiddesk tap 2 "While using the app"      camera, microphone, location; "Allow" for the others
droiddesk tap 2 "Only this time"           gone when the app is stopped
droiddesk tap 2 "Don't allow"              the second time it reads "Don't allow & don't ask again"
droiddesk shell 2 "pm grant com.example.app android.permission.CAMERA"      without a dialog; pm revoke takes it back
droiddesk shell 2 "pm clear com.example.app"                                asked again from the start; ERASES the app's data
droiddesk shell 2 "am start -a android.settings.APPLICATION_DETAILS_SETTINGS -d package:com.example.app"   App info: every permission
```

Special access has a page with one switch each; open it from the app, from App info, or with `am start -a <action> -d package:<app>`: `android.settings.action.MANAGE_OVERLAY_PERMISSION`, `android.settings.action.MANAGE_WRITE_SETTINGS`, `android.settings.MANAGE_UNKNOWN_APP_SOURCES`, `android.settings.USAGE_ACCESS_SETTINGS`, `android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION`. The app has to name the permission in its manifest. `key N back` returns to the app.

- The texts are in the language of the device: read them with `screen` first.
- A permission does not bring hardware: there is still no camera picture, sound from the microphone, position or sensor data. Test the flow, not the data.
- Taking a permission away in App info does not restart the app, as a phone would; `am force-stop` it to test that.
- There are no pages for accessibility, notification access and device admin, and no question for notifications (Android 13).
- Over a released app `screen` and `tap` are refused for these dialogs and pages, too (see Limits): use `pm grant`.

## Limits

- `screen`, `tap`, `text`, `key` and `swipe` work only while the home screen, Settings or a **debuggable** app is in front. Tinydroid refuses them for released apps, on purpose. Do not look for a way around it: use a debug build, or ask the user to do that step by hand. `install`, `open`, `shot` and `record` work for every app. To leave such an app: `shell N "am start -a android.intent.action.MAIN -c android.intent.category.HOME"`.
- Rename or resize only devices you created, or when the user asked for it.
- Delete only devices you created in this task, or ones the user named for deletion. Never delete a device to make room; ask.
- The devices hold the user's data. Do not uninstall apps, clear data or delete files unless the user asked for it.
- Devices close when the DroidDesk window is closed.
