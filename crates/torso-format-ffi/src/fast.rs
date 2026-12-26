//! Hand-written C entry points for React Native's JSI fast path (`packages/format/cpp/torso-format-fast.cpp`).
//!
//! A uniffi method call from Hermes is four JSI calls (clone the handle, call, read the returned
//! buffer, free it) and several JavaScript allocations: about 3 µs on a phone, three times what
//! formatting a number takes. These take the object's handle as it is, without cloning it, and
//! write the text into the caller's buffer, so the C++ side makes a JavaScript string in the one
//! JSI call. Anything they don't handle (an error, text longer than the buffer, a panic) returns
//! -1, and the wrapper falls back to the uniffi method, which throws the proper error.
//!
//! The handle is borrowed, not cloned: the caller passes it from the JavaScript formatter it's
//! calling a method of, which it still holds for the whole call, so the object stays reachable and
//! its finalizer (the only thing that frees the handle) can't run, even if the garbage collector
//! runs while C++ makes the result string.

use std::panic::{AssertUnwindSafe, catch_unwind};

use torso_format as tf;

use crate::{
    Collator, DateTimeFormat, DisplayNames, ListFormat, NumberFormat, PluralRules,
    RelativeTimeFormat,
};

/// Copies `text` into `out` (`cap` bytes) and returns its length, or -1 when it doesn't fit.
///
/// # Safety
/// `out` must be valid for writes of `cap` bytes.
unsafe fn write_out(text: &str, out: *mut u8, cap: usize) -> i64 {
    let bytes = text.as_bytes();
    if bytes.len() > cap {
        return -1;
    }
    // SAFETY: the caller guarantees `out` holds `cap` bytes, and `bytes.len() <= cap`; a Rust
    // string never overlaps a caller's stack buffer.
    unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()) };
    i64::try_from(bytes.len()).unwrap_or(-1)
}

/// Returned when the answer is "none" (`DisplayNames.of` with no name), as opposed to -1, "not
/// handled here".
pub const NONE: i64 = -2;

/// The UTF-8 text at `ptr` (`len` bytes), or `None` when it isn't UTF-8.
///
/// # Safety
/// `ptr` must be valid for reads of `len` bytes for the returned lifetime.
unsafe fn text<'a>(ptr: *const u8, len: usize) -> Option<&'a str> {
    if ptr.is_null() {
        return (len == 0).then_some("");
    }
    // SAFETY: as the caller guarantees.
    core::str::from_utf8(unsafe { core::slice::from_raw_parts(ptr, len) }).ok()
}

/// Runs `f` on the object behind `handle`, catching panics (unwinding into C++ would abort).
///
/// # Safety
/// `handle` must be a live uniffi handle for a `T` (`Arc::into_raw` of an `Arc<T>`), and `out`
/// valid for writes of `cap` bytes.
unsafe fn with<T>(
    handle: u64,
    out: *mut u8,
    cap: usize,
    f: impl FnOnce(&T) -> Option<String>,
) -> i64 {
    if handle == 0 || out.is_null() {
        return -1;
    }
    // SAFETY: the caller guarantees `handle` is a live `Arc<T>` pointer; borrowing it for the call
    // leaves its count alone.
    let object = unsafe { &*(handle as *const T) };
    match catch_unwind(AssertUnwindSafe(|| f(object))) {
        // SAFETY: as the caller guarantees for `out`.
        Ok(Some(text)) => unsafe { write_out(&text, out, cap) },
        Ok(None) | Err(_) => -1,
    }
}

/// [`with`] for an answer that may be none: [`NONE`] for `Some(None)`.
///
/// # Safety
/// As [`with`].
unsafe fn with_optional<T>(
    handle: u64,
    out: *mut u8,
    cap: usize,
    f: impl FnOnce(&T) -> Option<Option<String>>,
) -> i64 {
    let mut none = false;
    // SAFETY: as the caller guarantees.
    let n = unsafe {
        with::<T>(handle, out, cap, |o| {
            let answer = f(o)?;
            if answer.is_none() {
                none = true;
            }
            answer
        })
    };
    if none { NONE } else { n }
}

/// `NumberFormat.format(value)` for a JavaScript number: the text's UTF-8 length in `out`, or -1.
///
/// # Safety
/// `handle` must be a live `NumberFormat` handle and `out` valid for writes of `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn torso_format_fast_number_format(
    handle: u64,
    value: f64,
    out: *mut u8,
    cap: usize,
) -> i64 {
    // SAFETY: as the caller guarantees.
    unsafe {
        with::<NumberFormat>(handle, out, cap, |f| {
            f.0.format(&tf::NumberInput::Float(value)).ok()
        })
    }
}

/// `DateTimeFormat.format(epochMs)`: the text's UTF-8 length in `out`, or -1.
///
/// # Safety
/// `handle` must be a live `DateTimeFormat` handle and `out` valid for writes of `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn torso_format_fast_date_time_format(
    handle: u64,
    epoch_ms: f64,
    out: *mut u8,
    cap: usize,
) -> i64 {
    // SAFETY: as the caller guarantees.
    unsafe { with::<DateTimeFormat>(handle, out, cap, |f| f.0.format(epoch_ms).ok()) }
}

