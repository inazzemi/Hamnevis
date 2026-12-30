<img src="res/icon.svg" width="96" alt="">

# هم‌نویس · Hamnevis

Speak, and the text is typed where your cursor is, in any program. Or open a recording and get its text. Works offline, on an ordinary processor, in 91 languages and variants, Persian among them.

![The main window and the settings in Persian, and the indicator while dictating](docs/preview.png)

The first floor of [Tabaghe AI](https://tabagheai.ir). For Windows, and [in the browser](#in-the-browser). Hamnevis (هم‌نویس) is Persian for one who writes along with you. It is not affiliated with Telegram; it is built on [tinyasr](https://github.com/dkaraush/tinyasr) and its open [models](https://huggingface.co/TelegramMessenger/TinyASR).

## Download

[**Hamnevis-Setup.exe**](https://github.com/inazzemi/Hamnevis/releases/latest) for 64-bit Windows 10 or 11 (1.8 MB; no administrator password needed). It is not code-signed, so Windows will probably warn about an unknown publisher: **More info**, then **Run anyway**.

## فارسی

[**دانلود برای ویندوز**](https://github.com/inazzemi/Hamnevis/releases/latest) (ویندوز ۱۰ یا ۱۱، ۶۴ بیتی). چون برنامه امضای دیجیتال نداره، ویندوز احتمالاً هشدار میده؛ **More info** و بعد **Run anyway** رو بزن.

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

## In the browser

[web/](web/) is a page for speaking into a text box, or getting the text of a recording, on a computer or phone. The recognition runs inside the browser (WebAssembly), so there is no server beyond one for plain files, and the sound stays on the device. After the first download it opens without internet. It cannot type into other programs; that is what the Windows program is for.

Build it with `web/build.sh`, then put these on any https site, in any folder: the files of `web/` without `engine/` and `build.sh`. To try it here: `python3 -m http.server -d web 8737`, and open `http://localhost:8737`. Browsers allow the microphone only on https or localhost.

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

Tested under Wine and, for the browser version, in Chrome, both with a simulated microphone; not yet on a real Windows PC, on a phone, or in Safari and Firefox. Reports are welcome in [Issues](https://github.com/inazzemi/Hamnevis/issues).

On 26 clearly spoken Persian sentences from [FLEURS](https://huggingface.co/datasets/google/fleurs) (CC BY 4.0), 7.1% of the words came out wrong, in both versions. Expect more in noise or far from the microphone.

## Licenses

Hamnevis itself, for Windows and for the browser, is under the [Apache License 2.0](LICENSE). `tinyasr/` is an unmodified copy of [tinyasr](https://github.com/dkaraush/tinyasr) at commit `c2e03f2`, under Apache-2.0. The Persian interface uses the [Vazirmatn](https://github.com/rastikerdar/vazirmatn) font, under the [SIL Open Font License](res/fonts/OFL.txt). The other software in the program is listed in [LICENSES.txt](LICENSES.txt).
