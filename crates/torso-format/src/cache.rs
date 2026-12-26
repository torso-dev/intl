//! Formatters cached by locale list and options. Construction is the expensive part (data lookup,
//! pattern selection), so a screen that builds `new NumberFormat('fr', opts)` per row gets one.

use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Arc, Mutex, OnceLock};

use crate::error::Result;
use crate::{
    Collator, CollatorOptions, DisplayNames, DisplayNamesOptions, Segmenter, SegmenterOptions,
};
use crate::{
    DateTimeFormat, DateTimeFormatOptions, ListFormat, ListFormatOptions, NumberFormat,
    NumberFormatOptions, PluralRules, PluralRulesOptions, RelativeTimeFormat,
    RelativeTimeFormatOptions,
};
use crate::{DurationFormat, DurationFormatOptions, MessageFormat, MessageFormatOptions};

/// Entries per formatter type. Past this the cache is cleared rather than tracking recency:
/// apps use a handful of formatters, so hitting it means options are being generated per call.
const CAPACITY: usize = 256;

struct Cache<K, V>(OnceLock<Mutex<HashMap<K, Arc<V>>>>);

impl<K: Hash + Eq + Clone, V> Cache<K, V> {
    const fn new() -> Self {
        Self(OnceLock::new())
    }

    fn get_or_try(&self, key: &K, build: impl FnOnce() -> Result<V>) -> Result<Arc<V>> {
        let map = self.0.get_or_init(|| Mutex::new(HashMap::new()));
        if let Ok(guard) = map.lock()
            && let Some(v) = guard.get(key)
        {
            return Ok(Arc::clone(v));
        }
        // Built outside the lock; a race builds twice and keeps one, which is harmless.
        let value = Arc::new(build()?);
        if let Ok(mut guard) = map.lock() {
            if guard.len() >= CAPACITY {
                guard.clear();
            }
            guard
                .entry(key.clone())
                .or_insert_with(|| Arc::clone(&value));
        }
        Ok(value)
    }

    fn clear(&self) {
        if let Some(m) = self.0.get()
            && let Ok(mut g) = m.lock()
        {
            g.clear();
        }
    }
}

macro_rules! cached {
    ($(#[$doc:meta])* $fn:ident, $cache:ident, $ty:ty, $opts:ty $(, $component:literal)?) => {
        static $cache: Cache<(Vec<String>, $opts, String, String), $ty> = Cache::new();
        $(#[$doc])*
        pub fn $fn(locales: &[String], options: &$opts) -> Result<Arc<$ty>> {
            // The defaults are part of the key: a formatter built for one default locale or zone
            // must not be handed out after the default changes.
            let key = (locales.to_vec(), options.clone(), crate::default_locale(), crate::default_time_zone());
            $cache.get_or_try(&key, || {
                let built = <$ty>::new(locales, options);
                $(let built = built.map_err(crate::error::in_component($component));)?
                built
            })
        }
    };
}

cached!(
    /// A shared `NumberFormat` for these locales and options.
    number_format, NUMBER, NumberFormat, NumberFormatOptions, "numbers"
);
cached!(
    /// A shared `DateTimeFormat` for these locales and options.
    date_time_format, DATE_TIME, DateTimeFormat, DateTimeFormatOptions, "dates"
);
cached!(
    /// A shared `PluralRules` for these locales and options.
    plural_rules, PLURAL, PluralRules, PluralRulesOptions, "plurals"
);
cached!(
    /// A shared `ListFormat` for these locales and options.
    list_format, LIST, ListFormat, ListFormatOptions, "lists"
);
cached!(
    /// A shared `RelativeTimeFormat` for these locales and options.
    relative_time_format, RELATIVE, RelativeTimeFormat, RelativeTimeFormatOptions, "relative"
);

cached!(
    /// A shared `DisplayNames` for these locales and options.
    display_names, DISPLAY_NAMES, DisplayNames, DisplayNamesOptions
);
cached!(
    /// A shared `Collator` for these locales and options.
    collator, COLLATOR, Collator, CollatorOptions
);
cached!(
    /// A shared `Segmenter` for these locales and options.
    segmenter, SEGMENTER, Segmenter, SegmenterOptions
);

cached!(
    /// A shared `DurationFormat` for these locales and options.
    duration_format, DURATION, DurationFormat, DurationFormatOptions
);

type MessageKey = (String, Vec<String>, MessageFormatOptions, String, String);
static MESSAGE: Cache<MessageKey, MessageFormat> = Cache::new();

/// A shared, already-parsed `MessageFormat` for this message, locales and options.
pub fn message_format(
    message: &str,
    locales: &[String],
    options: &MessageFormatOptions,
) -> Result<Arc<MessageFormat>> {
    let key = (
        message.to_owned(),
        locales.to_vec(),
        options.clone(),
        crate::default_locale(),
        crate::default_time_zone(),
    );
    MESSAGE.get_or_try(&key, || MessageFormat::new(message, locales, options))
}

/// Drops every cached formatter (formatters already handed out keep working).
pub fn clear_cache() {
    NUMBER.clear();
    DATE_TIME.clear();
    PLURAL.clear();
    LIST.clear();
    RELATIVE.clear();
    DURATION.clear();
    MESSAGE.clear();
    DISPLAY_NAMES.clear();
    COLLATOR.clear();
    SEGMENTER.clear();
}
