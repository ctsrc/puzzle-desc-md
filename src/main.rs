//! AoC Puzzle Description HTML <article> Fragment to Markdown Converter

/*
 * Copyright (c) 2019, 2020, 2023, 2024, 2026 Erik Nordstrøm <erik@nordstroem.no>
 *
 * Permission to use, copy, modify, and/or distribute this software for any
 * purpose with or without fee is hereby granted, provided that the above
 * copyright notice and this permission notice appear in all copies.
 *
 * THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
 * WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
 * MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
 * ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
 * WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
 * ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
 * OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
 */

use clap::Parser;
use regex::Regex;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(version)]
struct Args {
    /// Prefix empty lines of output with "///" and prefix non-empty lines of output with "/// ".
    #[arg(short, long)]
    embed_in_docstring: bool,

    /// File with AoC Puzzle Description HTML <article> fragment.
    #[arg()]
    html_article_fragment_file: PathBuf,
}

#[derive(PartialEq, Copy, Clone, Debug)]
enum TagToken {
    Em,
    IgnoreEm,
    P,
    Code,
    A,
    PreCode,
    Span,
}

const MD_EM: &str = "*";
const MD_CODE: &str = "`";
const MD_CODE_LT: &str = "<";
const MD_CODE_GT: &str = ">";
const MD_A_TEXT_BEGIN: &str = "[";
const MD_A_TEXT_END: &str = "]";
const MD_A_URL_BEGIN: &str = "(";
const MD_A_URL_END: &str = ")";
const MD_LI: &str = "  - ";
const MD_LI_CONTINUES: &str = "    ";
const MD_PRE_CODE_BEGIN: &str = "```text";
const MD_PRE_CODE_END: &str = "```";

#[derive(PartialEq, Copy, Clone, Debug)]
enum MarkdownFormatting {
    Em,
    Code,
    CodeLt,
    CodeGt,
    ATextBegin,
    ATextEnd,
    AURLBegin,
    AURLEnd,
    Li,
    LiContinues,
    PreCodeBegin,
    PreCodeEnd,
}

impl From<MarkdownFormatting> for &str {
    fn from(val: MarkdownFormatting) -> Self {
        match val {
            MarkdownFormatting::Em => MD_EM,
            MarkdownFormatting::Code => MD_CODE,
            MarkdownFormatting::CodeLt => MD_CODE_LT,
            MarkdownFormatting::CodeGt => MD_CODE_GT,
            MarkdownFormatting::ATextBegin => MD_A_TEXT_BEGIN,
            MarkdownFormatting::ATextEnd => MD_A_TEXT_END,
            MarkdownFormatting::AURLBegin => MD_A_URL_BEGIN,
            MarkdownFormatting::AURLEnd => MD_A_URL_END,
            MarkdownFormatting::Li => MD_LI,
            MarkdownFormatting::LiContinues => MD_LI_CONTINUES,
            MarkdownFormatting::PreCodeBegin => MD_PRE_CODE_BEGIN,
            MarkdownFormatting::PreCodeEnd => MD_PRE_CODE_END,
        }
    }
}

#[derive(PartialEq, Copy, Clone, Debug)]
enum Chunk<'a> {
    TextNode(&'a str),
    MarkdownFormatting(MarkdownFormatting),
    AHrefURL(&'a str),
}

impl<'a> From<Chunk<'a>> for &'a str {
    fn from(val: Chunk<'a>) -> Self {
        match val {
            Chunk::TextNode(s) => s,
            Chunk::MarkdownFormatting(mf) => mf.into(),
            Chunk::AHrefURL(s) => s,
        }
    }
}

type Line<'a> = Vec<Chunk<'a>>;

type ParsingStackOpenTags = Vec<TagToken>;

#[derive(PartialEq)]
enum PartRepr {
    Oneline,
    Multiline,
    Either,
}

