#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

mod language;
pub use language::Language;

use regex::Regex;
use std::collections::VecDeque;
use std::fmt;
use std::ops::Range;

/// Whether a separator is dropped, or kept at the start/end of a chunk.
/// Mirrors upstream `keep_separator`: `False` = `No`, `True` = `Start`,
/// `"start"` = `Start`, `"end"` = `End`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeepSeparator {
    #[default]
    No,
    Start,
    End,
}

#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    InvalidConfig(String),
    Regex(regex::Error),
    /// Language has no separator table upstream (currently only Perl).
    UnsupportedLanguage(Language),
    /// Pattern shape upstream Python crashes on (capture-group gluing in
    /// keep-separator mode); reported instead of panicking.
    UnsupportedPattern(String),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidConfig(m) => write!(f, "{m}"),
            Error::Regex(e) => write!(f, "invalid separator regex: {e}"),
            Error::UnsupportedLanguage(lang) => {
                write!(f, "language {lang:?} is not implemented yet")
            }
            Error::UnsupportedPattern(m) => write!(f, "unsupported separator pattern: {m}"),
        }
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Regex(e) => Some(e),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub chunk_size: usize,
    pub chunk_overlap: usize,
    /// `None` (default) means the splitter's own default, matching upstream
    /// constructors: `No` for [`CharacterTextSplitter`], `Start` for
    /// [`RecursiveCharacterTextSplitter`]. `Some(KeepSeparator::No)` is an
    /// explicit choice and is respected by both splitters.
    pub keep_separator: Option<KeepSeparator>,
    pub strip_whitespace: bool,
    pub add_start_index: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            chunk_size: 4000,
            chunk_overlap: 200,
            keep_separator: None,
            strip_whitespace: true,
            add_start_index: false,
        }
    }
}
impl Config {
    pub fn new(chunk_size: usize, chunk_overlap: usize) -> Self {
        Self {
            chunk_size,
            chunk_overlap,
            ..Self::default()
        }
    }
    fn validate(&self) -> Result<(), Error> {
        if self.chunk_size == 0 {
            return Err(Error::InvalidConfig(format!(
                "chunk_size must be > 0, got {}",
                self.chunk_size
            )));
        }
        if self.chunk_overlap > self.chunk_size {
            return Err(Error::InvalidConfig(format!(
                "Got a larger chunk overlap ({}) than chunk size ({}), should be smaller.",
                self.chunk_overlap, self.chunk_size
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub text: String,
    /// Character offset of the chunk in the source text when
    /// `add_start_index` is set, else `None`. `-1` when the chunk is not
    /// found in the source (can happen with the upstream regex-separator
    /// re-insertion quirk), matching Python `str.find`.
    pub start_index: Option<i64>,
}

fn len(s: &str) -> usize {
    s.chars().count()
}

/// Python `str.strip()` whitespace: Unicode `White_Space` plus the
/// information separators U+001C..=U+001F, which Rust `char::is_whitespace`
/// excludes but Python `str.isspace()` includes.
fn is_python_whitespace(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

fn join_docs(docs: &VecDeque<String>, separator: &str, strip: bool) -> Option<String> {
    let mut text = docs
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(separator);
    if strip {
        text = text.trim_matches(is_python_whitespace).to_owned();
    }
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn merge_splits(cfg: &Config, splits: Vec<String>, separator: &str) -> Vec<String> {
    let separator_len = len(separator);
    let mut docs = Vec::new();
    let mut current: VecDeque<String> = VecDeque::new();
    let mut total = 0usize;
    for d in splits {
        let len_ = len(&d);
        if total + len_ + if current.is_empty() { 0 } else { separator_len } > cfg.chunk_size
            && !current.is_empty()
        {
            if let Some(doc) = join_docs(&current, separator, cfg.strip_whitespace) {
                docs.push(doc);
            }
            while total > cfg.chunk_overlap
                || (total + len_ + if current.is_empty() { 0 } else { separator_len }
                    > cfg.chunk_size
                    && total > 0)
            {
                let first = current.pop_front().expect("total>0 implies non-empty");
                total -= len(&first) + if current.is_empty() { 0 } else { separator_len };
            }
        }
        current.push_back(d);
        total += len_ + if current.len() > 1 { separator_len } else { 0 };
    }
    if let Some(doc) = join_docs(&current, separator, cfg.strip_whitespace) {
        docs.push(doc);
    }
    docs
}

/// One regex match: whole-match byte range plus capture-group ranges
/// (`None` for a group that did not participate, as in Python `re.split`).
type Match = (usize, usize, Vec<Option<(usize, usize)>>);

/// Iterate matches with Python `re.finditer`/`re.split` empty-match
/// semantics: an empty match immediately after a non-empty match (or at the
/// start/end) is yielded, then scanning advances one character. Rust's
/// `captures_iter` skips those adjacent empty matches, so drive
/// `captures_at` manually. Known corner: a pattern whose empty alternative
/// wins at a position where a non-empty alternative also matches (e.g.
/// `x*|a` on `"a"`) may miss that non-empty match; see README deviations.
fn regex_matches(re: &Regex, text: &str) -> Vec<Match> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    let mut prev_empty_at: Option<usize> = None;
    while pos <= text.len() {
        let Some(caps) = re.captures_at(text, pos) else {
            break;
        };
        let m = caps.get(0).expect("group 0 always present");
        if m.start() == m.end() && prev_empty_at == Some(m.start()) {
            // Same empty match again: advance one character past it.
            if m.start() >= text.len() {
                break;
            }
            pos = m.start()
                + text[m.start()..]
                    .chars()
                    .next()
                    .expect("start < len")
                    .len_utf8();
            prev_empty_at = None;
            continue;
        }
        let groups = (1..caps.len())
            .map(|i| caps.get(i).map(|g| (g.start(), g.end())))
            .collect();
        out.push((m.start(), m.end(), groups));
        if m.start() == m.end() {
            prev_empty_at = Some(m.start());
            pos = m.start();
        } else {
            prev_empty_at = None;
            pos = m.end();
        }
    }
    out
}

fn concat_part(a: &Option<String>, b: &Option<String>) -> Result<String, Error> {
    match (a, b) {
        (Some(a), Some(b)) => Ok(format!("{a}{b}")),
        // Python raises TypeError concatenating a non-participating
        // capture group (None) in keep-separator mode.
        _ => Err(Error::UnsupportedPattern(
            "capture group did not participate in a match; upstream Python \
             raises TypeError for this pattern in keep-separator mode"
                .into(),
        )),
    }
}

/// Split on a literal or regex separator, replicating upstream
/// `_split_text_with_regex`, including capture-group pieces in the
/// `re.split` output and the keep-start/keep-end gluing over that list.
fn split_with(
    text: &str,
    separator: &str,
    compiled: Option<&Regex>,
    keep: KeepSeparator,
) -> Result<Vec<String>, Error> {
    if separator.is_empty() {
        // Upstream: `splits = list(text)`, keep mode ignored. Only reached
        // via RecursiveCharacterTextSplitter; CharacterTextSplitter rejects
        // an empty separator at construction.
        return Ok(text.chars().map(|c| c.to_string()).collect());
    }
    let matches: Vec<Match> = match compiled {
        Some(re) => regex_matches(re, text),
        None => {
            let mut v = Vec::new();
            let mut start = 0;
            while let Some(i) = text[start..].find(separator) {
                let s = start + i;
                v.push((s, s + separator.len(), Vec::new()));
                start = s + separator.len();
            }
            v
        }
    };
    // Parts as Python `re.split` yields them: [pre, (whole if keep),
    // group1, group2, ..., mid, ..., post]. Upstream wraps the pattern in a
    // capture group when keeping the separator, which puts the whole match
    // before any inner groups; synthesising it here is equivalent.
    let mut parts: Vec<Option<String>> = Vec::new();
    let mut prev = 0;
    for (s, e, groups) in &matches {
        parts.push(Some(text[prev..*s].to_owned()));
        if keep != KeepSeparator::No {
            parts.push(Some(text[*s..*e].to_owned()));
        }
        for g in groups {
            parts.push(g.map(|(gs, ge)| text[gs..ge].to_owned()));
        }
        prev = *e;
    }
    parts.push(Some(text[prev..].to_owned()));

    let splits: Vec<Option<String>> = match keep {
        KeepSeparator::No => parts,
        KeepSeparator::End => {
            let mut v: Vec<Option<String>> = Vec::new();
            let mut i = 0;
            while i + 1 < parts.len() {
                v.push(Some(concat_part(&parts[i], &parts[i + 1])?));
                i += 2;
            }
            if parts.len() % 2 == 0 {
                v.push(parts[parts.len() - 1].clone());
            }
            v.push(parts[parts.len() - 1].clone());
            v
        }
        KeepSeparator::Start => {
            let mut v: Vec<Option<String>> = Vec::new();
            let mut i = 1;
            while i < parts.len() {
                if i + 1 >= parts.len() {
                    // Python raises IndexError here (odd capture-group
                    // count with an odd number of matches).
                    return Err(Error::UnsupportedPattern(
                        "capture-group count makes upstream keep-separator \
                         gluing index past the split list; upstream Python \
                         raises IndexError for this pattern"
                            .into(),
                    ));
                }
                v.push(Some(concat_part(&parts[i], &parts[i + 1])?));
                i += 2;
            }
            if parts.len() % 2 == 0 {
                v.push(parts[parts.len() - 1].clone());
            }
            let mut out = vec![parts[0].clone()];
            out.extend(v);
            out
        }
    };
    Ok(splits
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect())
}

fn create_documents(cfg: &Config, texts: &[&str], chunks: Vec<Vec<String>>) -> Vec<Document> {
    let mut out = Vec::new();
    for (text, chunk_list) in texts.iter().zip(chunks) {
        let text_chars: Vec<char> = text.chars().collect();
        let mut index: i64 = 0;
        let mut previous_chunk_len: i64 = 0;
        for chunk in chunk_list {
            let start_index = if cfg.add_start_index {
                let offset =
                    (index + previous_chunk_len - cfg.chunk_overlap as i64).max(0) as usize;
                let needle: Vec<char> = chunk.chars().collect();
                // Mirror Python text.find(chunk, offset): -1 when absent,
                // including a chunk longer than the text (regex-separator
                // re-insertion quirk) or an offset past the end.
                let found = if needle.is_empty() {
                    (offset <= text_chars.len()).then_some(offset)
                } else if offset + needle.len() > text_chars.len() {
                    None
                } else {
                    (offset..=text_chars.len() - needle.len())
                        .find(|&i| text_chars[i..i + needle.len()] == needle[..])
                };
                index = found.map(|i| i as i64).unwrap_or(-1);
                previous_chunk_len = len(&chunk) as i64;
                Some(index)
            } else {
                None
            };
            out.push(Document {
                text: chunk,
                start_index,
            });
        }
    }
    out
}

fn compile_separator(separator: &str, is_regex: bool) -> Result<Option<Regex>, Error> {
    if is_regex && !separator.is_empty() {
        Ok(Some(Regex::new(separator).map_err(Error::Regex)?))
    } else {
        Ok(None)
    }
}

#[derive(Debug, Clone)]
pub struct CharacterTextSplitter {
    cfg: Config,
    keep: KeepSeparator,
    separator: String,
    is_separator_regex: bool,
    compiled: Option<Regex>,
}
impl CharacterTextSplitter {
    pub fn new(cfg: Config) -> Self {
        let keep = cfg.keep_separator.unwrap_or(KeepSeparator::No);
        Self {
            cfg,
            keep,
            separator: "\n\n".into(),
            is_separator_regex: false,
            compiled: None,
        }
    }
    pub fn with_keep_separator(mut self, keep: KeepSeparator) -> Self {
        self.keep = keep;
        self
    }
    /// Set the separator, validating it now: an empty separator is an
    /// error (deliberate deviation; upstream Python silently splits into
    /// characters), and an invalid regex fails here, not at split time.
    pub fn separator(
        mut self,
        separator: impl Into<String>,
        is_regex: bool,
    ) -> Result<Self, Error> {
        let separator = separator.into();
        if separator.is_empty() {
            return Err(Error::InvalidConfig(
                "separator must not be empty; use RecursiveCharacterTextSplitter \
                 with an empty separator for character splitting"
                    .into(),
            ));
        }
        self.compiled = compile_separator(&separator, is_regex)?;
        self.separator = separator;
        self.is_separator_regex = is_regex;
        Ok(self)
    }
    pub fn split_text(&self, text: &str) -> Result<Vec<String>, Error> {
        self.cfg.validate()?;
        let splits = split_with(text, &self.separator, self.compiled.as_ref(), self.keep)?;
        let is_lookaround = self.is_separator_regex
            && ["(?=", "(?<!", "(?<=", "(?!"]
                .iter()
                .any(|p| self.separator.starts_with(p));
        let merge_sep = if self.keep != KeepSeparator::No || is_lookaround {
            ""
        } else {
            &self.separator
        };
        Ok(merge_splits(&self.cfg, splits, merge_sep))
    }
    pub fn create_documents(&self, texts: &[&str]) -> Result<Vec<Document>, Error> {
        let chunks = texts
            .iter()
            .map(|t| self.split_text(t))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(create_documents(&self.cfg, texts, chunks))
    }
}

#[derive(Debug, Clone)]
pub struct RecursiveCharacterTextSplitter {
    cfg: Config,
    keep: KeepSeparator,
    separators: Vec<String>,
    compiled: Vec<Option<Regex>>,
    is_separator_regex: bool,
}
impl RecursiveCharacterTextSplitter {
    pub fn new(cfg: Config) -> Self {
        // Upstream default keep_separator=True (= Start) for the recursive
        // splitter; an explicit Some(No) in Config is respected.
        let keep = cfg.keep_separator.unwrap_or(KeepSeparator::Start);
        let separators: Vec<String> = ["\n\n", "\n", " ", ""]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let compiled = vec![None; separators.len()];
        Self {
            cfg,
            keep,
            separators,
            compiled,
            is_separator_regex: false,
        }
    }
    pub fn with_keep_separator(mut self, keep: KeepSeparator) -> Self {
        self.keep = keep;
        self
    }
    /// Set the separator list, validating every regex now (not lazily at
    /// split time). An empty list resets to the upstream default
    /// `["\n\n", "\n", " ", ""]`, matching upstream `separators or default`.
    /// An empty-string entry means character splitting, as upstream.
    pub fn separators(mut self, separators: Vec<String>, is_regex: bool) -> Result<Self, Error> {
        let separators = if separators.is_empty() {
            ["\n\n", "\n", " ", ""]
                .iter()
                .map(|s| s.to_string())
                .collect()
        } else {
            separators
        };
        self.compiled = separators
            .iter()
            .map(|s| compile_separator(s, is_regex))
            .collect::<Result<Vec<_>, _>>()?;
        self.separators = separators;
        self.is_separator_regex = is_regex;
        Ok(self)
    }
    pub fn from_language(cfg: Config, language: Language) -> Result<Self, Error> {
        let seps = language
            .separators()
            .ok_or(Error::UnsupportedLanguage(language))?;
        Self::new(cfg).separators(seps.iter().map(|s| s.to_string()).collect(), true)
    }
    fn split_inner(
        &self,
        text: &str,
        range: Range<usize>,
        depth: usize,
    ) -> Result<Vec<String>, Error> {
        let mut chosen = range.end - 1;
        let mut new_range = range.end..range.end;
        for i in range.clone() {
            let s = &self.separators[i];
            if s.is_empty() {
                chosen = i;
                new_range = range.end..range.end;
                break;
            }
            let found = match &self.compiled[i] {
                Some(re) => re.is_match(text),
                None => text.contains(s.as_str()),
            };
            if found {
                chosen = i;
                new_range = i + 1..range.end;
                break;
            }
        }
        let separator = &self.separators[chosen];
        let splits = split_with(text, separator, self.compiled[chosen].as_ref(), self.keep)?;
        let merge_sep = if self.keep != KeepSeparator::No {
            ""
        } else {
            separator.as_str()
        };
        let mut final_chunks = Vec::new();
        let mut good: Vec<String> = Vec::new();
        for s in splits {
            if len(&s) < self.cfg.chunk_size {
                good.push(s);
            } else {
                if !good.is_empty() {
                    final_chunks.extend(merge_splits(
                        &self.cfg,
                        std::mem::take(&mut good),
                        merge_sep,
                    ));
                }
                if new_range.is_empty() || depth >= 512 {
                    final_chunks.push(s);
                } else {
                    final_chunks.extend(self.split_inner(&s, new_range.clone(), depth + 1)?);
                }
            }
        }
        if !good.is_empty() {
            final_chunks.extend(merge_splits(&self.cfg, good, merge_sep));
        }
        Ok(final_chunks)
    }
    pub fn split_text(&self, text: &str) -> Result<Vec<String>, Error> {
        self.cfg.validate()?;
        self.split_inner(text, 0..self.separators.len(), 0)
    }
    pub fn create_documents(&self, texts: &[&str]) -> Result<Vec<Document>, Error> {
        let chunks = texts
            .iter()
            .map(|t| self.split_text(t))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(create_documents(&self.cfg, texts, chunks))
    }
}
