//! `Intl.Segmenter` (ECMA-402 §18): grapheme, word and sentence boundaries with ICU4X's
//! segmenters. Thai, Lao, Khmer, Burmese, Chinese and Japanese words are found with dictionaries,
//! as ICU does, so output matches browsers' rather than ICU4X's LSTM models.
//!
//! Boundaries are returned as UTF-16 offsets, since that's what a JavaScript string indexes by;
//! the bindings build the `Segments` object from them lazily.

use icu_locale::LanguageIdentifier;
use icu_segmenter::options::{SentenceBreakOptions, WordBreakOptions};
use icu_segmenter::{GraphemeClusterSegmenter, SentenceSegmenter, WordSegmenter};

use crate::data;
use crate::error::{Result, in_component, range};
use crate::locale as loc;

const COMPONENT: &str = "segmentation";

/// The options bag of `new Intl.Segmenter(locales, options)`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct SegmenterOptions {
    /// `"grapheme"` (default), `"word"` or `"sentence"`.
    pub granularity: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSegmenterOptions {
    pub locale: String,
    pub granularity: String,
}

/// Where a string breaks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Segments {
    /// UTF-16 offsets of every boundary, from 0 to the string's length inclusive. Segment `i`
    /// runs from `boundaries[i]` to `boundaries[i + 1]`.
    pub boundaries: Vec<u32>,
    /// For word granularity, whether segment `i` is a word (letters, numbers, ideographs) rather
    /// than spaces or punctuation. Empty for other granularities.
    pub word_like: Vec<bool>,
}

#[derive(Debug)]
enum Inner {
    Grapheme(GraphemeClusterSegmenter),
    // Graphemes help fix word types; see `word_like_without_marks`.
    Word(Box<(WordSegmenter, GraphemeClusterSegmenter)>),
    Sentence(SentenceSegmenter),
}

/// A compiled `Intl.Segmenter`.
#[derive(Debug)]
pub struct Segmenter {
    inner: Inner,
    resolved: ResolvedSegmenterOptions,
}

impl Segmenter {
    /// `new Intl.Segmenter(locales, options)`, ECMA-402 §18.1.1.
    pub fn new(locales: &[String], options: &SegmenterOptions) -> Result<Self> {
        data::require("segmentation")?;
        let locale = loc::resolve(locales, &[])?;
        let granularity = match options.granularity.as_deref() {
            None | Some("grapheme") => "grapheme",
            Some("word") => "word",
            Some("sentence") => "sentence",
            Some(v) => {
                return Err(range(format!(
                    "Value {v} out of range for Intl.Segmenter options property granularity"
                )));
            }
        };
        let provider = data::provider()?;
        let content: &LanguageIdentifier = &locale.id;
        let inner = match granularity {
            "word" => {
                let mut opts = WordBreakOptions::default();
                opts.content_locale = Some(content);
                Inner::Word(Box::new((
                    WordSegmenter::try_new_dictionary_with_buffer_provider(provider, opts)
                        .map_err(in_component(COMPONENT))?,
                    GraphemeClusterSegmenter::try_new_with_buffer_provider(provider)
                        .map_err(in_component(COMPONENT))?,
                )))
            }
            "sentence" => {
                let mut opts = SentenceBreakOptions::default();
                opts.content_locale = Some(content);
                Inner::Sentence(
                    SentenceSegmenter::try_new_with_buffer_provider(provider, opts)
                        .map_err(in_component(COMPONENT))?,
                )
            }
            _ => Inner::Grapheme(
                GraphemeClusterSegmenter::try_new_with_buffer_provider(provider)
                    .map_err(in_component(COMPONENT))?,
            ),
        };
        Ok(Self {
            inner,
            resolved: ResolvedSegmenterOptions {
                locale: locale.to_string(),
                granularity: granularity.to_owned(),
            },
        })
    }

    pub fn resolved_options(&self) -> &ResolvedSegmenterOptions {
        &self.resolved
    }

    /// Segments a string.
    pub fn segment(&self, input: &str) -> Segments {
        let utf16: Vec<u16> = input.encode_utf16().collect();
        self.segment_utf16(&utf16)
    }