fn main() -> std::io::Result<()> {
    let args = Args::parse();

    let embed_in_docstring = args.embed_in_docstring;

    let html_frag_str = std::fs::read_to_string(args.html_article_fragment_file)?;
    let html_frag_str = html_frag_str.trim_end();

    let (article_opening_tag, html_frag_str) = html_frag_str.split_at(26);
    assert_eq!(article_opening_tag, "<article class=\"day-desc\">");

    let (html_frag_str, article_closing_tag) = html_frag_str.split_at(html_frag_str.len() - 10);
    assert_eq!(article_closing_tag, "</article>");

    let mut md_lines: Vec<Line> = vec![];

    // TODO: Since we ended up using regexes in one place only, replace use of regex with simple find.
    let heading_re = Regex::new("^<h2[^>]*>--- (.*) ---</h2>").unwrap();
    let heading_cap = heading_re.captures_iter(html_frag_str).next().unwrap();
    let heading = format!("### {}", &heading_cap[1]);
    md_lines.push(vec![Chunk::TextNode(&heading)]);
    let html_frag_str = &html_frag_str[heading_cap[0].len()..];

    let mut parsing_stack_open_tags = vec![];

    for line in split_logical_lines(html_frag_str) {
        let line = if parsing_stack_open_tags.contains(&TagToken::PreCode) {
            line
        } else {
            line.trim()
        };

        if let Some(rest) = line.strip_prefix("<p>") {
            let inner = rest
                .strip_suffix("</p>")
                .unwrap_or_else(|| panic!("Paragraph does not end with </p>: {line}"));
            md_lines.push(vec![]);
            md_lines.push(convert_inner_text_to_markdown(
                inner,
                &mut parsing_stack_open_tags,
            ));
        } else if line == "<ul>" {
            md_lines.push(vec![]);
        } else if line == "</ul>" {
        } else if let Some(rest) = line.strip_prefix("<li>") {
            let inner = rest
                .strip_suffix("</li>")
                .unwrap_or_else(|| panic!("List item does not end with </li>: {line}"));

            let mut chunks = vec![Chunk::MarkdownFormatting(MarkdownFormatting::Li)];
            let mut prev_repr = PartRepr::Either;
            let children = split_text_at_outermost_tag_boundaries(inner);
            for child in children {
                let cur_repr = if child.starts_with("<p>")
                    || child.starts_with("<pre><code>")
                    || (child.starts_with("<code>") && child.contains("<br>"))
                {
                    if prev_repr == PartRepr::Oneline {
                        md_lines.push(chunks);
                        chunks = vec![Chunk::MarkdownFormatting(MarkdownFormatting::LiContinues)];
                    }

                    let (trim_start, trim_end) = if child.starts_with("<p>") {
                        assert!(child.ends_with("</p>"));
                        parsing_stack_open_tags.push(TagToken::P);
                        (3, 4)
                    } else if child.starts_with("<pre><code>") {
                        assert!(child.ends_with("</code></pre>"));
                        chunks.push(Chunk::MarkdownFormatting(MarkdownFormatting::PreCodeBegin));
                        md_lines.push(chunks);
                        chunks = vec![Chunk::MarkdownFormatting(MarkdownFormatting::LiContinues)];
                        parsing_stack_open_tags.push(TagToken::PreCode);
                        (11, 13)
                    } else {
                        // child.starts_with("<code>") && child.find("<br>").is_some()

                        assert!(child.ends_with("</code>"));
                        // XXX: We consider <code> with <br> in them as they were PreCode.
                        chunks.push(Chunk::MarkdownFormatting(MarkdownFormatting::PreCodeBegin));
                        md_lines.push(chunks);
                        chunks = vec![Chunk::MarkdownFormatting(MarkdownFormatting::LiContinues)];
                        parsing_stack_open_tags.push(TagToken::PreCode);
                        (6, 7)
                    };

                    let mut child = &child[trim_start..child.len() - trim_end];

                    while let Some(fpos) = child.find("<br>") {
                        let subchild = &child[..fpos];
                        child = &child[fpos + 4..];
                        chunks.append(&mut convert_inner_text_to_markdown(
                            subchild,
                            &mut parsing_stack_open_tags,
                        ));
                        md_lines.push(chunks);
                        chunks = vec![Chunk::MarkdownFormatting(MarkdownFormatting::LiContinues)];
                    }

                    chunks.append(&mut convert_inner_text_to_markdown(
                        child,
                        &mut parsing_stack_open_tags,
                    ));

                    md_lines.push(chunks);
                    chunks = match parsing_stack_open_tags.pop() {
                        Some(TagToken::P) => {
                            vec![Chunk::MarkdownFormatting(MarkdownFormatting::LiContinues)]
                        }
                        Some(TagToken::PreCode) => vec![
                            Chunk::MarkdownFormatting(MarkdownFormatting::LiContinues),
                            Chunk::MarkdownFormatting(MarkdownFormatting::PreCodeEnd),
                        ],
                        _ => unreachable!(),
                    };

                    PartRepr::Multiline
                } else {
                    if prev_repr == PartRepr::Multiline {
                        md_lines.push(chunks);
                        chunks = vec![Chunk::MarkdownFormatting(MarkdownFormatting::LiContinues)];
                        chunks.append(&mut convert_inner_text_to_markdown(
                            child.trim_start(),
                            &mut parsing_stack_open_tags,
                        ));
                    } else {
                        chunks.append(&mut convert_inner_text_to_markdown(
                            child,
                            &mut parsing_stack_open_tags,
                        ));
                    }
                    PartRepr::Oneline
                };

                prev_repr = cur_repr;
            }

            md_lines.push(chunks);
        } else if let Some(start_stripped) = line.strip_prefix("<pre><code>") {
            md_lines.push(vec![]);
            md_lines.push(vec![Chunk::MarkdownFormatting(
                MarkdownFormatting::PreCodeBegin,
            )]);

            parsing_stack_open_tags.push(TagToken::PreCode);
            if let Some(end_stripped) = start_stripped.strip_suffix("</code></pre>") {
                if !end_stripped.is_empty() {
                    md_lines.push(convert_inner_text_to_markdown(
                        end_stripped,
                        &mut parsing_stack_open_tags,
                    ));
                }
                md_lines.push(vec![Chunk::MarkdownFormatting(
                    MarkdownFormatting::PreCodeEnd,
                )]);
                assert_eq!(parsing_stack_open_tags.pop().unwrap(), TagToken::PreCode);
            } else if !start_stripped.is_empty() {
                md_lines.push(convert_inner_text_to_markdown(
                    start_stripped,
                    &mut parsing_stack_open_tags,
                ));
            }
        } else if let Some(stripped) = line.strip_suffix("</code></pre>") {
            assert_eq!(parsing_stack_open_tags.pop().unwrap(), TagToken::PreCode);
            if !stripped.is_empty() {
                md_lines.push(convert_inner_text_to_markdown(
                    stripped,
                    &mut parsing_stack_open_tags,
                ));
            }
            md_lines.push(vec![Chunk::MarkdownFormatting(
                MarkdownFormatting::PreCodeEnd,
            )]);
        } else {
            md_lines.push(convert_inner_text_to_markdown(
                line,
                &mut parsing_stack_open_tags,
            ));
        }
    }

    assert_eq!(parsing_stack_open_tags.len(), 0);

    /*
    for line in &md_lines
    {
      println!("{:?}", line);
    }
    */

    let md_lines = wrap(&md_lines);

    for line in md_lines {
        if embed_in_docstring {
            print!("///");
            if !line.is_empty() {
                print!(" ");
            }
        }
        for str in line {
            print!("{}", str);
        }
        println!();
    }

    Ok(())
}