/// `NumberFormat.format` for a decimal string (a `BigInt`'s digits, or `"1234.50"`), formatted exactly:
/// the text's UTF-8 length in `out`, or -1.
///
/// # Safety
/// `handle` must be a live `NumberFormat` handle, `value` valid for reads of `value_len` bytes, and
/// `out` valid for writes of `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn torso_format_fast_number_format_decimal(
    handle: u64,
    value: *const u8,
    value_len: usize,
    out: *mut u8,
    cap: usize,
) -> i64 {
    // SAFETY: as the caller guarantees.
    let Some(value) = (unsafe { text(value, value_len) }) else {
        return -1;
    };
    // SAFETY: as the caller guarantees.
    unsafe {
        with::<NumberFormat>(handle, out, cap, |f| {
            f.0.format(&tf::NumberInput::Decimal(value.to_owned())).ok()
        })
    }
}

/// `PluralRules.select(value)`: the category's UTF-8 length in `out`, or -1.
///
/// # Safety
/// `handle` must be a live `PluralRules` handle and `out` valid for writes of `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn torso_format_fast_plural_rules_select(
    handle: u64,
    value: f64,
    out: *mut u8,
    cap: usize,
) -> i64 {
    // SAFETY: as the caller guarantees.
    unsafe {
        with::<PluralRules>(handle, out, cap, |f| {
            f.0.select(&tf::NumberInput::Float(value)).ok()
        })
    }
}

/// `RelativeTimeFormat.format(value, unit)`: the text's UTF-8 length in `out`, or -1.
///
/// # Safety
/// `handle` must be a live `RelativeTimeFormat` handle, `unit` valid for reads of `unit_len`
/// bytes, and `out` valid for writes of `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn torso_format_fast_relative_time_format(
    handle: u64,
    value: f64,
    unit: *const u8,
    unit_len: usize,
    out: *mut u8,
    cap: usize,
) -> i64 {
    // SAFETY: as the caller guarantees.
    let Some(unit) = (unsafe { text(unit, unit_len) }) else {
        return -1;
    };
    // SAFETY: as the caller guarantees.
    unsafe {
        with::<RelativeTimeFormat>(handle, out, cap, |f| {
            f.0.format(&tf::NumberInput::Float(value), unit).ok()
        })
    }
}

/// `DisplayNames.of(code)`: the name's UTF-8 length in `out`, [`NONE`] when there's no name, or -1.
///
/// # Safety
/// `handle` must be a live `DisplayNames` handle, `code` valid for reads of `code_len` bytes, and
/// `out` valid for writes of `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn torso_format_fast_display_names_of(
    handle: u64,
    code: *const u8,
    code_len: usize,
    out: *mut u8,
    cap: usize,
) -> i64 {
    // SAFETY: as the caller guarantees.
    let Some(code) = (unsafe { text(code, code_len) }) else {
        return -1;
    };
    // SAFETY: as the caller guarantees.
    unsafe { with_optional::<DisplayNames>(handle, out, cap, |f| f.0.of(code).ok()) }
}

/// `ListFormat.format(items)`. The items arrive as one buffer: each a 4-byte little-endian length,
/// then its UTF-8. The text's UTF-8 length in `out`, or -1.
///
/// # Safety
/// `handle` must be a live `ListFormat` handle, `items` valid for reads of `items_len` bytes, and
/// `out` valid for writes of `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn torso_format_fast_list_format(
    handle: u64,
    items: *const u8,
    items_len: usize,
    out: *mut u8,
    cap: usize,
) -> i64 {
    if items.is_null() && items_len > 0 {
        return -1;
    }
    let bytes = if items_len == 0 {
        &[][..]
    } else {
        // SAFETY: as the caller guarantees.
        unsafe { core::slice::from_raw_parts(items, items_len) }
    };
    let Some(list) = split_items(bytes) else {
        return -1;
    };
    // SAFETY: as the caller guarantees.
    unsafe { with::<ListFormat>(handle, out, cap, |f| Some(f.0.format(&list))) }
}

/// Reads length-prefixed UTF-8 items (4-byte little-endian lengths).
fn split_items(mut bytes: &[u8]) -> Option<Vec<String>> {
    let mut items = Vec::new();
    while !bytes.is_empty() {
        let (len, rest) = bytes.split_first_chunk::<4>()?;
        let len = usize::try_from(u32::from_le_bytes(*len)).ok()?;
        let item = rest.get(..len)?;
        items.push(core::str::from_utf8(item).ok()?.to_owned());
        bytes = &rest[len..];
    }
    Some(items)
}

/// `Collator.compare(x, y)`: -1, 0 or 1, or 2 when not handled here.
///
/// # Safety
/// `handle` must be a live `Collator` handle, and `x` and `y` valid for reads of their lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn torso_format_fast_collator_compare(
    handle: u64,
    x: *const u8,
    x_len: usize,
    y: *const u8,
    y_len: usize,
) -> i32 {
    // SAFETY: as the caller guarantees.
    let (Some(x), Some(y)) = (unsafe { text(x, x_len) }, unsafe { text(y, y_len) }) else {
        return 2;
    };
    if handle == 0 {
        return 2;
    }
    // SAFETY: the caller guarantees `handle` is a live `Collator`; borrowed for the call.
    let collator = unsafe { &*(handle as *const Collator) };
    catch_unwind(AssertUnwindSafe(|| i32::from(collator.0.compare(x, y)))).unwrap_or(2)
}
