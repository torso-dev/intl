//! ICU skeletons in message arguments (`{n, number, ::currency/EUR .00}`, `{d, date, ::yMMMd}`),
//! turned into `Intl` option bags the way `@formatjs/icu-skeleton-parser` does, so messages
//! written for `intl-messageformat` format the same. Unlike it, stems that can't be honoured are
//! errors rather than silently ignored.

use crate::{DateTimeFormatOptions, NumberFormatOptions};

/// A number skeleton's options, plus its `scale/` multiplier as a decimal literal.
#[derive(Debug, Default)]
pub struct NumberSkeleton {
    pub options: NumberFormatOptions,
    pub scale: Option<String>,
}

fn set(slot: &mut Option<String>, v: &str) {
    *slot = Some(v.to_owned());
}

/// Parses a number skeleton (the text after `::`). Errors name the offending token.
#[allow(clippy::too_many_lines)] // One arm per stem, as in ICU's stem table.
pub(crate) fn number(skeleton: &str) -> Result<NumberSkeleton, String> {
    let mut out = NumberSkeleton::default();
    let o = &mut out.options;
    let mut any = false;
    for token in skeleton.split(is_skeleton_space).filter(|t| !t.is_empty()) {
        any = true;
        let mut pieces = token.split('/');
        let stem = pieces.next().unwrap_or_default();
        let options: Vec<&str> = pieces.collect();
        if options.iter().any(|p| p.is_empty()) {
            return Err(format!("empty option in `{token}`"));
        }
        let one = |what: &str| -> Result<&str, String> {
            match options.as_slice() {
                [v] => Ok(*v),
                _ => Err(format!("`{stem}` takes one option ({what})")),
            }
        };
        let none = || -> Result<(), String> {
            if options.is_empty() {
                Ok(())
            } else {
                Err(format!("`{stem}` takes no options"))
            }
        };
        match stem {
            // Intl's percent style multiplies by 100, as intl-messageformat's `::percent` does.
            "percent" | "%" | "%x100" => {
                none()?;
                set(&mut o.style, "percent");
            }
            "currency" => {
                set(&mut o.style, "currency");
                set(&mut o.currency, one("an ISO 4217 code")?);
            }
            "measure-unit" => {
                set(&mut o.style, "unit");
                // `length-kilometer` → `kilometer`.
                let unit = one("a unit such as length-meter")?;
                set(&mut o.unit, unit.split_once('-').map_or(unit, |(_, u)| u));
            }
            "unit" => {
                set(&mut o.style, "unit");
                set(&mut o.unit, one("a unit such as kilometer")?);
            }
            "group-off" | ",_" => set(&mut o.use_grouping, "false"),
            "group-min2" | ",?" => set(&mut o.use_grouping, "min2"),
            "group-auto" => set(&mut o.use_grouping, "auto"),
            "group-on-aligned" | ",!" | "group-thousands" | ",=" => {
                set(&mut o.use_grouping, "always");
            }
            "precision-integer" | "." => {
                none()?;
                o.maximum_fraction_digits = Some(0);
            }
            "precision-unlimited" => {
                o.minimum_fraction_digits = Some(0);
                o.maximum_fraction_digits = Some(100);
            }
            "precision-currency-standard" | "precision-currency-cash" => {}
            "compact-short" | "K" => {
                set(&mut o.notation, "compact");
                set(&mut o.compact_display, "short");
            }
            "compact-long" | "KK" => {
                set(&mut o.notation, "compact");
                set(&mut o.compact_display, "long");
            }
            "scientific" => set(&mut o.notation, "scientific"),
            "engineering" => set(&mut o.notation, "engineering"),
            "notation-simple" => set(&mut o.notation, "standard"),
            "unit-width-narrow" => {
                set(&mut o.currency_display, "narrowSymbol");
                set(&mut o.unit_display, "narrow");
            }
            "unit-width-short" => {
                set(&mut o.currency_display, "symbol");
                set(&mut o.unit_display, "short");
            }
            "unit-width-full-name" => {
                set(&mut o.currency_display, "name");
                set(&mut o.unit_display, "long");
            }
            "unit-width-iso-code" => set(&mut o.currency_display, "code"),
            "scale" => {
                let v = one("a multiplier")?;
                if super::decimal::Dec::parse(v).is_none() {
                    return Err(format!("`scale/{v}` needs a decimal number"));
                }
                out.scale = Some(v.to_owned());
            }
            "rounding-mode-floor" => set(&mut o.rounding_mode, "floor"),
            "rounding-mode-ceiling" => set(&mut o.rounding_mode, "ceil"),
            "rounding-mode-down" => set(&mut o.rounding_mode, "trunc"),
            "rounding-mode-up" => set(&mut o.rounding_mode, "expand"),
            "rounding-mode-half-even" => set(&mut o.rounding_mode, "halfEven"),
            "rounding-mode-half-down" => set(&mut o.rounding_mode, "halfTrunc"),
            "rounding-mode-half-up" => set(&mut o.rounding_mode, "halfExpand"),
            "integer-width" => {
                let v = one("a width such as *000")?;
                let zeros = v.strip_prefix('*').or_else(|| v.strip_prefix('+'));
                match zeros {
                    Some(z) if !z.is_empty() && z.bytes().all(|b| b == b'0') => {
                        o.minimum_integer_digits = Some(width(z.len())?);
                    }
                    _ => return Err(format!("`integer-width/{v}` isn't supported; use *000")),
                }
            }
            "numbering-system" => {
                let nu = one("a numbering system")?;
                set(
                    &mut o.numbering_system,
                    if nu == "latin" { "latn" } else { nu },
                );
            }
            _ => {
                if let Some(sign) = sign(stem) {
                    none()?;
                    if let Some(s) = sign.0 {
                        set(&mut o.sign_display, s);
                    }
                    if sign.1 {
                        set(&mut o.currency_sign, "accounting");
                    }
                } else if !stem.is_empty() && stem.bytes().all(|b| b == b'0') {
                    none()?;
                    o.minimum_integer_digits = Some(width(stem.len())?);
                } else if stem.starts_with('.') {
                    fraction(stem, o).ok_or_else(|| format!("bad fraction precision `{stem}`"))?;
                    match options.as_slice() {
                        [] => {}
                        ["w"] => set(&mut o.trailing_zero_display, "stripIfInteger"),
                        [sig] => significant(sig, o)
                            .ok_or_else(|| format!("bad significant digits `{sig}`"))?,
                        _ => return Err(format!("`{stem}` takes at most one option")),
                    }
                } else if stem.starts_with('@') {
                    none()?;
                    significant(stem, o)
                        .ok_or_else(|| format!("bad significant digits `{stem}`"))?;
                } else {
                    return Err(format!("unknown or unsupported stem `{stem}`"));
                }
            }
        }
    }
    if any {
        Ok(out)
    } else {
        Err("empty number skeleton".to_owned())
    }
}