/// Splits the fragment into logical lines. A newline only ends a line when it
/// is not inside a tag, so multi-line attribute values stay intact.
/// Assumes literal `<` in text content is escaped as `&lt;`, as AoC HTML does.
fn split_logical_lines(text: &str) -> Vec<&str> {
    let mut lines = vec![];
    let mut start = 0;
    let mut in_tag = false;
    let mut quote: Option<char> = None;

    for (i, c) in text.char_indices() {
        match c {
            '<' if !in_tag => in_tag = true,
            '>' if in_tag && quote.is_none() => in_tag = false,
            '"' | '\'' if in_tag => match quote {
                None => quote = Some(c),
                Some(q) if q == c => quote = None,
                Some(_) => {}
            },
            '\n' if !in_tag => {
                lines.push(text[start..i].trim_end_matches('\r'));
                start = i + 1;
            }
            _ => {}
        }
    }

    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// Returns the byte index of the `>` that closes the tag at the start of `s`,
/// ignoring any `>` inside a quoted attribute value.
fn find_tag_end(s: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (None, '"') | (None, '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return Some(i),
            _ => {}
        }
    }
    None
}

/*
 * Second pass.
 */

type ParsingStackSecondPass = Vec<TagToken>;

fn wrap<'a>(md_lines: &Vec<Line<'a>>) -> Vec<Vec<&'a str>> {
    let mut parsing_stack = ParsingStackSecondPass::new();
    let mut wrapped: Vec<Vec<&'a str>> = vec![];

    for line in md_lines {
        //println!("--- LINE. Parsing stack: {:?}", parsing_stack);

        if line.is_empty() {
            wrapped.push(vec![]);
            continue;
        }

        if line[0] == Chunk::MarkdownFormatting(MarkdownFormatting::PreCodeBegin) {
            parsing_stack.push(TagToken::PreCode);
            wrapped.push(line.iter().map(|&chunk| chunk.into()).collect());
            continue;
        }

        if parsing_stack.contains(&TagToken::PreCode) {
            if line[0] == Chunk::MarkdownFormatting(MarkdownFormatting::PreCodeEnd) {
                assert_eq!(parsing_stack.pop().unwrap(), TagToken::PreCode);
            }
            wrapped.push(line.iter().map(|&chunk| chunk.into()).collect());
            continue;
        }

        // TODO

        wrapped.push(line.iter().map(|&chunk| chunk.into()).collect());
    }

    wrapped
}

