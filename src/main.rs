/*
 * Copyright (c) 2019, 2020 Erik Nordstrøm <erik@nordstroem.no>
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

use clap::load_yaml;
use clap::crate_version;
use clap::App;
use regex::Regex;

#[derive(PartialEq, Copy, Clone, Debug)]
enum TagToken
{
  Em,
  IgnoreEm,
  P,
  Code,
  A,
  PreCode,
  Span,
}

const MD_EM:             &'static str = "*";
const MD_CODE:           &'static str = "`";
const MD_CODE_LT:        &'static str = "<";
const MD_CODE_GT:        &'static str = ">";
const MD_A_TEXT_BEGIN:   &'static str = "[";
const MD_A_TEXT_END:     &'static str = "]";
const MD_A_URL_BEGIN:    &'static str = "(";
const MD_A_URL_END:      &'static str = ")";
const MD_LI:             &'static str = "  - ";
const MD_LI_CONTINUES:   &'static str = "    ";
const MD_PRE_CODE_BEGIN: &'static str = "```text";
const MD_PRE_CODE_END:   &'static str = "```";

type ParsingStackOpenTags = Vec<TagToken>;

#[derive(PartialEq)]
enum PartRepr
{
  Oneline,
  Multiline,
  Either,
}

fn main () -> std::io::Result<()>
{
  let yaml = load_yaml!("cli.yaml");
  let args = App::from_yaml(yaml).version(crate_version!()).get_matches();

  let output_fmt_docstring = args.is_present("output_fmt_docstring");

  let html_frag_str = std::fs::read_to_string(args.value_of("html_article_fragment_file").unwrap())?;
  let html_frag_str = html_frag_str.trim_end();

  let (article_opening_tag, html_frag_str) = html_frag_str.split_at(26);
  assert_eq!(article_opening_tag, "<article class=\"day-desc\">");

  let (html_frag_str, article_closing_tag) = html_frag_str.split_at(html_frag_str.len() - 10);
  assert_eq!(article_closing_tag, "</article>");

  let mut md_lines: Vec<Vec<&str>> = vec![];

  // TODO: Since we ended up using regexes in one place only, replace use of regex with simple find.
  let heading_re = Regex::new("^<h2[^>]*>--- (.*) ---</h2>").unwrap();
  let heading_cap = heading_re.captures_iter(html_frag_str).next().unwrap();
  let heading = format!("### {}", &heading_cap[1]);
  md_lines.push(vec![&heading]);
  let html_frag_str = &html_frag_str[heading_cap[0].len()..];

  let mut parsing_stack_open_tags = vec![];

  for line in html_frag_str.lines()
  {
    let line =
      if parsing_stack_open_tags.contains(&TagToken::PreCode) { line }
      else { line.trim() };
    //println!("{}", line);
    if line.starts_with("<p>")
    {
      let (line, p_closing_tag) = line[3..].split_at( line.len() - 3 - 4);
      assert_eq!(p_closing_tag, "</p>");
      md_lines.push(vec![]);
      md_lines.push(convert_inner_text_to_markdown(line, &mut parsing_stack_open_tags));
    }
    else if line == "<ul>"
      { md_lines.push(vec![]); }
    else if line == "</ul>" {}
    else if line.starts_with("<li>")
    {
      let (line, li_closing_tag) = line[4..].split_at( line.len() - 4 - 5);
      assert_eq!(li_closing_tag, "</li>");

      let mut md_chunk = vec![MD_LI];
      let mut prev_repr = PartRepr::Either;
      let children = split_text_at_outermost_tag_boundaries(line);
      for child in children
      {
        let cur_repr = if
          child.starts_with("<p>") ||
          child.starts_with("<pre><code>") ||
          (child.starts_with("<code>") && child.find("<br>").is_some())
        {
          if prev_repr == PartRepr::Oneline
          {
            md_lines.push(md_chunk);
            md_chunk = vec![MD_LI_CONTINUES];
          }

          let (trim_start, trim_end) = if child.starts_with("<p>")
          {
            assert!(child.ends_with("</p>"));
            parsing_stack_open_tags.push(TagToken::P);
            (3, 4)
          }
          else if child.starts_with("<pre><code>")
          {
            assert!(child.ends_with("</code></pre>"));
            md_chunk.push(MD_PRE_CODE_BEGIN);
            md_lines.push(md_chunk);
            md_chunk = vec![MD_LI_CONTINUES];
            parsing_stack_open_tags.push(TagToken::PreCode);
            (11, 13)
          }
          else // child.starts_with("<code>") && child.find("<br>").is_some()
          {
            assert!(child.ends_with("</code>"));
            // XXX: We consider <code> with <br> in them as they were PreCode.
            md_chunk.push(MD_PRE_CODE_BEGIN);
            md_lines.push(md_chunk);
            md_chunk = vec![MD_LI_CONTINUES];
            parsing_stack_open_tags.push(TagToken::PreCode);
            (6, 7)
          };

          let mut child = &child[trim_start..child.len() - trim_end];

          while let Some(fpos) = child.find("<br>")
          {
            let subchild = &child[..fpos];
            child = &child[fpos + 4..];
            md_chunk.append(&mut convert_inner_text_to_markdown(subchild, &mut parsing_stack_open_tags));
            md_lines.push(md_chunk);
            md_chunk = vec![MD_LI_CONTINUES];
          }

          md_chunk.append(&mut convert_inner_text_to_markdown(child, &mut parsing_stack_open_tags));

          md_lines.push(md_chunk);
          md_chunk = match parsing_stack_open_tags.pop()
          {
            Some(TagToken::P)       => vec![MD_LI_CONTINUES],
            Some(TagToken::PreCode) => vec![MD_LI_CONTINUES, MD_PRE_CODE_END],
            _ => unreachable!(),
          };

          PartRepr::Multiline
        }
        else
        {
          if prev_repr == PartRepr::Multiline
          {
            md_lines.push(md_chunk);
            md_chunk = vec![MD_LI_CONTINUES];
            md_chunk.append(&mut convert_inner_text_to_markdown(child.trim_start(), &mut parsing_stack_open_tags));
          }
          else
          {
            md_chunk.append(&mut convert_inner_text_to_markdown(child, &mut parsing_stack_open_tags));
          }
          PartRepr::Oneline
        };

        prev_repr = cur_repr;
      }

      md_lines.push(md_chunk);
    }
    else if line.starts_with("<pre><code>")
    {
      let line = &line[11..];
      md_lines.push(vec![]);
      md_lines.push(vec![MD_PRE_CODE_BEGIN]);

      parsing_stack_open_tags.push(TagToken::PreCode);
      if line.ends_with("</code></pre>")
      {
        let line = &line[..line.len() - 13];
        if line.len() > 0
          { md_lines.push(convert_inner_text_to_markdown(line, &mut parsing_stack_open_tags)); }
        md_lines.push(vec![MD_PRE_CODE_END]);
        assert_eq!(parsing_stack_open_tags.pop().unwrap(), TagToken::PreCode);
      }
      else if line.len() > 0
        { md_lines.push(convert_inner_text_to_markdown(line, &mut parsing_stack_open_tags)); }
    }
    else if line.ends_with("</code></pre>")
    {
      let popped = parsing_stack_open_tags.pop().unwrap();
      assert_eq!(popped, TagToken::PreCode);
      let line = &line[..line.len() - 13];
      if line.len() > 0
        { md_lines.push(convert_inner_text_to_markdown(line, &mut parsing_stack_open_tags)); }
      md_lines.push(vec![MD_PRE_CODE_END]);
    }
    else
    {
      md_lines.push(convert_inner_text_to_markdown(line, &mut parsing_stack_open_tags));
    }
  }

  assert_eq!(parsing_stack_open_tags.len(), 0);

  for line in md_lines
  {
    if output_fmt_docstring { print!("///"); if line.len() > 0 { print!(" "); } }
    for str in line
      { print!("{}", str); }
    println!();
  }

  Ok(())
}

fn split_text_at_outermost_tag_boundaries (text: &str) -> Vec<&str>
{
  let mut ret = vec![];
  let mut text = text;

  while let Some(opening_tag_start_pos) = text.find("<")
  {
    let (part, text_remain) = text.split_at(opening_tag_start_pos);
    if part.len() > 0 { ret.push(part); }

    let opening_tag_end_pos = text_remain.find(">").unwrap();
    let tag_name = get_tag_name(&text_remain[..=opening_tag_end_pos]);

    let closing_tag = ["</", tag_name, ">"].join("");
    let closing_tag_pos = text_remain.find(&closing_tag).unwrap();
    let (part, text_remain) = text_remain.split_at(closing_tag_pos + closing_tag.len());

    ret.push(part);

    text = text_remain;
  }

  if text.len() > 0 { ret.push(text); }

  ret
}

fn convert_inner_text_to_markdown<'a> (inner_text: &'a str, parsing_stack_open_tags: &mut ParsingStackOpenTags) -> Vec<&'a str>
{
  let mut ret = vec![];
  let mut inner_text = inner_text;

  while let Some(opening_tag_start_pos) = inner_text.find("<")
  {
    let (part, inner_text_remain) = inner_text.split_at(opening_tag_start_pos);
    if part.len() > 0 { ret.append(&mut unescape(part, parsing_stack_open_tags)); }

    let opening_tag_end_pos = inner_text_remain.find(">").unwrap();
    let (opening_tag, inner_text_remain) = inner_text_remain.split_at(opening_tag_end_pos + 1);
    let tag_name = get_tag_name(opening_tag);

    let closing_tag = ["</", tag_name, ">"].join("");
    let closing_tag_pos = inner_text_remain.find(&closing_tag).unwrap();
    let (in_tag, inner_text_remain) = inner_text_remain.split_at(closing_tag_pos);
    let inner_text_remain = &inner_text_remain[closing_tag.len()..];

    let tag_token = match tag_name
    {
      "em"   =>
        if parsing_stack_open_tags.contains(&TagToken::Code) || parsing_stack_open_tags.contains(&TagToken::PreCode)
          { TagToken::IgnoreEm }
        else
          { TagToken::Em },
      "p"    => TagToken::P,
      "code" => TagToken::Code,
      "span" => TagToken::Span,
      "a"    => TagToken::A,
      _      => panic!("Unknown tag name `{}' in inner text {}", tag_name, inner_text),
    };

    push_md(&mut ret, &tag_token, true);
    parsing_stack_open_tags.push(tag_token);

    match in_tag.find("<")
    {
      Some(_) => ret.append(&mut convert_inner_text_to_markdown(in_tag, parsing_stack_open_tags)),
      None    => ret.append(&mut unescape(in_tag, parsing_stack_open_tags)),
    }

    assert_eq!(parsing_stack_open_tags.pop().unwrap(), tag_token);
    push_md(&mut ret, &tag_token, false);

    if tag_token == TagToken::A
    {
      ret.push(MD_A_URL_BEGIN);
      let href_start_pos = opening_tag.find("href=\"").unwrap() + 6;
      let href_end_pos = href_start_pos + opening_tag[href_start_pos..].find("\"").unwrap();
      ret.push(&opening_tag[href_start_pos..href_end_pos]);
      ret.push(MD_A_URL_END);
    }

    inner_text = inner_text_remain;
  }

  if inner_text.len() > 0 { ret.append(&mut unescape(inner_text, parsing_stack_open_tags)); }

  ret
}

fn unescape<'a> (inner_text: &'a str, parsing_stack_open_tags: &ParsingStackOpenTags) -> Vec<&'a str>
{
  if parsing_stack_open_tags.contains(&TagToken::PreCode) || parsing_stack_open_tags.contains(&TagToken::Code)
  {
    let mut inner_text = inner_text;
    let mut ret = vec![];

    while let Some(fpos) = inner_text.find("&")
    {
      ret.push(&inner_text[..fpos]);
      inner_text = &inner_text[fpos + 1..];
      let escape_code_end = inner_text.find(";").unwrap();

      ret.push(match &inner_text[..escape_code_end]
      {
        "lt" => MD_CODE_LT,
        "gt" => MD_CODE_GT,
        ec => panic!("Unknown escape code `{}'.", ec),
      });

      inner_text = &inner_text[escape_code_end + 1..];
    }

    if inner_text.len() > 0 { ret.push(inner_text); }

    ret
  }
  else
  {
    vec![inner_text]
  }
}

fn get_tag_name (text: &str) -> &str
{
  &text[1..text.find(" ").unwrap_or(text.find(">").unwrap())]
}

fn push_md (ret: &mut Vec<&str>, tag_token: &TagToken, opening: bool)
{
  match tag_token
  {
    TagToken::Em       => ret.push(MD_EM),
    TagToken::IgnoreEm => (),
    TagToken::P        => unreachable!(), // not relevant in this context
    TagToken::Code     => ret.push(MD_CODE),
    TagToken::A        => ret.push(if opening { MD_A_TEXT_BEGIN } else { MD_A_TEXT_END }),
    TagToken::Span     => (), // we ignore the <span whatever=blah> opening and closing tags.
    TagToken::PreCode  => unreachable!(), // <pre><code> and </code></pre> is not relevant in this context
  }
}