fn width(n: usize) -> Result<u32, String> {
    u32::try_from(n)
        .ok()
        .filter(|n| *n <= 21)
        .ok_or_else(|| "integer width is limited to 21 digits".to_owned())
}

fn count(s: &str, c: u8) -> usize {
    s.bytes().take_while(|b| *b == c).count()
}

fn digits(n: usize) -> Option<u32> {
    u32::try_from(n).ok().filter(|n| *n <= 100)
}

/// `.00`, `.00*`/`.00+` (at least), `.##` (at most), `.0#`.
fn fraction(stem: &str, o: &mut NumberFormatOptions) -> Option<()> {
    let s = &stem[1..];
    let zeros = count(s, b'0');
    let rest = &s[zeros..];
    let hashes = count(rest, b'#');
    match &rest[hashes..] {
        "" if zeros > 0 && hashes == 0 => {
            o.minimum_fraction_digits = Some(digits(zeros)?);
            o.maximum_fraction_digits = Some(digits(zeros)?);
        }
        "" if zeros == 0 && hashes > 0 => o.maximum_fraction_digits = Some(digits(hashes)?),
        "" if zeros > 0 => {
            o.minimum_fraction_digits = Some(digits(zeros)?);
            o.maximum_fraction_digits = Some(digits(zeros + hashes)?);
        }
        "*" | "+" if zeros > 0 && hashes == 0 => {
            o.minimum_fraction_digits = Some(digits(zeros)?);
        }
        _ => return None,
    }
    Some(())
}

/// `@@@` (exactly), `@@#` (between), `@@*`/`@@+` (at least), with an `r`/`s` rounding priority.
fn significant(stem: &str, o: &mut NumberFormatOptions) -> Option<()> {
    let (s, priority) = match stem.as_bytes().last()? {
        b'r' => (&stem[..stem.len() - 1], Some("morePrecision")),
        b's' => (&stem[..stem.len() - 1], Some("lessPrecision")),
        _ => (stem, None),
    };
    let ats = count(s, b'@');
    if ats == 0 {
        return None;
    }
    let rest = &s[ats..];
    let hashes = count(rest, b'#');
    let sig = |n: usize| u32::try_from(n).ok().filter(|n| (1..=21).contains(n));
    match &rest[hashes..] {
        "" => {
            o.minimum_significant_digits = Some(sig(ats)?);
            o.maximum_significant_digits = Some(sig(ats + hashes)?);
        }
        "*" | "+" if hashes == 0 => o.minimum_significant_digits = Some(sig(ats)?),
        _ => return None,
    }
    if let Some(p) = priority {
        set(&mut o.rounding_priority, p);
    }
    Some(())
}