/*
 * First pass.
 */

fn split_text_at_outermost_tag_boundaries(text: &str) -> Vec<&str> {
    let mut ret = vec![];
    let mut text = text;

    while let Some(opening_tag_start_pos) = text.find('<') {
        let (part, text_remain) = text.split_at(opening_tag_start_pos);
        if !part.is_empty() {
            ret.push(part);
        }

        let opening_tag_end_pos = find_tag_end(text_remain).unwrap();
        let tag_name = get_tag_name(&text_remain[..=opening_tag_end_pos]);

        let closing_tag = ["</", tag_name, ">"].join("");
        let closing_tag_pos = text_remain.find(&closing_tag).unwrap();
        let (part, text_remain) = text_remain.split_at(closing_tag_pos + closing_tag.len());

        ret.push(part);

        text = text_remain;
    }

    if !text.is_empty() {
        ret.push(text);
    }

    ret
}

fn convert_inner_text_to_markdown<'a>(
    inner_text: &'a str,
    parsing_stack_open_tags: &mut ParsingStackOpenTags,
) -> Line<'a> {
    let mut ret = vec![];
    let mut inner_text = inner_text;

    while let Some(opening_tag_start_pos) = inner_text.find('<') {
        let (part, inner_text_remain) = inner_text.split_at(opening_tag_start_pos);
        if !part.is_empty() {
            ret.append(&mut unescape(part, parsing_stack_open_tags));
        }

        let opening_tag_end_pos = find_tag_end(inner_text_remain).unwrap();
        let (opening_tag, inner_text_remain) = inner_text_remain.split_at(opening_tag_end_pos + 1);
        let tag_name = get_tag_name(opening_tag);

        let closing_tag = ["</", tag_name, ">"].join("");
        let closing_tag_pos = inner_text_remain.find(&closing_tag).unwrap();
        let (in_tag, inner_text_remain) = inner_text_remain.split_at(closing_tag_pos);
        let inner_text_remain = &inner_text_remain[closing_tag.len()..];

        let tag_token = match tag_name {
            "em" => {
                if parsing_stack_open_tags.contains(&TagToken::Code)
                    || parsing_stack_open_tags.contains(&TagToken::PreCode)
                {
                    TagToken::IgnoreEm
                } else {
                    TagToken::Em
                }
            }
            "p" => TagToken::P,
            "code" => TagToken::Code,
            "span" => TagToken::Span,
            "a" => TagToken::A,
            _ => panic!(
                "Unknown tag name `{}' in inner text {}",
                tag_name, inner_text
            ),
        };

        push_md(&mut ret, &tag_token, true);
        parsing_stack_open_tags.push(tag_token);

        match in_tag.find('<') {
            Some(_) => ret.append(&mut convert_inner_text_to_markdown(
                in_tag,
                parsing_stack_open_tags,
            )),
            None => ret.append(&mut unescape(in_tag, parsing_stack_open_tags)),
        }

        assert_eq!(parsing_stack_open_tags.pop().unwrap(), tag_token);
        push_md(&mut ret, &tag_token, false);

        if tag_token == TagToken::A {
            ret.push(Chunk::MarkdownFormatting(MarkdownFormatting::AURLBegin));
            let href_start_pos = opening_tag.find("href=\"").unwrap() + 6;
            let href_end_pos = href_start_pos + opening_tag[href_start_pos..].find('"').unwrap();
            ret.push(Chunk::AHrefURL(&opening_tag[href_start_pos..href_end_pos]));
            // TODO: ^- Resolve relative URLs. Requires original URL that fragment came from (could hard-code that..).
            ret.push(Chunk::MarkdownFormatting(MarkdownFormatting::AURLEnd));
        }

        inner_text = inner_text_remain;
    }

    if !inner_text.is_empty() {
        ret.append(&mut unescape(inner_text, parsing_stack_open_tags));
    }

    ret
}

