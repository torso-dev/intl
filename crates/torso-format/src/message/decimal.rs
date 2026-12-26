//! Exact decimal arithmetic for message arguments: enough to subtract a plural `offset:` from a
//! bigint or decimal string, compare it with an `=N` selector and apply a skeleton's `scale/`
//! without going through a float.

use core::cmp::Ordering;

/// `±digits × 10^exponent`, with no leading zeros in `digits` (zero is an empty `digits`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dec {
    negative: bool,
    digits: Vec<u8>,
    exponent: i32,
}

/// The widest exponent accepted, inside what the number formatter's `i16` exponents can hold.
const MAX_EXPONENT: i32 = 16_000;

impl Dec {
    /// Parses a JavaScript decimal literal (`-12.5`, `.5`, `1e21`, `+3.`). Surrounding whitespace
    /// is ignored. Returns `None` for anything else (`0x10`, `Infinity`, `1_000`).
    pub fn parse(text: &str) -> Option<Self> {
        let trimmed = text.trim();
        let (negative, body) = match trimmed.as_bytes().first()? {
            b'-' => (true, &trimmed[1..]),
            b'+' => (false, &trimmed[1..]),
            _ => (false, trimmed),
        };
        let (mantissa, exp) = match body.find(['e', 'E']) {
            Some(at) => {
                let suffix = &body[at + 1..];
                let digits = suffix.strip_prefix(['+', '-']).unwrap_or(suffix);
                if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                // Clamp absurd exponents; they're rejected below.
                let magnitude: i64 = digits.parse().unwrap_or(i64::MAX).min(1_000_000);
                let signed = if suffix.starts_with('-') {
                    -magnitude
                } else {
                    magnitude
                };
                (&body[..at], signed)
            }
            None => (body, 0),
        };
        let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        if int.is_empty() && frac.is_empty() {
            return None;
        }
        if !int.bytes().chain(frac.bytes()).all(|b| b.is_ascii_digit()) {
            return None;
        }
        let digits: Vec<u8> = int.bytes().chain(frac.bytes()).map(|b| b - b'0').collect();
        let exponent = exp - i64::try_from(frac.len()).ok()?;
        let exponent = i32::try_from(exponent).ok()?;
        let d = Self {
            negative,
            digits,
            exponent,
        }
        .normalized();
        (d.exponent.abs() <= MAX_EXPONENT).then_some(d)
    }

    /// An integer, exactly.
    pub fn from_i64(v: i64) -> Self {
        Self {
            negative: v < 0,
            digits: v
                .unsigned_abs()
                .to_string()
                .bytes()
                .map(|b| b - b'0')
                .collect(),
            exponent: 0,
        }
        .normalized()
    }

    /// Drops leading zeros and moves trailing zeros into the exponent. Keeps the sign of zero.
    fn normalized(mut self) -> Self {
        let lead = self.digits.iter().take_while(|d| **d == 0).count();
        self.digits.drain(..lead);
        while self.digits.last() == Some(&0) {
            self.digits.pop();
            self.exponent += 1;
        }
        if self.digits.is_empty() {
            self.exponent = 0;
        }
        self
    }

    /// Whether this is a whole number.
    pub fn is_integer(&self) -> bool {
        self.exponent >= 0
    }

    /// Whether this is negative (and not zero).
    pub fn is_negative(&self) -> bool {
        self.negative && !self.is_zero()
    }

    /// Plain decimal notation, without an exponent or a sign on zero: `-12.5`, `100`, `0.001`.
    /// Exponents are bounded (±16000), so this is too.
    pub fn to_plain(&self) -> String {
        if self.is_zero() {
            return "0".to_owned();
        }
        let sign = if self.negative { "-" } else { "" };
        let digits: String = self.digits.iter().map(|d| char::from(b'0' + d)).collect();
        if self.exponent >= 0 {
            let zeros = "0".repeat(usize::try_from(self.exponent).unwrap_or(0));
            return format!("{sign}{digits}{zeros}");
        }
        let frac = usize::try_from(-self.exponent).unwrap_or(0);
        if digits.len() > frac {
            let (int, fraction) = digits.split_at(digits.len() - frac);
            format!("{sign}{int}.{fraction}")
        } else {
            format!("{sign}0.{}{digits}", "0".repeat(frac - digits.len()))
        }
    }

    /// Whether this is zero.
    pub fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    /// Numeric equality: `-0 == 0`, `1.50 == 1.5`.
    pub fn equals(&self, other: &Self) -> bool {
        (self.is_zero() && other.is_zero()) || self == other
    }

    /// `Some(n)` when this is exactly `10^n`.
    pub fn power_of_ten(&self) -> Option<i32> {
        (!self.negative && self.digits == [1]).then_some(self.exponent)
    }

