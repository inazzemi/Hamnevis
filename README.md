<img src="res/icon.svg" width="96" alt="">

# هم‌نویس · Hamnevis

Speak, and the text is typed where your cursor is, in any program. Or open a recording and get its text. Works offline, on an ordinary processor, in 91 languages and variants, Persian among them.

![The main window and the settings in Persian, and the indicator while dictating](docs/preview.png)

For Windows. Hamnevis (هم‌نویس) is Persian for one who writes along with you. It is not affiliated with Telegram; it is built on [tinyasr](https://github.com/dkaraush/tinyasr) and its open [models](https://huggingface.co/TelegramMessenger/TinyASR).

## فارسی

برنامه کامل فارسی و راست‌به‌چپه. موقع نصب «فارسی» رو انتخاب کن؛ بعداً هم از «تنظیمات» میشه عوضش کرد.

۱. برنامه رو باز کن و زبان فارسی رو یک بار دانلود کن (۳۹ مگابایت). بعد از اون بدون اینترنت کار می‌کنه.

۲. توی هر برنامه‌ای **Ctrl + Space** رو نگه دار، حرف بزن و رها کن؛ متن همون‌جا نوشته میشه.

۳. اگه کلید رو فقط یه لحظه بزنی، ضبط ادامه پیدا می‌کنه تا دوباره بزنیش. Esc لغوش می‌کنه.

## Dictation

- Hold **Ctrl + Space**, speak, let go. A quick tap keeps listening until the next tap; Esc cancels.
- The shortcut can be changed under **Settings**. While dictation is on, other programs do not get that shortcut.
- Closing the window leaves dictation running, with an icon next to the clock. Right-click it to quit.
- The text is typed as characters, so the clipboard is left alone. If you switch windows before the text is ready, it is copied instead of typed into the wrong place.
- Windows does not let ordinary programs type into programs that run as administrator.

## Language of the program

English or Persian (right to left), chosen in the installer and under **Settings**. The texts are in [src/lang.rs](src/lang.rs); `cargo test` checks that none is missing.

## Privacy

Sound is never saved or sent. The app goes online only to download a language you choose, and checks every download against a built-in SHA-256. It registers one system hot key and does not watch the keyboard.

## Build

You need Rust and [llvm-mingw](https://github.com/mstorsjo/llvm-mingw) on the `PATH`. This is how it is built on a Mac; other systems and the MSVC toolchain are untested.

```bash
rustup target add x86_64-pc-windows-gnullvm
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang
RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --target x86_64-pc-windows-gnullvm
```

The installer is made with [NSIS](https://nsis.sourceforge.io):

```bash
makensis -DAPP=target/x86_64-pc-windows-gnullvm/release/Hamnevis.exe -DOUT=Hamnevis-Setup.exe -DLICENSES=LICENSES.txt installer.nsi
```

## Status

Tested under Wine, not yet on a real Windows PC or with a real microphone. 64-bit Windows 10 or 11.

## Licenses

`tinyasr/` is an unmodified copy of [tinyasr](https://github.com/dkaraush/tinyasr) at commit `c2e03f2`, under Apache-2.0. The Persian interface uses the [Vazirmatn](https://github.com/rastikerdar/vazirmatn) font, under the [SIL Open Font License](res/fonts/OFL.txt). The other software in the program is listed in [LICENSES.txt](LICENSES.txt).
