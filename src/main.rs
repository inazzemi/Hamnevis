#![cfg_attr(windows, windows_subsystem = "windows")]
//! TinyASR for Windows: pick a language, download it once, then turn recordings into text offline.
//! Dictates into any program too (dictate.rs). `--tray`: start without showing the window.
//! Also `TinyASR.exe --cli CODE FILE OUT.txt`: the same without a window (downloads the language if needed).
mod audio;
#[rustfmt::skip]
mod catalog;
#[cfg(windows)]
mod dictate;
#[cfg(windows)]
mod draw;
mod engine;
#[cfg(windows)]
mod http;
#[cfg(windows)]
mod mic;
mod store;
#[cfg(windows)]
mod ui;

fn cli(a: &[String]) -> Result<String, String> {
    let [code, file, ..] = a else { return Err("usage: TinyASR --cli CODE FILE OUT.txt".into()) };
    let lang = catalog::LANGS.iter().find(|l| l.code.eq_ignore_ascii_case(code)).ok_or(format!("unknown language {code}"))?;
    if store::needed(lang) > 0 {
        store::download(lang, &mut |_| true)?;
    }
    let mut text = String::new();
    engine::transcribe(lang, engine::Input::File(file.into()), &mut |_, s| {
        text.push_str(s);
        true
    })?;
    Ok(text)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--cli") {
        let r = cli(&args[1..]);
        let (text, code) = match r {
            Ok(t) => (t, 0),
            Err(e) => (format!("error: {e}"), 1),
        };
        match args.get(3) {
            Some(out) => std::fs::write(out, text).unwrap(),
            None => println!("{text}"),
        }
        std::process::exit(code);
    }
    #[cfg(windows)]
    ui::run(args.first().is_some_and(|a| a == "--tray"));
    #[cfg(not(windows))]
    eprintln!("the window is only built for Windows; use --cli");
}
