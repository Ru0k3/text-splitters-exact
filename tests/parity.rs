//! Parity fixtures generated from langchain-text-splitters 1.2.0 (MIT).
use text_splitters_exact::*;

fn rec(size: usize, overlap: usize) -> RecursiveCharacterTextSplitter {
    RecursiveCharacterTextSplitter::new(Config::new(size, overlap))
}

#[test]
fn recursive_default() {
    assert_eq!(
        rec(20, 5)
            .split_text("alpha beta gamma delta epsilon zeta eta theta")
            .unwrap(),
        ["alpha beta gamma", "delta epsilon zeta", "zeta eta theta"]
    );
}
#[test]
fn recursive_para() {
    assert_eq!(
        rec(30, 0)
            .split_text(
                "First para here.\n\nSecond para is longer than thirty chars surely.\n\nThird."
            )
            .unwrap(),
        [
            "First para here.",
            "Second para is longer than",
            "thirty chars surely.",
            "Third."
        ]
    );
}
#[test]
fn recursive_keep_end() {
    assert_eq!(
        rec(15, 3)
            .with_keep_separator(KeepSeparator::End)
            .split_text("one two three four five six seven")
            .unwrap(),
        ["one two three", "four five six", "seven"]
    );
}
#[test]
fn recursive_no_keep() {
    assert_eq!(
        rec(15, 3)
            .with_keep_separator(KeepSeparator::No)
            .split_text("one two three four five six seven")
            .unwrap(),
        ["one two three", "four five six", "six seven"]
    );
}
#[test]
fn recursive_no_strip() {
    let mut cfg = Config::new(15, 3);
    cfg.strip_whitespace = false;
    assert_eq!(
        RecursiveCharacterTextSplitter::new(cfg)
            .split_text("one two  three   four five")
            .unwrap(),
        ["one two  three ", "   four five"]
    );
}
#[test]
fn recursive_unicode_codepoint_len() {
    assert_eq!(
        rec(10, 2)
            .split_text("héllo wörld ünïcode text here")
            .unwrap(),
        ["héllo", "wörld", "ünïcode", "text here"]
    );
}
#[test]
fn recursive_long_word_and_empty() {
    assert_eq!(
        rec(10, 2).split_text("abcdefghijklmnop rest").unwrap(),
        ["abcdefghij", "ijklmnop", "rest"]
    );
    assert!(rec(10, 2).split_text("").unwrap().is_empty());
}
#[test]
fn recursive_custom_separators() {
    let sp = rec(12, 2)
        .separators(vec![". ".into(), " ".into(), "".into()], false)
        .unwrap();
    assert_eq!(
        sp.split_text("Sentence one. Sentence two is here. Three.")
            .unwrap(),
        ["Sentence one", ". Sentence", "two is here", ". Three."]
    );
}
#[test]
fn character_default() {
    let sp = CharacterTextSplitter::new(Config::new(20, 5));
    assert_eq!(
        sp.split_text("aaa bbb\n\nccc ddd\n\neee fff ggg").unwrap(),
        ["aaa bbb\n\nccc ddd", "eee fff ggg"]
    );
}
#[test]
fn character_separator() {
    let sp = CharacterTextSplitter::new(Config::new(10, 3))
        .separator(" ", false)
        .unwrap();
    assert_eq!(
        sp.split_text("one two three four five").unwrap(),
        ["one two", "two three", "four five"]
    );
}
#[test]
fn character_keep_start() {
    let mut cfg = Config::new(10, 2);
    cfg.keep_separator = Some(KeepSeparator::Start);
    let sp = CharacterTextSplitter::new(cfg)
        .separator("\n", false)
        .unwrap();
    assert_eq!(
        sp.split_text("aaaa\nbbbb\ncccc\ndddd").unwrap(),
        ["aaaa\nbbbb", "cccc\ndddd"]
    );
}
#[test]
fn character_regex_reinserts_literal_separator_upstream_quirk() {
    let sp = CharacterTextSplitter::new(Config::new(10, 2))
        .separator(r"\s+", true)
        .unwrap();
    assert_eq!(
        sp.split_text("one  two\tthree four five").unwrap(),
        [r"one\s+two", "three", "four", "five"]
    );
}
#[test]
fn start_index() {
    let mut cfg = Config::new(20, 5);
    cfg.add_start_index = true;
    let docs = RecursiveCharacterTextSplitter::new(cfg)
        .create_documents(&["alpha beta gamma delta epsilon zeta"])
        .unwrap();
    assert_eq!(docs[0].start_index, Some(0));
    assert_eq!(docs[1].start_index, Some(17));
}
#[test]
fn invalid_config_and_language() {
    assert!(rec(0, 0).split_text("x").is_err());
    assert!(rec(10, 11).split_text("x").is_err());
    assert!(
        RecursiveCharacterTextSplitter::from_language(Config::default(), Language::Perl).is_err()
    );
    let py = RecursiveCharacterTextSplitter::from_language(Config::new(20, 2), Language::Python)
        .unwrap();
    assert!(!py
        .split_text("def f():\n    return 1\n\nclass A:\n    pass")
        .unwrap()
        .is_empty());
}
#[test]
fn lookaround_regex_errors_not_panics() {
    assert!(CharacterTextSplitter::new(Config::new(10, 2))
        .separator("(?=x)", true)
        .is_err());
}