fn decode_entity(name: &str) -> Option<&'static str> {
    match name {
        "lt" => Some("<"),
        "gt" => Some(">"),
        "amp" => Some("&"),
        "quot" => Some("\""),
        "apos" | "#39" => Some("'"),
        _ => None,
    }
}

fn unescape<'a>(inner_text: &'a str, parsing_stack_open_tags: &ParsingStackOpenTags) -> Line<'a> {
    let in_code = parsing_stack_open_tags.contains(&TagToken::PreCode)
        || parsing_stack_open_tags.contains(&TagToken::Code);

    let mut ret = vec![];
    let mut rest = inner_text;

    while let Some(fpos) = rest.find('&') {
        let after = &rest[fpos + 1..];
        let Some(end) = after.find(';') else {
            break; // lone '&' with no ';' is literal text
        };

        if fpos > 0 {
            ret.push(Chunk::TextNode(&rest[..fpos]));
        }

        let name = &after[..end];
        match (name, in_code) {
            ("lt", true) => ret.push(Chunk::MarkdownFormatting(MarkdownFormatting::CodeLt)),
            ("gt", true) => ret.push(Chunk::MarkdownFormatting(MarkdownFormatting::CodeGt)),
            _ => match decode_entity(name) {
                Some(s) => ret.push(Chunk::TextNode(s)),
                None => panic!("Unknown escape code `{}'.", name),
            },
        }

        rest = &after[end + 1..];
    }

    if !rest.is_empty() {
        ret.push(Chunk::TextNode(rest));
    }

    ret
}

fn get_tag_name(text: &str) -> &str {
    let end = text[1..]
        .find(|c: char| c.is_whitespace() || c == '>')
        .unwrap()
        + 1;
    &text[1..end]
}

fn push_md(ret: &mut Line, tag_token: &TagToken, opening: bool) {
    match tag_token {
        TagToken::Em => ret.push(Chunk::MarkdownFormatting(MarkdownFormatting::Em)),
        TagToken::IgnoreEm => (),
        TagToken::P => unreachable!(), // not relevant in this context
        TagToken::Code => ret.push(Chunk::MarkdownFormatting(MarkdownFormatting::Code)),
        TagToken::A => ret.push(Chunk::MarkdownFormatting(if opening {
            MarkdownFormatting::ATextBegin
        } else {
            MarkdownFormatting::ATextEnd
        })),
        TagToken::Span => (), // we ignore the <span whatever=blah> opening and closing tags.
        TagToken::PreCode => unreachable!(), // <pre><code> and </code></pre> is not relevant in this context
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiline_attribute_stays_one_line() {
        let input = "<p>a <span title=\"x\n  o\nooo\"><em>b</em></span>.</p>\n<p>next</p>";
        let lines = split_logical_lines(input);
        assert_eq!(lines.len(), 2);
        assert!(lines[0].ends_with("</p>"));
    }
}
