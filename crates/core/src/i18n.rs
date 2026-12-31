//! English is the source language; the key is the English text itself.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    En,
    Zh,
}

static LANGUAGE: AtomicU8 = AtomicU8::new(Language::En as u8);

pub fn set(language: Language) {
    LANGUAGE.store(language as u8, Ordering::Relaxed);
}
pub fn language() -> Language {
    match LANGUAGE.load(Ordering::Relaxed) {
        1 => Language::Zh,
        _ => Language::En,
    }
}
pub fn chinese() -> bool {
    language() == Language::Zh
}

fn load(text: &'static str, slot: &'static OnceLock<HashMap<&'static str, &'static str>>) -> &'static HashMap<&'static str, &'static str> {
    slot.get_or_init(|| text.lines().filter_map(|l| l.split_once(" = ")).collect())
}
fn chinese_table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    load(include_str!("zh.txt"), &T)
}

pub fn tr(en: &'static str) -> &'static str {
    let table = match language() {
        Language::En => return en,
        Language::Zh => chinese_table(),
    };
    table.get(en).copied().unwrap_or(en)
}
/// Whether every language other than English has a line for `en`.
pub fn known(en: &str) -> bool {
    chinese_table().contains_key(en)
}

/// `n` of something: `plural(5, "app", "apps", "個應用程式")`.
pub fn plural(n: u64, one: &str, many: &str, zh: &str) -> String {
    let word = match language() {
        Language::Zh => zh,
        Language::En => {
            if n == 1 {
                one
            } else {
                many
            }
        }
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_ZH: [&str; 12] = ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_ZH: [&str; 7] = ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"];
const SHORT_ZH: [&str; 7] = ["週一", "週二", "週三", "週四", "週五", "週六", "週日"];

pub fn weekday(w: usize) -> &'static str {
    match language() {
        Language::Zh => DAYS_ZH[w % 7],
        Language::En => DAYS[w % 7],
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    match language() {
        Language::Zh => SHORT_ZH[w % 7],
        Language::En => &DAYS[w % 7][..3],
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    match language() {
        Language::Zh => MONTHS_ZH[i],
        Language::En => MONTHS[i],
    }
}
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `12月24日 星期四`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    match language() {
        Language::Zh => format!("{}{}日 {}", MONTHS_ZH[i], d.d, weekday(d.weekday())),
        Language::En => format!("{}, {} {}", weekday(d.weekday()), MONTHS[i], d.d),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let f = |n| plural(n, "file", "files", "個檔案");
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        set(Language::Zh);
        assert_eq!([f(1), f(3)], ["1 個檔案", "3 個檔案"].map(String::from));
        assert_eq!(tr("Copy"), "複製");
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "12月24日 星期四");
        set(Language::En);
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
    }
}