#[test]
fn recursive_differential_extra() {
    assert_eq!(
        rec(8, 2).split_text("aa bb cc dd ee").unwrap(),
        ["aa bb cc", "dd ee"]
    );
    assert_eq!(
        rec(25, 10)
            .split_text("The quick brown fox jumps over the lazy dog again and again")
            .unwrap(),
        [
            "The quick brown fox jumps",
            "fox jumps over the lazy",
            "the lazy dog again and",
            "again and again"
        ]
    );
    assert_eq!(
        rec(12, 0).split_text("a\nb\nc\nd\ne\nf\ng").unwrap(),
        ["a\nb\nc\nd\ne\nf", "g"]
    );
}

// --- AUDIT-1 regression tests. Expected values from differential runs
// against langchain-text-splitters 1.2.0 unless labelled a deviation. ---

#[test]
fn start_index_not_found_is_minus_one_and_never_panics() {
    // Regex separator is re-inserted literally upstream, so the chunk
    // "one\s+two" (9 chars) is longer than the text "one  two" (8 chars).
    // This used to panic; Python reports start_index -1.
    let mut cfg = Config::new(10, 2);
    cfg.add_start_index = true;
    let sp = CharacterTextSplitter::new(cfg)
        .separator(r"\s+", true)
        .unwrap();
    let docs = sp.create_documents(&["one  two"]).unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].text, r"one\s+two");
    assert_eq!(docs[0].start_index, Some(-1));
    let docs = sp.create_documents(&["one  two\tthree four five"]).unwrap();
    let got: Vec<_> = docs
        .iter()
        .map(|d| (d.text.as_str(), d.start_index))
        .collect();
    assert_eq!(
        got,
        [
            (r"one\s+two", Some(-1)),
            ("three", Some(9)),
            ("four", Some(15)),
            ("five", Some(20))
        ]
    );
}

#[test]
fn every_language_works_or_is_explicitly_unsupported() {
    for &lang in Language::ALL {
        match RecursiveCharacterTextSplitter::from_language(Config::new(40, 5), lang) {
            Ok(sp) => {
                let chunks = sp
                    .split_text("alpha beta gamma delta epsilon zeta eta theta iota kappa")
                    .unwrap();
                assert!(!chunks.is_empty(), "{lang:?} produced no chunks");
            }
            Err(Error::UnsupportedLanguage(got)) => {
                assert_eq!(got, lang);
                assert_eq!(lang, Language::Perl, "only Perl is unsupported upstream");
            }
            Err(e) => panic!("{lang:?} failed to construct: {e}"),
        }
    }
}

#[test]
fn latex_and_visualbasic6_tables_split() {
    let latex =
        RecursiveCharacterTextSplitter::from_language(Config::new(30, 0), Language::Latex).unwrap();
    assert_eq!(
        latex
            .split_text("intro text here\n\\section{Intro} body body body\n\\begin{itemize} item one item two")
            .unwrap(),
        [
            "intro text here",
            "\\section{Intro} body body",
            "body",
            "\\begin{itemize} item one item",
            "two"
        ]
    );
    let vb =
        RecursiveCharacterTextSplitter::from_language(Config::new(30, 0), Language::Visualbasic6)
            .unwrap();
    assert_eq!(
        vb.split_text(
            "Dim x\nPublic Sub Foo()\nEnd Sub\nPrivate Function Bar()\nEnd Function\nIf x Then"
        )
        .unwrap(),
        [
            "Dim x",
            "Public Sub Foo()\nEnd Sub",
            "Private Function Bar()",
            "End Function",
            "If x Then"
        ]
    );
}

#[test]
fn explicit_keep_separator_no_is_respected_by_recursive() {
    // Regression: Config keep_separator No used to be silently upgraded to
    // Start by RecursiveCharacterTextSplitter::new.
    let mut cfg = Config::new(15, 3);
    cfg.keep_separator = Some(KeepSeparator::No);
    assert_eq!(
        RecursiveCharacterTextSplitter::new(cfg)
            .split_text("one two three four five six seven")
            .unwrap(),
        ["one two three", "four five six", "six seven"]
    );
    // None keeps the upstream recursive default (Start).
    assert_eq!(
        rec(15, 3)
            .split_text("one two three four five six seven")
            .unwrap(),
        rec(15, 3)
            .with_keep_separator(KeepSeparator::Start)
            .split_text("one two three four five six seven")
            .unwrap()
    );
}

