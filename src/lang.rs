//! The language of the program itself: English or Persian (right to left). English texts are the keys.
use crate::catalog::Lang;
use crate::store;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static FA: AtomicBool = AtomicBool::new(false);

pub fn fa() -> bool {
    FA.load(Relaxed)
}

/// What was chosen before (or in the installer); else Persian on a Persian Windows.
#[cfg(windows)]
pub fn load() {
    let fa = match std::fs::read_to_string(store::home().join("ui.txt")) {
        Ok(s) => s.trim() == "fa",
        // SAFETY: no arguments. 0x29: Persian, of any country.
        Err(_) => (unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() }) & 0x3ff == 0x29,
    };
    FA.store(fa, Relaxed);
}

#[cfg(windows)]
pub fn choose(fa: bool) {
    FA.store(fa, Relaxed);
    let _ = std::fs::create_dir_all(store::home());
    let _ = std::fs::write(store::home().join("ui.txt"), if fa { "fa" } else { "en" });
}

/// A text of the program, in its language.
pub fn t(en: &'static str) -> &'static str {
    if !fa() {
        return en;
    }
    let found = TEXTS.iter().find(|x| x.0 == en);
    debug_assert!(found.is_some(), "no Persian for {en}");
    found.map_or(en, |x| x.1)
}

/// The same with something in place of {}.
pub fn tf(en: &'static str, with: &str) -> String {
    t(en).replacen("{}", with, 1)
}

/// Digits as the language writes them.
pub fn digits(s: &str) -> String {
    if !fa() {
        return s.into();
    }
    s.chars().map(|c| c.to_digit(10).map_or(c, |d| char::from_u32('۰' as u32 + d).unwrap())).collect()
}

pub fn persian_name(l: &Lang) -> &'static str {
    NAMES.iter().find(|x| x.0 == l.code).map_or(l.name, |x| x.1)
}

/// The name of a language to recognize.
pub fn name(l: &Lang) -> &'static str {
    if fa() { persian_name(l) } else { l.name }
}

/// Sorts names in the order of the Persian alphabet (character codes put پ چ ژ ک گ ی elsewhere).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn order(s: &str) -> Vec<usize> {
    s.chars().map(|c| " ()آابپتثجچحخدذرزژسشصضطظعغفقکگلمنوهی".chars().position(|a| a == c).unwrap_or(99)).collect()
}