/// `(signDisplay, accounting)` for a sign stem.
fn sign(stem: &str) -> Option<(Option<&'static str>, bool)> {
    Some(match stem {
        "sign-auto" => (Some("auto"), false),
        "sign-always" | "+!" => (Some("always"), false),
        "sign-never" | "+_" => (Some("never"), false),
        "sign-except-zero" | "+?" => (Some("exceptZero"), false),
        "sign-negative" | "+-" => (Some("negative"), false),
        "sign-accounting" | "()" => (None, true),
        "sign-accounting-always" | "()!" => (Some("always"), true),
        "sign-accounting-except-zero" | "()?" => (Some("exceptZero"), true),
        "sign-accounting-negative" | "()-" => (Some("negative"), true),
        _ => return None,
    })
}

/// Skeleton separators: ICU's `Pattern_White_Space`.
fn is_skeleton_space(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r' | ' ' | '\u{85}' | '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}'
    )
}

/// Parses a date skeleton (`yMMMd`, `EEEE`, `jmm`) into `Intl.DateTimeFormat` options. Quoted
/// text is skipped; any other non-letter is ignored, as in intl-messageformat.
pub(crate) fn date(skeleton: &str) -> Result<DateTimeFormatOptions, String> {
    let mut o = DateTimeFormatOptions::default();
    let chars: Vec<char> = skeleton.chars().collect();
    let mut i = 0;
    let mut any = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            i += 1;
            while i < chars.len() && chars[i] != '\'' {
                i += 1;
            }
            i += 1;
            continue;
        }
        let run = chars[i..].iter().take_while(|x| **x == c).count();
        i += run;
        if !c.is_ascii_alphabetic() {
            continue;
        }
        any = true;
        let numeric = |what: &str| match run {
            1 => Ok("numeric"),
            2 => Ok("2-digit"),
            _ => Err(format!(
                "`{}` is too long for {what}",
                c.to_string().repeat(run)
            )),
        };
        let text = |run: usize| match run {
            4 => "long",
            5 => "narrow",
            _ => "short",
        };
        match c {
            'G' => set(&mut o.era, text(run)),
            'y' => set(&mut o.year, if run == 2 { "2-digit" } else { "numeric" }),
            'M' | 'L' => set(
                &mut o.month,
                match run {
                    1 => "numeric",
                    2 => "2-digit",
                    3 => "short",
                    4 => "long",
                    5 => "narrow",
                    _ => return Err(format!("`{c}` runs at most 5 long")),
                },
            ),
            'd' => set(&mut o.day, numeric("a day")?),
            'E' => set(&mut o.weekday, text(run)),
            'c' | 'e' if run >= 4 => set(
                &mut o.weekday,
                match run {
                    5 => "narrow",
                    6 => "short",
                    _ => "long",
                },
            ),
            'a' => o.hour12 = Some(true),
            'h' | 'H' | 'K' | 'k' | 'j' | 'J' | 'C' => {
                // `j`, `J` and `C` take the locale's preferred hour cycle.
                let cycle = match c {
                    'h' => Some("h12"),
                    'H' => Some("h23"),
                    'K' => Some("h11"),
                    'k' => Some("h24"),
                    _ => None,
                };
                o.hour_cycle = cycle.map(str::to_owned);
                set(&mut o.hour, numeric("an hour")?);
            }
            'm' => set(&mut o.minute, numeric("a minute")?),
            's' => set(&mut o.second, numeric("a second")?),
            'S' if run <= 3 => o.fractional_second_digits = u32::try_from(run).ok(),
            'z' => set(
                &mut o.time_zone_name,
                if run < 4 { "short" } else { "long" },
            ),
            'O' => set(
                &mut o.time_zone_name,
                if run < 4 { "shortOffset" } else { "longOffset" },
            ),
            'v' => set(
                &mut o.time_zone_name,
                if run < 4 {
                    "shortGeneric"
                } else {
                    "longGeneric"
                },
            ),
            _ => return Err(format!("unsupported date field `{c}`")),
        }
    }
    if any {
        Ok(o)
    } else {
        Err("empty date skeleton".to_owned())
    }
}
