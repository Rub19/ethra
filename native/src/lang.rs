use std::sync::atomic::{AtomicBool, Ordering};

static EN: AtomicBool = AtomicBool::new(false);

pub fn en() -> bool {
    EN.load(Ordering::Relaxed)
}

pub fn set(lang: &str) {
    EN.store(lang == "en", Ordering::Relaxed);
}

pub fn select(lang: &str) {
    set(lang);
    let _ = slint::select_bundled_translation(if en() { "en" } else { "" });
}

pub fn code() -> &'static str {
    if en() { "en" } else { "fr" }
}

pub fn pick<T>(fr: T, en_: T) -> T {
    if en() { en_ } else { fr }
}

pub fn riot() -> &'static str {
    pick("fr_FR", "en_US")
}

pub fn cdragon() -> &'static str {
    pick("fr_fr", "default")
}

pub fn valorant() -> &'static str {
    pick("fr-FR", "en-US")
}

pub fn full() -> &'static str {
    pick("french", "english")
}

pub fn dec(number: String) -> String {
    if en() { number } else { number.replace('.', ",") }
}

pub fn s(n: usize) -> &'static str {
    if n > 1 || (n == 0 && en()) { "s" } else { "" }
}

pub fn nth(n: usize) -> String {
    let end = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{}", pick(if n == 1 { "er" } else { "e" }, end))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tr(pub &'static str, pub &'static str);

impl Tr {
    pub fn get(self) -> &'static str {
        pick(self.0, self.1)
    }
}

impl std::ops::Deref for Tr {
    type Target = str;
    fn deref(&self) -> &str {
        self.get()
    }
}

impl AsRef<str> for Tr {
    fn as_ref(&self) -> &str {
        self.get()
    }
}

impl From<Tr> for String {
    fn from(x: Tr) -> String {
        x.get().into()
    }
}

impl std::fmt::Display for Tr {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.pad(self.get())
    }
}

#[macro_export]
macro_rules! tr {
    ($fr:literal, $en:literal) => {
        if $crate::lang::en() { $en } else { $fr }
    };
}

#[macro_export]
macro_rules! tf {
    ($fr:literal, $en:literal $(, $($arg:tt)*)?) => {
        if $crate::lang::en() { format!($en $(, $($arg)*)?) } else { format!($fr $(, $($arg)*)?) }
    };
}