#[rustfmt::skip]
const TEXTS: &[(&str, &str)] = &[
    // buttons
    ("Language", "زبان"),
    ("Choose language", "انتخاب زبان"),
    ("Download", "دانلود"),
    ("Download  {} MB", "دانلود  {} مگابایت"),
    ("Open file", "باز کردن فایل"),
    ("Record", "ضبط"),
    ("Stop", "پایان"),
    ("Cancel", "لغو"),
    ("New", "جدید"),
    ("Save", "ذخیره"),
    ("Copy", "کپی"),
    ("Settings", "تنظیمات"),
    ("Done", "تمام"),
    ("Tabaghe AI", "طبقه AI"),
    ("LinkedIn", "لینکدین"),
    ("X (Twitter)", "توییتر (X)"),
    // the window
    ("Hamnevis", "هم‌نویس"),
    ("Search languages", "جستجوی زبان"),
    ("What language is spoken?", "گفتار به چه زبانی است؟"),
    ("Choose it once. You can change it any time.", "یک بار انتخاب کنید. هر وقت خواستید عوضش کنید."),
    ("Get {}", "دریافت زبان {}"),
    ("One download, then it works without internet.", "فقط یک بار دانلود می‌شود و بعد از آن بدون اینترنت کار می‌کند."),
    ("Drop a recording here", "فایل صوتی را اینجا رها کنید"),
    ("Audio or video. Nothing leaves this computer.", "صدا یا ویدیو. چیزی از این کامپیوتر بیرون نمی‌رود."),
    ("Dictate anywhere: hold {}", "تایپ صوتی در همه‌جا: {} را نگه دارید"),
    ("{} is taken by another program", "{} در اختیار برنامه‌ی دیگری است"),
    ("{} is taken by another program.", "{} در اختیار برنامه‌ی دیگری است."),
    ("On this computer", "روی این کامپیوتر"),
    ("{} MB", "{} مگابایت"),
    ("Getting {}", "در حال دریافت زبان {}"),
    ("Transcribing", "در حال تبدیل به متن"),
    ("Transcribing  {}%", "در حال تبدیل به متن  {}٪"),
    ("Recording", "در حال ضبط"),
    ("Your recording", "صدای ضبط‌شده‌ی شما"),
    ("Part of the file is damaged; the end may be missing", "بخشی از فایل خراب است؛ شاید آخرش نیامده باشد"),
    ("Stopped early", "پیش از پایان متوقف شد"),
    ("Stopped: {}", "متوقف شد: {}"),
    ("No speech was found", "گفتاری پیدا نشد"),
    ("Check that {} is what's spoken, then try again.", "مطمئن شوید که زبان گفتار {} است و دوباره امتحان کنید."),
    ("That didn't work", "انجام نشد"),
    ("Something went wrong with this one. Please try another recording.", "در پردازش این فایل مشکلی پیش آمد. فایل دیگری را امتحان کنید."),
    ("Copied", "کپی شد"),
    ("Saved as {}", "با نام {} ذخیره شد"),
    ("Could not save: {}", "ذخیره نشد: {}"),
    ("transcript.txt", "متن.txt"),
    ("Text file", "فایل متنی"),
    ("Audio and video", "صدا و ویدیو"),
    ("All files", "همه‌ی فایل‌ها"),
    // settings
    ("Dictate in any program", "تایپ صوتی در همه‌ی برنامه‌ها"),
    ("Hold the shortcut, speak, let go. Or tap to start and tap to finish.", "کلید میانبر را نگه دارید، حرف بزنید و رها کنید. یا یک بار بزنید تا شروع شود و یک بار دیگر تا تمام شود."),
    ("Dictation", "تایپ صوتی"),
    ("On", "روشن"),
    ("Off", "خاموش"),
    ("Shortcut", "کلید میانبر"),
    ("Press the new keys", "کلیدهای تازه را بزنید"),
    ("Start with Windows", "اجرا همراه ویندوز"),
    ("Language (زبان)", "زبان برنامه (Language)"),
    ("English", "فارسی"), // the language in use
    ("Another program has this shortcut. Choose another.", "برنامه‌ی دیگری از این کلید استفاده می‌کند. کلید دیگری انتخاب کنید."),
    ("That key is needed for typing. Try another.", "این کلید برای تایپ لازم است. کلید دیگری بزنید."),
    ("With a letter, hold two of Ctrl, Alt, Shift, Win.", "همراه حرف، دو تا از Ctrl و Alt و Shift و Win را نگه دارید."),
    ("Hold Ctrl, Alt or Win with that key.", "همراه این کلید، Ctrl یا Alt یا Win را نگه دارید."),
    // while dictating
    ("Starting the microphone", "در حال روشن کردن میکروفون"),
    ("Listening", "در حال شنیدن"),
    ("{} to finish, Esc to cancel", "پایان: {}، لغو: Esc"),
    ("Writing", "در حال نوشتن"),
    ("Nothing was heard", "صدایی شنیده نشد"),
    ("Choose and download a language in Hamnevis first", "اول در هم‌نویس یک زبان انتخاب و دانلود کنید"),
    ("{} is taken by another program. Choose another in Hamnevis.", "{} در اختیار برنامه‌ی دیگری است. در هم‌نویس کلید دیگری انتخاب کنید."),
    ("Not typed, because the window changed. It is copied: press Ctrl + V.", "پنجره عوض شد و متن تایپ نشد. متن کپی شده است؛ Ctrl + V را بزنید."),
    ("Something went wrong. Please try again.", "مشکلی پیش آمد. دوباره امتحان کنید."),
    ("The microphone stopped working.", "میکروفون از کار افتاد."),
    // the icon next to the clock
    ("Hamnevis: hold {} to dictate", "هم‌نویس: برای تایپ صوتی {} را نگه دارید"),
    ("Dictation is still on", "تایپ صوتی همچنان روشن است"),
    ("Hold {} in any program and speak. To quit, right-click this icon.", "در هر برنامه‌ای {} را نگه دارید و حرف بزنید. برای خروج، روی این نماد راست‌کلیک کنید."),
    ("Open Hamnevis", "باز کردن هم‌نویس"),
    ("Copy last dictation", "کپی آخرین متن"),
    ("Quit", "خروج"),
    // what can go wrong
    ("No microphone could be opened. Check that one is connected, and that Settings > Privacy & security > Microphone lets desktop apps use it.", "میکروفونی باز نشد. مطمئن شوید که میکروفون وصل است و در تنظیمات ویندوز، بخش Privacy & security > Microphone، برنامه‌های دسکتاپ اجازه‌ی استفاده از آن را دارند."),
    ("The microphone could not be started. Another program may be using it.", "میکروفون شروع به کار نکرد. شاید برنامه‌ی دیگری از آن استفاده می‌کند."),
    ("The microphone recorded only silence. Check that it is not muted, and that Settings > Privacy & security > Microphone lets desktop apps use it.", "میکروفون فقط سکوت ضبط کرد. مطمئن شوید که قطع نیست و در تنظیمات ویندوز، بخش Privacy & security > Microphone، برنامه‌های دسکتاپ اجازه‌ی استفاده از آن را دارند."),
    ("The download failed. Check the internet connection and try again. (error {})", "دانلود انجام نشد. اتصال اینترنت را بررسی و دوباره امتحان کنید. (خطای {})"),
    ("The download server answered with error {}. Please try again later.", "سرور دانلود خطای {} داد. بعداً دوباره امتحان کنید."),
    ("The download was incomplete or altered, so it was thrown away. Please try again.", "فایل دانلودشده ناقص یا دست‌کاری‌شده بود و کنار گذاشته شد. دوباره امتحان کنید."),
    ("Cannot unpack the model: {}", "فایل زبان باز نشد: {}"),
    ("Cannot save the model: {}", "فایل زبان ذخیره نشد: {}"),
    ("The {} model could not be loaded. Download it again.", "فایل زبان {} بارگذاری نشد. دوباره دانلودش کنید."),
    ("Cannot open the file: {}", "فایل باز نشد: {}"),
    ("This file is damaged or its type is not supported. Try MP3, M4A, WAV, OGG, FLAC, MP4 or MOV.", "این فایل خراب است یا نوعش پشتیبانی نمی‌شود. MP3، M4A، WAV، OGG، FLAC، MP4 یا MOV را امتحان کنید."),
    ("There is no sound in this file.", "این فایل صدا ندارد."),
    ("The sound in this file uses a format that is not supported.", "قالب صدای این فایل پشتیبانی نمی‌شود."),
    ("No sound could be read from this file.", "صدایی از این فایل خوانده نشد."),
];

