//! English is the source language; the key is the English text itself.
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Polish,
    /// In simplified characters.
    Chinese,
}

#[cfg(not(test))]
mod current {
    use super::Language;
    use std::sync::RwLock;
    static NOW: RwLock<Language> = RwLock::new(Language::English);
    pub fn set(l: Language) {
        *NOW.write().unwrap_or_else(|e| e.into_inner()) = l;
    }
    pub fn get() -> Language {
        *NOW.read().unwrap_or_else(|e| e.into_inner())
    }
}
/// Tests run side by side, and one of them must not change the language of another.
#[cfg(test)]
mod current {
    use super::Language;
    use std::cell::Cell;
    thread_local!(static NOW: Cell<Language> = const { Cell::new(Language::English) });
    pub fn set(l: Language) {
        NOW.set(l);
    }
    pub fn get() -> Language {
        NOW.get()
    }
}
pub use current::{get as language, set as set_language};

pub fn polish() -> bool {
    language() == Language::Polish
}
/// The name of the language where others ask for one.
pub fn code() -> &'static str {
    match language() {
        Language::English => "en",
        Language::Polish => "pl",
        Language::Chinese => "zh",
    }
}
/// What fonts need to know: Chinese and Japanese draw some of the same characters differently.
/// Empty: whatever Windows is set to.
pub fn locale() -> &'static str {
    if language() == Language::Chinese {
        "zh-CN"
    } else {
        ""
    }
}

type Table = HashMap<&'static str, &'static str>;

fn table(l: Language) -> Option<&'static Table> {
    static PL: OnceLock<Table> = OnceLock::new();
    static ZH: OnceLock<Table> = OnceLock::new();
    let (table, text) = match l {
        Language::English => return None,
        Language::Polish => (&PL, include_str!("pl.txt")),
        Language::Chinese => (&ZH, include_str!("zh.txt")),
    };
    Some(table.get_or_init(|| text.lines().filter_map(|l| l.split_once(" = ")).collect()))
}

pub fn tr(en: &'static str) -> &'static str {
    table(language()).and_then(|t| t.get(en).copied()).unwrap_or(en)
}
/// Whether every language has it.
pub fn known(en: &str) -> bool {
    [Language::Polish, Language::Chinese].into_iter().filter_map(table).all(|t| t.contains_key(en))
}

/// `n` of something, with Polish plural forms, and in Chinese with the word that goes between a number and a thing:
/// `plural(5, "app", "apps", ["aplikacja", "aplikacje", "aplikacji"], "个应用")`.
pub fn plural(n: u64, one: &str, many: &str, pl: [&str; 3], zh: &str) -> String {
    let word = match language() {
        Language::Polish => match (n, n % 10, n % 100) {
            (1, ..) => pl[0],
            (_, 2..=4, t) if !(12..=14).contains(&t) => pl[1],
            _ => pl[2],
        },
        Language::Chinese => zh,
        Language::English if n == 1 => one,
        Language::English => many,
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"];
const MONTHS_PL_NOM: [&str; 12] = ["Styczeń", "Luty", "Marzec", "Kwiecień", "Maj", "Czerwiec", "Lipiec", "Sierpień", "Wrzesień", "Październik", "Listopad", "Grudzień"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_PL: [&str; 7] = ["poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota", "niedziela"];
const SHORT_PL: [&str; 7] = ["pon.", "wt.", "śr.", "czw.", "pt.", "sob.", "niedz."];
const DAYS_ZH: [&str; 7] = ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"];
const SHORT_ZH: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];

pub fn weekday(w: usize) -> &'static str {
    match language() {
        Language::English => DAYS[w % 7],
        Language::Polish => DAYS_PL[w % 7],
        Language::Chinese => DAYS_ZH[w % 7],
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    match language() {
        Language::English => &DAYS[w % 7][..3],
        Language::Polish => SHORT_PL[w % 7],
        Language::Chinese => SHORT_ZH[w % 7],
    }
}
/// `December 2026` / `Grudzień 2026` / `2026年12月`.
pub fn month(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    match language() {
        Language::English => format!("{} {}", MONTHS[i], d.y),
        Language::Polish => format!("{} {}", MONTHS_PL_NOM[i], d.y),
        Language::Chinese => format!("{}年{}月", d.y, i + 1),
    }
}
/// Polish names of days are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `czwartek, 24 grudnia` / `12月24日 星期四`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    let day = weekday(d.weekday());
    match language() {
        Language::English => format!("{day}, {} {}", MONTHS[i], d.d),
        Language::Polish => format!("{day}, {} {}", d.d, MONTHS_PL[i]),
        Language::Chinese => format!("{}月{}日 {day}", i + 1, d.d),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let p = ["plik", "pliki", "plików"];
        let f = |n| plural(n, "file", "files", p, "个文件");
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        set_language(Language::Polish);
        assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "PoniedziałekWtorekŚrodaCzwartekPiątekSobotaNiedziela");
        assert_eq!([f(1), f(3), f(5), f(12), f(22)], ["1 plik", "3 pliki", "5 plików", "12 plików", "22 pliki"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "czwartek, 24 grudnia");
        let d = crate::date::Date::new(2026, 12, 24);
        set_language(Language::Chinese);
        assert_eq!((f(1), f(3)), ("1 个文件".into(), "3 个文件".into()));
        assert_eq!((long_date(d), month(d)), ("12月24日 星期四".into(), "2026年12月".into()));
        assert_eq!(crate::date::span(4 * 3600 + 13 * 60), "4小时13分");
        assert_eq!(crate::date::exact(90), "1分30秒");
        assert_eq!([3, 13 * 60].map(|m| crate::date::clock(m, false)), ["上午12:03", "下午1:00"]);
        set_language(Language::English);
        assert_eq!((long_date(d), month(d)), ("Thursday, December 24".into(), "December 2026".into()));
    }
    /// The same texts in every language, once each, with the same places to fill in.
    #[test]
    fn languages_have_the_same_texts() {
        let keys = |s: &'static str| s.lines().map(|l| l.split_once(" = ").unwrap_or_else(|| panic!("no translation: {l}")).0).collect::<Vec<_>>();
        let (pl, zh) = (keys(include_str!("pl.txt")), keys(include_str!("zh.txt")));
        assert_eq!(pl, zh);
        for l in [Language::Polish, Language::Chinese] {
            let t = table(l).unwrap();
            assert_eq!(t.len(), pl.len(), "{l:?} has something twice");
            for (en, s) in t {
                assert!(!s.trim().is_empty() && en.matches("{}").count() == s.matches("{}").count(), "{l:?}: {en}");
            }
        }
    }
}