#[test]
fn capture_groups_are_reproduced() {
    let no_keep = CharacterTextSplitter::new(Config::new(100, 0))
        .separator("(,)(;)", true)
        .unwrap();
    assert_eq!(
        no_keep.split_text("a,;b,;c").unwrap(),
        ["a(,)(;),(,)(;);(,)(;)b(,)(;),(,)(;);(,)(;)c"]
    );
    for keep in [KeepSeparator::Start, KeepSeparator::End] {
        let sp = CharacterTextSplitter::new(Config::new(100, 0))
            .with_keep_separator(keep)
            .separator("(,)(;)", true)
            .unwrap();
        assert_eq!(sp.split_text("a,;b,;c").unwrap(), ["a,;,;b,;,;c"]);
    }
    // Non-participating group: Python TypeError in keep mode, typed error here.
    let alt = CharacterTextSplitter::new(Config::new(100, 0))
        .with_keep_separator(KeepSeparator::Start)
        .separator("(,)|;", true)
        .unwrap();
    assert!(matches!(
        alt.split_text("a,b;c"),
        Err(Error::UnsupportedPattern(_))
    ));
    // Odd group count, single match, keep-start: Python IndexError.
    let one = CharacterTextSplitter::new(Config::new(100, 0))
        .with_keep_separator(KeepSeparator::Start)
        .separator("(,)", true)
        .unwrap();
    assert!(matches!(
        one.split_text("a,b"),
        Err(Error::UnsupportedPattern(_))
    ));
    let one_end = CharacterTextSplitter::new(Config::new(100, 0))
        .with_keep_separator(KeepSeparator::End)
        .separator("(,)", true)
        .unwrap();
    assert_eq!(one_end.split_text("a,b").unwrap(), ["a,,bbb"]);
}

#[test]
fn empty_match_regex_splits_like_python() {
    let sp = CharacterTextSplitter::new(Config::new(100, 0))
        .separator("x*", true)
        .unwrap();
    assert_eq!(sp.split_text("axbxc").unwrap(), ["ax*bx*c"]);
    let keep = CharacterTextSplitter::new(Config::new(100, 0))
        .with_keep_separator(KeepSeparator::Start)
        .separator("x*", true)
        .unwrap();
    assert_eq!(keep.split_text("axbxc").unwrap(), ["axbxc"]);
}

#[test]
fn dollar_anchor_deviation_is_pinned() {
    // Deviation (README): Python "$" also matches before a trailing
    // newline and would yield ["ab\ncd$"]; Rust "$" is end-of-text only.
    let sp = CharacterTextSplitter::new(Config::new(100, 0))
        .separator("$", true)
        .unwrap();
    assert_eq!(sp.split_text("ab\ncd\n").unwrap(), ["ab\ncd"]);
}

#[test]
fn empty_character_separator_and_invalid_regex_fail_at_construction() {
    assert!(matches!(
        CharacterTextSplitter::new(Config::new(10, 2)).separator("", false),
        Err(Error::InvalidConfig(_))
    ));
    assert!(matches!(
        CharacterTextSplitter::new(Config::new(10, 2)).separator("", true),
        Err(Error::InvalidConfig(_))
    ));
    assert!(matches!(
        CharacterTextSplitter::new(Config::new(10, 2)).separator("(", true),
        Err(Error::Regex(_))
    ));
    // Every recursive separator is validated, even one never reached.
    assert!(matches!(
        rec(10, 2).separators(vec![" ".into(), "(".into()], true),
        Err(Error::Regex(_))
    ));
    // Empty-string recursive separator still means character splitting.
    let chars = rec(3, 0).separators(vec!["".into()], false).unwrap();
    assert_eq!(chars.split_text("abcdef").unwrap(), ["abc", "def"]);
    // Empty separator list resets to upstream defaults.
    let defaulted = rec(20, 5).separators(vec![], false).unwrap();
    assert_eq!(
        defaulted
            .split_text("alpha beta gamma delta epsilon zeta")
            .unwrap(),
        ["alpha beta gamma", "delta epsilon zeta"]
    );
}

#[test]
fn strip_uses_python_whitespace() {
    // U+001C..U+001F: Python str.strip() removes them, Rust trim() does not.
    assert_eq!(
        rec(100, 0)
            .split_text("\u{1c}\u{1f}hello world\u{1e}")
            .unwrap(),
        ["hello world"]
    );
    assert_eq!(
        rec(100, 0).split_text("\u{85}\u{a0}hello\u{3000}").unwrap(),
        ["hello"]
    );
}

#[test]
fn regex_error_exposes_source() {
    use std::error::Error as _;
    let err = CharacterTextSplitter::new(Config::new(10, 2))
        .separator("(", true)
        .unwrap_err();
    assert!(err.source().is_some());
}
