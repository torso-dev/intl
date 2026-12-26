//! Torso Format: locale formatting with ICU4X and a pinned CLDR + tz data pack, so the same call
//! gives the same bytes on every device. The API mirrors `Intl`.

mod cache;
mod collator;
mod data;
mod datetime;
mod datetime_patterns;
mod display_names;
mod duration;
mod error;
mod list;
mod locale;
mod message;
mod number;
mod parts;
mod plural;
pub mod provider;
mod relative;
mod segmenter;
mod supported;

pub use cache::{
    clear_cache, collator, date_time_format, display_names, list_format, number_format,
    plural_rules, relative_time_format, segmenter,
};
pub use cache::{duration_format, message_format};
pub use collator::{Collator, CollatorOptions, ResolvedCollatorOptions};
pub use data::{is_loaded, load_pack, load_pack_file, load_static_pack, set_pack_file};
pub use datetime::{
    DateTimeFormat, DateTimeFormatOptions, ResolvedDateTimeFormatOptions, default_time_zone,
    set_default_time_zone, time_zone,
};
pub use display_names::{DisplayNames, DisplayNamesOptions, ResolvedDisplayNamesOptions};
pub use duration::{
    DurationFormat, DurationFormatOptions, DurationRecord, ResolvedDurationFormatOptions,
};
pub use error::{FormatError, Result};
pub use list::{ListFormat, ListFormatOptions, ResolvedListFormatOptions};
pub use locale::{canonical_locales, default_locale, set_default_locale, supported_locales_of};
pub use message::{
    MessageArgument, MessageDateTimeStyle, MessageFormat, MessageFormatOptions, MessageNumberStyle,
    MessagePart, MessageValue, ResolvedMessageFormatOptions,
};
pub use number::{
    NumberFormat, NumberFormatOptions, NumberInput, ResolvedNumberFormatOptions, supported_units,
};
pub use parts::FormatPart;
pub use plural::{PluralRules, PluralRulesOptions, ResolvedPluralRulesOptions};
pub use relative::{
    RelativeTimeFormat, RelativeTimeFormatOptions, ResolvedRelativeTimeFormatOptions,
};
pub use segmenter::{ResolvedSegmenterOptions, Segmenter, SegmenterOptions, Segments};
pub use supported::supported_values_of;

/// ICU `MessageFormat` 1 as `intl-messageformat` reads it, parsed into elements: the parser behind
/// [`MessageFormat`], public so Torso Intl can convert MF1 catalogues to `MessageFormat` 2 with
/// exactly the meaning they have here.
pub mod mf1 {
    pub use crate::message::parse::{
        DateStyle, Element, MAX_DEPTH, NumberStyle, Selector, SyntaxError, parse,
    };
    pub use crate::message::skeleton::NumberSkeleton;
}

/// Exact decimal arithmetic on number literals (`-12.5`, `1e21`), as message arguments use it.
pub use message::decimal::Dec as Decimal;

pub use locale::{character_direction, locale_fallbacks, maximize_locale};

/// The `jiff` this crate resolves zones with, re-exported so other crates
/// use the same types and, through [`time_zone`], the same pinned tz data, rather than
/// a second copy that could drift.
pub use jiff;

/// The CLDR release the data pack was built from.
pub const CLDR_VERSION: &str = "49.0.0";
/// The IANA tz release used for both zone offsets (bundled in `jiff`) and zone names (in the pack).
pub const TZDB_VERSION: &str = jiff_tzdb::VERSION;
/// The ICU4X release doing the formatting.
pub const ICU4X_VERSION: &str = "2.4.0";

/// The versions behind every formatted string, for logs and snapshot headers (`dataVersion`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataVersion {
    pub cldr: String,
    pub tzdb: String,
    pub icu4x: String,
    /// This crate's version.
    pub engine: String,
    /// Size of the loaded data pack in bytes, or 0 if none is loaded.
    pub pack_bytes: u64,
}

/// The CLDR, tz, ICU4X and engine versions in use.
pub fn data_version() -> DataVersion {
    DataVersion {
        cldr: CLDR_VERSION.to_owned(),
        tzdb: TZDB_VERSION.to_owned(),
        icu4x: ICU4X_VERSION.to_owned(),
        engine: env!("CARGO_PKG_VERSION").to_owned(),
        pack_bytes: data::pack().map_or(0, |p| p.size as u64),
    }
}
