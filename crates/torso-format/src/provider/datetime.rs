//! Date-time data ICU4X doesn't carry: CLDR's flexible day periods ("in the afternoon") and which
//! `dateStyle` patterns show the era.

use icu_provider::prelude::*;
use zerovec::{VarZeroVec, ZeroVec};

data_marker!(
    /// Per-locale [`DatetimeExtras`].
    DatetimeExtrasV1,
    DatetimeExtras<'static>,
);

icu_provider::data_struct!(
    DatetimeExtras<'_>,
    #[cfg(feature = "datagen")]
);

/// The CLDR day periods, in the order [`DatetimeExtras::day_period_names`] stores them.
pub const DAY_PERIODS: [&str; 12] = [
    "midnight",
    "noon",
    "morning1",
    "morning2",
    "afternoon1",
    "afternoon2",
    "evening1",
    "evening2",
    "night1",
    "night2",
    "am",
    "pm",
];
/// Index of `noon` in [`DAY_PERIODS`].
pub const NOON: usize = 1;
/// Index of `am` in [`DAY_PERIODS`].
pub const AM: usize = 10;
/// Index of `pm` in [`DAY_PERIODS`].
pub const PM: usize = 11;

/// The calendars [`DatetimeExtras::style_eras`] covers, by CLDR calendar name, in order.
pub const CALENDARS: [&str; 17] = [
    "buddhist",
    "chinese",
    "coptic",
    "dangi",
    "ethiopic",
    "ethiopic-amete-alem",
    "gregorian",
    "hebrew",
    "indian",
    "islamic",
    "islamic-civil",
    "islamic-rgsa",
    "islamic-tbla",
    "islamic-umalqura",
    "japanese",
    "persian",
    "roc",
];

/// The `dateStyle` lengths, in the bit order of [`DatetimeExtras::style_eras`].
pub const DATE_STYLES: [&str; 4] = ["full", "long", "medium", "short"];

/// Date-time data for one locale.
#[derive(Debug, Clone, PartialEq, yoke::Yokeable, zerofrom::ZeroFrom, serde::Deserialize)]
#[cfg_attr(feature = "datagen", derive(serde::Serialize, databake::Bake))]
#[cfg_attr(feature = "datagen", databake(path = torso_format::provider::datetime))]
pub struct DatetimeExtras<'data> {
    /// For each hour 0–23, the index in [`DAY_PERIODS`] of the period the locale's CLDR
    /// `dayPeriodRuleSet` puts it in (`from`/`before` rules; `at` rules are in `has_noon`).
    #[serde(borrow)]
    pub day_period_rules: ZeroVec<'data, u8>,
    /// Whether the rule set has `noon` at 12:00.
    pub has_noon: bool,
    /// Format-context day period names: narrow, then abbreviated, then wide, each in
    /// [`DAY_PERIODS`] order. Empty where the locale has no name.
    #[serde(borrow)]
    pub day_period_names: VarZeroVec<'data, str>,
    /// The `Bh`, `Bhm` and `Bhms` `availableFormats` patterns.
    #[serde(borrow)]
    pub flexible_patterns: VarZeroVec<'data, str>,
    /// For each of [`CALENDARS`], a bit per [`DATE_STYLES`] entry (bit 0 = full) set when that
    /// `dateFormats` pattern has an era field (`G`).
    #[serde(borrow)]
    pub style_eras: ZeroVec<'data, u8>,
    /// Gregorian `intervalFormats`, each `skeleton` [`INTERVAL_SEPARATOR`] greatest-difference
    /// field [`INTERVAL_SEPARATOR`] pattern, sorted; the first entry, with an empty skeleton and
    /// field, is `intervalFormatFallback` (`{0} – {1}`).
    #[serde(borrow)]
    pub interval_formats: VarZeroVec<'data, str>,
    /// The Chinese, then Dangi, `dateFormats` full, long and medium patterns, each only where it
    /// shows the cyclic year (`U`) and empty otherwise.
    #[serde(borrow)]
    pub cyclic_patterns: VarZeroVec<'data, str>,
    /// The Gregorian `availableFormats` patterns for [`ABBR_MONTH_SKELETONS`], in order: what
    /// `Intl` gives for `month: "short"` (ja `yMMMd` → "y年M月d日", fi → "d.M.y").
    #[serde(borrow)]
    pub abbr_month_patterns: VarZeroVec<'data, str>,
    /// The Gregorian `availableFormats` patterns for [`TIME_SKELETONS`] (empty where CLDR has
    /// none), then the `dateTimeFormats` glue patterns for [`DATE_STYLES`] (`{1}, {0}`), then
    /// the `Timezone` `appendItems` pattern (`{0} {1}`), then the `dateTimeFormats-atTime` glue
    /// patterns (`{1} 'at' {0}`): what ICU's pattern generator combines component bags with time
    /// fields from.
    #[serde(borrow)]
    pub time_patterns: VarZeroVec<'data, str>,
}

