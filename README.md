# text-splitters-exact

Independent Rust implementation of LangChain `CharacterTextSplitter` and
`RecursiveCharacterTextSplitter` semantics, pinned to
langchain-text-splitters 1.2.0. For chunk boundaries that must match a
Python pipeline exactly. **Not affiliated with or endorsed by LangChain**;
"LangChain" is a trademark of LangChain, Inc., used here only to name the
upstream behaviour being matched.

```rust
use text_splitters_exact::{Config, RecursiveCharacterTextSplitter};
let sp = RecursiveCharacterTextSplitter::new(Config::new(20, 5));
let chunks = sp.split_text("alpha beta gamma delta epsilon zeta").unwrap();
assert_eq!(chunks, ["alpha beta gamma", "delta epsilon zeta"]);
```

Length is Unicode scalar count, matching Python `len(str)`.
Keep-separator start/end/no works, as does strip-whitespace.
That uses Python `str.strip()` whitespace, including U+001C to U+001F.
Overlap, custom literal/regex separators, and language tables work too.
Start-index documents return `-1` when a chunk is not in the source,
like Python `str.find`.

`Config::keep_separator` is an `Option`: `None` means the upstream
constructor default (`No` for `CharacterTextSplitter`, `Start` for
`RecursiveCharacterTextSplitter`); `Some(KeepSeparator::No)` is explicit
and respected by both. Separator setters validate at construction and
return `Result`: invalid regexes fail there, not at split time, and
compiled regexes are reused across calls.

Not included: token, markdown-header, HTML-header, JSON, or LaTeX
splitters; `length_function`, tiktoken/Hugging Face length functions;
document metadata / `split_documents`; async variants.

## Parity and known deviations

I tested this against the real langchain-text-splitters 1.2.0 code.
That covered both splitters, keep modes, and capture groups.
It also covered empty matches, language tables, and start index.
Where Rust cannot match Python, the difference is listed here.

- **Regex dialect** is Rust `regex`, not Python `re`. Lookaround and
  backreferences are compile errors at construction (upstream Python
  accepts them; the lookaround merge-separator special case is kept for
  parity of the error path). Character classes differ in corners:
  Python `\s` also matches U+001C to U+001F, Rust `\s` does not.
- **`$` anchor**: Python `$` also matches just before a trailing
  newline; Rust `$` matches only at end of text (without `(?m)`).
  Splitting `"ab\ncd\n"` on `$` therefore differs.
- **Empty-match alternation corner**: empty matches adjacent to
  non-empty matches are reproduced (e.g. `x*` on `"axbxc"`), but a
  pattern whose empty alternative wins where a non-empty alternative
  also matches (e.g. `x*|a` on `"a"`) can miss that non-empty match.
- **Capture groups** in a regex separator are reproduced, including
  upstream's keep-separator gluing over the `re.split` list. Patterns
  where upstream Python raises `TypeError`/`IndexError` (a
  non-participating group, or an odd group count in keep-start mode)
  return `Error::UnsupportedPattern` instead of panicking.
- **Empty `CharacterTextSplitter` separator** is an error at
  construction; upstream Python silently splits into characters. Use
  `RecursiveCharacterTextSplitter` with an empty-string separator for
  character splitting, which matches upstream.
- **Language-table braces are escaped** (LaTeX, Haskell; `\{`):
  Python `re` treats a lone `{` literally, Rust `regex` rejects it.
  Same matches.
- **VisualBasic6 lookahead dropped**: upstream uses `(?!End\s)`.
  It sits before `Public`/`Private`/`If` and similar tokens.
  Those tokens can never be `End`, so it never changes a match.
  Rust `regex` has no lookaround. Matches stay identical.
- **Perl** has no upstream separator table (upstream raises
  "not implemented yet"); `from_language` returns
  `Error::UnsupportedLanguage(Language::Perl)`. Every other language
  table compiles and splits; this is covered by an exhaustive test.

## Licence

The crate's own code is MIT OR Apache-2.0. The language separator
tables reproduce upstream langchain-text-splitters lists, which are
MIT-licensed by LangChain, Inc. and are **not** relicensed under
Apache-2.0; that is why the Cargo licence expression is
`(MIT OR Apache-2.0) AND MIT`. See `NOTICE` for the upstream copyright
and permission text, which must be retained.