#[rustfmt::skip]
const NAMES: &[(&str, &str)] = &[
    ("af", "آفریکانس"), ("sq", "آلبانیایی"), ("am", "امهری"), ("ar", "عربی"), ("ar-DZ", "عربی (الجزایر)"), ("ar-EG", "عربی (مصر)"),
    ("ar-Gulf", "عربی (خلیج فارس)"), ("ar-IQ", "عربی (عراق)"), ("ar-Levantine", "عربی (شام)"), ("ar-LY", "عربی (لیبی)"),
    ("ar-MR", "عربی (موریتانی)"), ("ar-MA", "عربی (مراکش)"), ("ar-SD", "عربی (سودان)"), ("ar-TN", "عربی (تونس)"), ("ar-YE", "عربی (یمن)"),
    ("hy", "ارمنی"), ("as", "آسامی"), ("az", "ترکی آذربایجانی"), ("ba", "باشقیری"), ("be", "بلاروسی"), ("bn", "بنگالی"), ("bs", "بوسنیایی"),
    ("bg", "بلغاری"), ("my", "برمه‌ای"), ("yue", "کانتونی"), ("zh-Hans", "چینی (ساده‌شده)"), ("zh-Hant", "چینی (سنتی)"), ("hr", "کرواتی"),
    ("cs", "چکی"), ("da", "دانمارکی"), ("nl", "هلندی"), ("en", "انگلیسی"), ("et", "استونیایی"), ("fi", "فنلاندی"), ("fr", "فرانسوی"),
    ("ka", "گرجی"), ("de", "آلمانی"), ("el", "یونانی"), ("gu", "گجراتی"), ("he", "عبری"), ("hi", "هندی"), ("hu", "مجاری"), ("is", "ایسلندی"),
    ("id", "اندونزیایی"), ("it", "ایتالیایی"), ("ja", "ژاپنی"), ("ja-Hira", "ژاپنی (هیراگانا)"), ("ja-Kana", "ژاپنی (کاتاکانا)"),
    ("kn", "کانارا"), ("kk", "قزاقی"), ("km", "خمر"), ("ko", "کره‌ای"), ("ku-Kurmanji", "کردی (کرمانجی)"), ("ku-Sorani", "کردی (سورانی)"),
    ("ky", "قرقیزی"), ("lo", "لائوسی"), ("lv", "لتونیایی"), ("lt", "لیتوانیایی"), ("mk", "مقدونی"), ("ms", "مالایی"), ("ml", "مالایالم"),
    ("mr", "مراتی"), ("mn", "مغولی"), ("no-Bokmål", "نروژی (بوک‌مول)"), ("no-Nynorsk", "نروژی (نو‌نروژی)"), ("or", "اودیه"), ("fa", "فارسی"),
    ("pl", "لهستانی"), ("pt", "پرتغالی"), ("pa", "پنجابی"), ("ro", "رومانیایی"), ("ru", "روسی"), ("sr", "صربی (سیریلیک)"), ("sr_latn", "صربی (لاتین)"),
    ("si", "سینهالی"), ("sk", "اسلواکی"), ("sl", "اسلوونیایی"), ("es", "اسپانیایی"), ("sv", "سوئدی"), ("tg", "تاجیکی"), ("ta", "تامیلی"),
    ("tt", "تاتاری"), ("te", "تلوگو"), ("th", "تایلندی"), ("tr", "ترکی استانبولی"), ("tk", "ترکمنی"), ("uk", "اوکراینی"), ("ur", "اردو"),
    ("uz-Cyrl", "ازبکی (سیریلیک)"), ("uz-Latn", "ازبکی (لاتین)"), ("vi", "ویتنامی"),
];

#[cfg(test)]
mod tests {
    use super::*;
    /// Every t("...") and tf("...") in the program has a Persian text with the same {}; every language has a name.
    #[test]
    fn complete() {
        let have = |en: &str| TEXTS.iter().find(|x| x.0 == en);
        for f in std::fs::read_dir("src").unwrap().flatten().filter(|f| f.file_name() != "lang.rs") {
            let s = std::fs::read_to_string(f.path()).unwrap();
            for call in ["t(\"", "tf(\""] {
                for (i, _) in s.match_indices(call).filter(|(i, _)| !s.as_bytes()[i - 1].is_ascii_alphanumeric() && s.as_bytes()[i - 1] != b'_') {
                    let en = &s[i + call.len()..];
                    let en = &en[..en.find('"').unwrap()];
                    assert!(have(en).is_some(), "{:?}: no Persian for {en}", f.path());
                }
            }
        }
        for (en, fa) in TEXTS {
            assert_eq!(en.matches("{}").count(), fa.matches("{}").count(), "{en}");
        }
        for l in crate::catalog::LANGS {
            assert!(NAMES.iter().any(|x| x.0 == l.code), "no Persian name for {}", l.code);
        }
    }
}