/// The skeletons of the first entries of [`DatetimeExtras::time_patterns`]: an hour alone, a
/// weekday with a time, and an hour with a generic zone.
pub const TIME_SKELETONS: [&str; 10] = [
    "h", "H", "Eh", "EH", "Ehm", "EHm", "Ehms", "EHms", "hv", "Hv",
];

/// The skeletons of [`DatetimeExtras::abbr_month_patterns`].
pub const ABBR_MONTH_SKELETONS: [&str; 5] = ["yMMMd", "yMMM", "MMMd", "yMMMEd", "MMMEd"];

/// Separates the columns of [`DatetimeExtras::interval_formats`] entries.
pub const INTERVAL_SEPARATOR: char = '\u{1f}';

impl DatetimeExtras<'_> {
    /// The `intervalFormatFallback` pattern, `{0} – {1}`.
    pub fn interval_fallback(&self) -> Option<&str> {
        self.interval_formats
            .get(0)?
            .strip_prefix(INTERVAL_SEPARATOR)?
            .strip_prefix(INTERVAL_SEPARATOR)
    }

    /// The interval formats as (skeleton, greatest-difference field, pattern).
    pub fn intervals(&self) -> impl Iterator<Item = (&str, &str, &str)> {
        self.interval_formats.iter().skip(1).filter_map(|e| {
            let mut it = e.splitn(3, INTERVAL_SEPARATOR);
            Some((it.next()?, it.next()?, it.next()?))
        })
    }

    /// The CLDR `dateFormats` pattern for `style` in the Chinese or Dangi `calendar` (CLDR
    /// name), if it shows the cyclic year.
    pub fn cyclic_pattern(&self, calendar: &str, style: &str) -> Option<&str> {
        let c = ["chinese", "dangi"].iter().position(|c| *c == calendar)?;
        let s = ["full", "long", "medium"]
            .iter()
            .position(|s| *s == style)?;
        self.cyclic_patterns
            .get(c * 3 + s)
            .filter(|p| !p.is_empty())
    }

    /// The `availableFormats` pattern for `skeleton`, one of [`ABBR_MONTH_SKELETONS`].
    pub fn abbr_month_pattern(&self, skeleton: &str) -> Option<&str> {
        let i = ABBR_MONTH_SKELETONS.iter().position(|s| *s == skeleton)?;
        self.abbr_month_patterns.get(i).filter(|p| !p.is_empty())
    }

    /// The `availableFormats` pattern for `skeleton`, one of [`TIME_SKELETONS`].
    pub fn time_pattern(&self, skeleton: &str) -> Option<&str> {
        let i = TIME_SKELETONS.iter().position(|s| *s == skeleton)?;
        self.time_patterns.get(i).filter(|p| !p.is_empty())
    }

    /// The `dateTimeFormats` pattern joining a date (`{1}`) and a time (`{0}`) for `length`,
    /// one of [`DATE_STYLES`].
    pub fn glue(&self, length: &str) -> Option<&str> {
        let i = DATE_STYLES.iter().position(|s| *s == length)?;
        self.time_patterns
            .get(TIME_SKELETONS.len() + i)
            .filter(|p| !p.is_empty())
    }

    /// The `dateTimeFormats-atTime` pattern for `length` (en long: `{1} 'at' {0}`), which ICU's
    /// pattern generator joins a date and a time with, or the plain one where there's none.
    pub fn at_time_glue(&self, length: &str) -> Option<&str> {
        let i = DATE_STYLES.iter().position(|s| *s == length)?;
        self.time_patterns
            .get(TIME_SKELETONS.len() + DATE_STYLES.len() + 1 + i)
            .filter(|p| !p.is_empty())
            .or_else(|| self.glue(length))
    }

    /// The `appendItems` pattern adding a zone (`{1}`) to a pattern without one (`{0}`).
    pub fn zone_append(&self) -> Option<&str> {
        self.time_patterns
            .get(TIME_SKELETONS.len() + DATE_STYLES.len())
            .filter(|p| !p.is_empty())
    }

    /// Number of names per width in [`Self::day_period_names`].
    pub const NAMES_PER_WIDTH: usize = DAY_PERIODS.len();

    /// The day period name for `period` at `width` (0 narrow, 1 abbreviated, 2 wide), if any.
    pub fn day_period_name(&self, width: usize, period: usize) -> Option<&str> {
        self.day_period_names
            .get(width * Self::NAMES_PER_WIDTH + period)
            .filter(|s| !s.is_empty())
    }

    /// Whether `calendar`'s (CLDR name) `dateFormats` pattern for `style` shows the era.
    pub fn style_has_era(&self, calendar: &str, style: &str) -> bool {
        let (Some(c), Some(s)) = (
            CALENDARS.iter().position(|c| *c == calendar),
            DATE_STYLES.iter().position(|d| *d == style),
        ) else {
            return false;
        };
        self.style_eras
            .get(c)
            .is_some_and(|bits| bits & (1 << s) != 0)
    }
}
