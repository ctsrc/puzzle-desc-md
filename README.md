# Advent of Code Puzzle Description HTML `<article>` Fragment to Markdown Converter

[![Crates.io](https://img.shields.io/crates/v/aoc-puzzle-desc-md.svg)](https://crates.io/crates/aoc-puzzle-desc-md)

Convert [Advent of Code Puzzle Description HTML fragments](https://github.com/ctsrc/aoc-html-fragments)
to Markdown.

See also: [Advent of Code Solutions](https://github.com/ctsrc/aoc).

## Usage

Markdown output is written to stdout. Use shell redirection features to write or append the output to a file.

### Output plain Markdown

```bash
aoc-puzzle-desc-md path/to/fragment.htm
```

or via cargo

```bash
cargo run -- path/to/fragment.htm
```

### Output Markdown with Rust docstring prefixes on every line

```bash
aoc-puzzle-desc-md --embed-in-docstring path/to/fragment.htm
```

or via cargo

```bash
cargo run -- --embed-in-docstring path/to/fragment.htm
```
