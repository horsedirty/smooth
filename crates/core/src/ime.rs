//! What the keyboard writes: Chinese or English. Windows says it in numbers, and this knows what they mean.

/// Chinese characters come out, not letters.
pub const NATIVE: u32 = 1;
/// The marks between them are Chinese too.
pub const SYMBOL: u32 = 0x400;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Writing {
    Chinese,
    English,
    /// Another language, by the letters it goes by: `PL`.
    Other(String),
}

/// Whether a keyboard is one for Chinese. The low ten bits of its language are the language without the region.
pub fn chinese(lang: u16) -> bool {
    lang & 0x3ff == 0x04
}

/// `lang` is the language of the keyboard and `tag` its name, such as `pl-PL`. An input method that is closed, or
/// open without `NATIVE`, lets the letters through.
pub fn writing(lang: u16, tag: &str, open: bool, mode: u32) -> Writing {
    if chinese(lang) && open && mode & NATIVE != 0 {
        Writing::Chinese
    } else if chinese(lang) || lang & 0x3ff == 0x09 {
        Writing::English
    } else {
        Writing::Other(tag.split('-').next().unwrap_or("").to_uppercase())
    }
}

/// The mode after a switch. `last` is how Chinese was written before, because somebody may want Chinese
/// characters with English marks.
pub fn switched(mode: u32, chinese: bool, last: u32) -> u32 {
    if chinese {
        mode | NATIVE | last & SYMBOL
    } else {
        mode & !(NATIVE | SYMBOL)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_written() {
        assert_eq!(writing(0x0804, "zh-CN", true, 0x401), Writing::Chinese);
        assert_eq!(writing(0x0804, "zh-CN", true, 0), Writing::English);
        assert_eq!(writing(0x0804, "zh-CN", false, 0x401), Writing::English);
        // Whatever the mode says, an English keyboard has no Chinese.
        assert_eq!(writing(0x0809, "en-GB", true, 0x401), Writing::English);
        assert_eq!(writing(0x0415, "pl-PL", false, 0), Writing::Other("PL".into()));
        assert!(chinese(0x0404) && !chinese(0x0411));
    }
    #[test]
    fn there_and_back() {
        for was in [0x401, 0x1] {
            let english = switched(was, false, was);
            assert_eq!(english, 0);
            assert_eq!(switched(english, true, was), was);
        }
        // What has nothing to do with it stays: full width, for example.
        assert_eq!(switched(0x409, false, 0x409), 8);
    }
}