    /// The nearest `f64`.
    pub fn to_f64(&self) -> f64 {
        self.to_literal().parse().unwrap_or(f64::NAN)
    }

    /// `self × 10^n`.
    pub fn shifted(mut self, n: i32) -> Option<Self> {
        if !self.is_zero() {
            self.exponent = self.exponent.checked_add(n)?;
            if self.exponent.abs() > MAX_EXPONENT {
                return None;
            }
        }
        Some(self)
    }

    /// Digits aligned to `exponent` (which must not exceed `self.exponent`).
    fn aligned(&self, exponent: i32) -> Vec<u8> {
        let pad = usize::try_from(self.exponent - exponent).unwrap_or(0);
        let mut v = self.digits.clone();
        v.resize(v.len() + pad, 0);
        v
    }

    /// `self - other`, exactly.
    #[must_use]
    pub fn minus(&self, other: &Self) -> Self {
        if other.is_zero() {
            return self.clone();
        }
        let negated = Self {
            negative: !other.negative,
            ..other.clone()
        };
        if self.is_zero() {
            return negated;
        }
        let exponent = self.exponent.min(negated.exponent);
        let a = self.aligned(exponent);
        let b = negated.aligned(exponent);
        let (digits, negative) = if self.negative == negated.negative {
            (add(&a, &b), self.negative)
        } else {
            match cmp(&a, &b) {
                Ordering::Less => (sub(&b, &a), negated.negative),
                _ => (sub(&a, &b), self.negative),
            }
        };
        let mut out = Self {
            negative,
            digits,
            exponent,
        }
        .normalized();
        // x - x is +0, as in IEEE arithmetic.
        out.negative &= !out.is_zero();
        out
    }

    /// A decimal literal the number formatter parses exactly: `-12345e-2`.
    pub fn to_literal(&self) -> String {
        let sign = if self.negative { "-" } else { "" };
        if self.is_zero() {
            return format!("{sign}0");
        }
        let digits: String = self.digits.iter().map(|d| char::from(b'0' + d)).collect();
        if self.exponent == 0 {
            format!("{sign}{digits}")
        } else {
            format!("{sign}{digits}e{}", self.exponent)
        }
    }
}

fn cmp(a: &[u8], b: &[u8]) -> Ordering {
    let a = &a[a.iter().take_while(|d| **d == 0).count()..];
    let b = &b[b.iter().take_while(|d| **d == 0).count()..];
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

fn add(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(a.len().max(b.len()) + 1);
    let (mut left, mut right, mut carry) = (a.iter().rev(), b.iter().rev(), 0u8);
    loop {
        let (l, r) = (left.next(), right.next());
        if l.is_none() && r.is_none() {
            break;
        }
        let sum = l.copied().unwrap_or(0) + r.copied().unwrap_or(0) + carry;
        out.push(sum % 10);
        carry = sum / 10;
    }
    if carry > 0 {
        out.push(carry);
    }
    out.reverse();
    out
}

/// `a - b` for `a >= b`.
fn sub(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(a.len());
    let mut ib = b.iter().rev();
    let mut borrow = 0i8;
    for x in a.iter().rev() {
        #[allow(clippy::cast_possible_wrap)]
        let mut d = *x as i8 - borrow - ib.next().map_or(0, |y| *y as i8);
        borrow = 0;
        if d < 0 {
            d += 10;
            borrow = 1;
        }
        #[allow(clippy::cast_sign_loss)]
        out.push(d as u8);
    }
    out.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::Dec;

    fn d(s: &str) -> Dec {
        Dec::parse(s).unwrap()
    }

    #[test]
    fn arithmetic() {
        assert_eq!(
            d("12345678901234567890")
                .minus(&Dec::from_i64(1))
                .to_literal(),
            "12345678901234567889"
        );
        assert_eq!(d("1.5").minus(&Dec::from_i64(2)).to_literal(), "-5e-1");
        assert_eq!(d("-1").minus(&Dec::from_i64(-1)).to_literal(), "0");
        assert_eq!(d("100").to_literal(), "1e2");
        assert!(d("1.50").equals(&d("1.5")));
        assert!(d("-0").equals(&Dec::from_i64(0)));
        assert_eq!(d(".5e1").to_literal(), "5");
        assert_eq!(d("2").shifted(-2).unwrap().to_literal(), "2e-2");
        for bad in [
            "",
            "-",
            ".",
            "e5",
            "1e",
            "0x10",
            "Infinity",
            "1_0",
            "1e99999999999",
        ] {
            assert!(Dec::parse(bad).is_none(), "{bad}");
        }
    }
}