    /// Segments UTF-16 text, such as a JavaScript string's code units.
    pub fn segment_utf16(&self, input: &[u16]) -> Segments {
        let mut out = Segments::default();
        if input.is_empty() {
            out.boundaries.push(0);
            return out;
        }
        // Offsets past u32::MAX can't occur: JavaScript strings are shorter than 2^30.
        let offset = |i: usize| u32::try_from(i).unwrap_or(u32::MAX);
        match &self.inner {
            Inner::Grapheme(s) => {
                out.boundaries = s.as_borrowed().segment_utf16(input).map(offset).collect();
            }
            Inner::Sentence(s) => {
                out.boundaries = s.as_borrowed().segment_utf16(input).map(offset).collect();
            }
            Inner::Word(s) => {
                let (words, graphemes) = (s.0.as_borrowed(), s.1.as_borrowed());
                let mut it = words.segment_utf16(input);
                let mut start = 0;
                while let Some(end) = it.next() {
                    if end > 0 {
                        let mut like = it.is_word_like();
                        if !like && end > start + 1 {
                            like = word_like_without_marks(words, graphemes, &input[start..end]);
                        }
                        out.word_like.push(like);
                    }
                    out.boundaries.push(offset(end));
                    start = end;
                }
            }
        }
        // ICU4X's iterators always start at 0 and end at the length; make sure regardless.
        if out.boundaries.first() != Some(&0) {
            out.boundaries.insert(0, 0);
            if matches!(self.inner, Inner::Word(_)) {
                out.word_like.insert(0, false);
            }
        }
        let len = offset(input.len());
        if out.boundaries.last() != Some(&len) {
            out.boundaries.push(len);
            if matches!(self.inner, Inner::Word(_)) {
                out.word_like.push(false);
            }
        }
        out
    }
}

impl Segmenter {
    /// For word granularity, the UTF-8 byte ranges of the word-like segments of `input`, in
    /// order: what a search index tokenises. A segment counts as a word when ICU4X says so or
    /// when it holds a letter or digit (a word ending in a combining mark). Empty for other
    /// granularities.
    pub fn word_spans(&self, input: &str) -> Vec<(usize, usize)> {
        let Inner::Word(s) = &self.inner else {
            return Vec::new();
        };
        let words = s.0.as_borrowed();
        let mut out = Vec::new();
        let mut it = words.segment_str(input);
        let mut start = 0;
        while let Some(end) = it.next() {
            if end > start {
                let like = it.is_word_like()
                    || input
                        .get(start..end)
                        .is_some_and(|w| w.chars().any(char::is_alphanumeric));
                if like {
                    out.push((start, end));
                }
            }
            start = end;
        }
        out
    }
}

/// ICU4X takes a word's type from the rule status at its last character, so a word ending in a
/// combining mark (`e` + U+0301) reads as not word-like, unlike in ICU. Strip each grapheme of
/// the segment to its first code point and ask again: a real word stays one word-like segment.
fn word_like_without_marks(
    words: icu_segmenter::WordSegmenterBorrowed<'_>,
    graphemes: icu_segmenter::GraphemeClusterSegmenterBorrowed<'_>,
    segment: &[u16],
) -> bool {
    let mut bases: Vec<u16> = Vec::with_capacity(segment.len());
    let mut marked = false;
    let mut start = 0;
    for end in graphemes.segment_utf16(segment).skip(1) {
        let Some(cluster) = segment.get(start..end) else {
            return false;
        };
        let base = match cluster {
            [hi, lo, ..] if (0xD800..0xDC00).contains(hi) && (0xDC00..0xE000).contains(lo) => 2,
            _ => 1,
        };
        marked |= cluster.len() > base;
        bases.extend_from_slice(&cluster[..base.min(cluster.len())]);
        start = end;
    }
    if !marked {
        return false;
    }
    let mut it = words.segment_utf16(&bases);
    let _ = it.next();
    it.next() == Some(bases.len()) && it.is_word_like()
}
