//  auragram - Telegram MTProto API Client Library for Rust
//  Copyright (C) 2026-present irisXDR <https://github.com/irisXDR>
//
//  This file is part of auragram.
//
//  auragram is free software: you can redistribute it and/or modify
//  it under the terms of the GNU Affero General Public License v3.0 as published
//  by the Free Software Foundation, either version 3 of the License, or
//  (at your option) any later version.
//
//  auragram is distributed in the hope that it will be useful,
//  but WITHOUT ANY WARRANTY; without even the implied warranty of
//  MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//  GNU Affero General Public License v3.0 for more details.
//
//  auragram is inspired from Pyroblack <https://github.com/eymarv/pyroblack>
//
//  You should have received a copy of the GNU Affero General Public License v3.0
//  along with auragram.  If not, see <http://www.gnu.org/licenses/>.

use super::html_unparse::{date_format, safe_link};
use super::{entity_byte_range, markdown_special_link, utf16_boundaries};
use crate::tl::generated::types;
use std::cmp::Reverse;
use std::ops::Range;

struct Span {
    start: usize,
    end: usize,
    markup: Markup,
}

enum Markup {
    Style(&'static str),
    Code,
    Pre(String),
    Link(String),
    Image(String),
    Date(String),
}

fn span_for(
    text: &str,
    entity: &types::MessageEntity,
    boundaries: &[Option<usize>],
) -> Option<Span> {
    use types::MessageEntity::*;
    let (offset, length, markup) = match entity {
        MessageEntityBold(e) => (e.offset, e.length, Markup::Style("**")),
        MessageEntityItalic(e) => (e.offset, e.length, Markup::Style("__")),
        MessageEntityUnderline(e) => (e.offset, e.length, Markup::Style("--")),
        MessageEntityStrike(e) => (e.offset, e.length, Markup::Style("~~")),
        MessageEntitySpoiler(e) => (e.offset, e.length, Markup::Style("||")),
        MessageEntityCode(e) => (e.offset, e.length, Markup::Code),
        MessageEntityPre(e) if e.language.is_empty() || valid_language(&e.language) => {
            (e.offset, e.length, Markup::Pre(e.language.clone()))
        }
        MessageEntityTextUrl(e)
            if safe_link(&e.url)
                && !e.url.contains(')')
                && markdown_special_link(&e.url).is_none() =>
        {
            (e.offset, e.length, Markup::Link(e.url.clone()))
        }
        MessageEntityMentionName(e) if e.user_id > 0 => (
            e.offset,
            e.length,
            Markup::Link(format!("tg://user?id={}", e.user_id)),
        ),
        MessageEntityCustomEmoji(e) if e.document_id > 0 => (
            e.offset,
            e.length,
            Markup::Image(format!("tg://emoji?id={}", e.document_id)),
        ),
        MessageEntityFormattedDate(e) => {
            let format = date_format(e)?;
            let mut url = format!("tg://time?unix={}", e.date);
            if !format.is_empty() {
                url.push_str("&format=");
                url.push_str(&format);
            }
            (e.offset, e.length, Markup::Date(url))
        }
        _ => return None,
    };
    let (start, end) = entity_byte_range(boundaries, offset, length)?;
    let body = &text[start..end];
    match &markup {
        Markup::Code if body.contains('`') => return None,
        Markup::Pre(language)
            if body.contains("```")
                || body.ends_with('`')
                || (language.is_empty()
                    && body
                        .split_once('\n')
                        .is_some_and(|(first, _)| valid_language(first.trim()))) =>
        {
            return None;
        }
        Markup::Link(_) | Markup::Image(_) | Markup::Date(_) if body.contains("](") => return None,
        _ => {}
    }
    Some(Span { start, end, markup })
}

fn valid_language(language: &str) -> bool {
    !language.is_empty()
        && language
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '#')
}

fn push_escaped(output: &mut String, text: &str) {
    for ch in text.chars() {
        if "*_~|`[]()\\->".contains(ch) {
            output.push('\\');
        }
        output.push(ch);
    }
}

#[derive(Clone, Copy)]
struct Quote {
    start: usize,
    end: usize,
    collapsed: bool,
}

fn quote_for(
    text: &str,
    entity: &types::MessageEntity,
    boundaries: &[Option<usize>],
) -> Option<Quote> {
    let types::MessageEntity::MessageEntityBlockquote(value) = entity else {
        return None;
    };
    let (start, end) = entity_byte_range(boundaries, value.offset, value.length)?;
    let suffix = &text[end..];
    if (start > 0 && text.as_bytes()[start - 1] != b'\n')
        || (!suffix.is_empty()
            && !suffix.starts_with("\r\n")
            && !(suffix.starts_with('\n') && text.as_bytes()[end - 1] != b'\r'))
    {
        return None;
    }
    Some(Quote {
        start,
        end,
        collapsed: value.collapsed,
    })
}

fn unquoted_span_start(text: &str, cursor: usize) -> usize {
    // Keep the separator after a quote outside any inline delimiters.
    let suffix = &text[cursor..];
    if cursor == 0 {
        0
    } else if suffix.starts_with("\r\n") {
        cursor + 2
    } else if suffix.starts_with('\n') {
        cursor + 1
    } else {
        cursor
    }
}

/// Render Telegram text and entities in the dialect of [`super::parse_pyroblack_markdown`].
///
/// Entity ranges use UTF-16. This supports inline styles, code, fenced code,
/// links, numeric mentions, custom emoji, dates, and line-aligned blockquotes.
/// Unrepresentable entities, such as mid-line quotes and overlapping dates,
/// leave their text intact. Use [`super::unparse_html`] for mid-line quotes.
/// Links use the same scheme allowlist as the HTML serializer; numeric mentions
/// render as `tg://user` links without looking up the user or access hash.
pub fn unparse_pyroblack_markdown(text: &str, entities: &[types::MessageEntity]) -> String {
    let mut output = String::with_capacity(text.len());
    if entities.is_empty() {
        push_escaped(&mut output, text);
        return output;
    }
    let boundaries = utf16_boundaries(text);
    let mut spans: Vec<_> = entities
        .iter()
        .filter_map(|entity| span_for(text, entity, &boundaries))
        .collect();
    // Styles enclosing an equal-range opaque entity go outside it.
    spans.sort_by_key(|span| {
        (
            span.start,
            Reverse(span.end),
            !matches!(span.markup, Markup::Style(_)),
        )
    });
    let mut quotes: Vec<_> = entities
        .iter()
        .filter_map(|entity| quote_for(text, entity, &boundaries))
        .collect();
    quotes.sort_by_key(|quote| (quote.start, Reverse(quote.end)));
    let mut cursor = 0;
    let mut previous_quote_end = None;
    let mut spans = spans.as_slice();
    for quote in quotes {
        if previous_quote_end.is_some_and(|end| quote.start <= end) {
            continue;
        }
        let before = spans.partition_point(|span| span.start < quote.start);
        let (unquoted, rest) = spans.split_at(before);
        let within = rest.partition_point(|span| span.start < quote.end);
        let (quoted, rest) = rest.split_at(within);
        spans = rest;
        let start = unquoted_span_start(text, cursor);
        render_inline(
            &mut output,
            text,
            cursor..quote.start,
            unquoted
                .iter()
                .filter(|span| span.start >= start && span.end < quote.start),
        );
        let reset =
            previous_quote_end.is_some_and(|end| matches!(&text[end..quote.start], "\n" | "\r\n"));
        let mut body = String::new();
        let render_body = |body: &mut String, omit_tail_spoiler| {
            render_inline(
                body,
                text,
                quote.start..quote.end,
                quoted.iter().filter(|span| {
                    span.end <= quote.end
                        && !matches!(span.markup, Markup::Date(_))
                        && !(omit_tail_spoiler
                            && span.end == quote.end
                            && matches!(span.markup, Markup::Style("||")))
                }),
            );
        };
        render_body(&mut body, false);
        if reset && !quote.collapsed && body.ends_with("||") {
            // A reset prefix would mistake a closing spoiler for expandability.
            body.clear();
            render_body(&mut body, true);
        }
        let mut lines = body.split('\n');
        output.push_str(if quote.collapsed || reset { "**>" } else { ">" });
        output.push_str(lines.next().unwrap_or_default());
        for line in lines {
            output.push_str("\n>");
            output.push_str(line);
        }
        if quote.collapsed {
            output.push_str("||");
        }
        cursor = quote.end;
        previous_quote_end = Some(quote.end);
    }
    let start = unquoted_span_start(text, cursor);
    render_inline(
        &mut output,
        text,
        cursor..text.len(),
        spans.iter().filter(|span| span.start >= start),
    );
    output
}

fn render_inline<'a>(
    output: &mut String,
    text: &str,
    range: Range<usize>,
    spans: impl Iterator<Item = &'a Span>,
) {
    let mut stack: Vec<(usize, &'static str)> = Vec::new();
    let mut cursor = range.start;
    let mut furthest_end = range.start;
    let mut spans = spans.peekable();
    while let Some(span) = spans.next() {
        let overlaps =
            span.start < furthest_end || spans.peek().is_some_and(|next| next.start < span.end);
        furthest_end = furthest_end.max(span.end);
        if span.start < cursor || (matches!(span.markup, Markup::Date(_)) && overlaps) {
            continue;
        }
        while stack.last().is_some_and(|(end, _)| *end <= span.start) {
            let (end, close) = stack.pop().expect("active style");
            push_escaped(output, &text[cursor..end]);
            output.push_str(close);
            cursor = end;
        }
        if stack.last().is_some_and(|(end, _)| span.end > *end) {
            continue;
        }
        if let Markup::Style(delimiter) = &span.markup {
            if stack.iter().any(|(_, active)| active == delimiter) {
                continue;
            }
            push_escaped(output, &text[cursor..span.start]);
            output.push_str(delimiter);
            cursor = span.start;
            stack.push((span.end, delimiter));
            continue;
        }
        push_escaped(output, &text[cursor..span.start]);
        let body = &text[span.start..span.end];
        match &span.markup {
            Markup::Code => {
                output.push('`');
                output.push_str(body);
                output.push('`');
            }
            Markup::Pre(language) => {
                output.push_str("```");
                if !language.is_empty() {
                    output.push_str(language);
                    output.push('\n');
                }
                output.push_str(body);
                output.push_str("```");
            }
            Markup::Link(url) | Markup::Image(url) | Markup::Date(url) => {
                if !matches!(span.markup, Markup::Link(_)) {
                    output.push('!');
                }
                output.push('[');
                output.push_str(body);
                output.push_str("](");
                output.push_str(url);
                output.push(')');
            }
            Markup::Style(_) => unreachable!(),
        }
        cursor = span.end;
    }
    while let Some((end, close)) = stack.pop() {
        push_escaped(output, &text[cursor..end]);
        output.push_str(close);
        cursor = end;
    }
    push_escaped(output, &text[cursor..range.end]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_pyroblack_markdown;
    use types::ctor;

    #[test]
    fn pyroblack_markdown_round_trips_reordered_utf16_entities() {
        let source = concat!(
            "\u{1f642} **bold __italic__ --underline--** ~~old~~ ||spoiler|| ",
            "[label](https://example.com) `code`\n```rust\nfn main() {}``` ",
            "![emoji](tg://emoji?id=42) ![date](tg://time?unix=1700000000&format=wDT)"
        );
        let parsed = parse_pyroblack_markdown(source);
        let mut unordered = parsed.entities.clone();
        unordered.reverse();
        let rendered = unparse_pyroblack_markdown(&parsed.text, &unordered);
        assert_eq!(rendered, source);
        let roundtrip = parse_pyroblack_markdown(&rendered);
        assert_eq!(
            (roundtrip.text, roundtrip.entities),
            (parsed.text, parsed.entities)
        );
    }

    #[test]
    fn pyroblack_markdown_escapes_plain_text_and_bold_at_line_start() {
        let plain = "**not bold** __x__ --x-- ~~x~~ ||x|| `x` ![x](tg://emoji?id=2) \\\n>not a quote\n|>literal";
        let roundtrip = parse_pyroblack_markdown(&unparse_pyroblack_markdown(plain, &[]));
        assert_eq!(roundtrip.text, plain);
        assert!(roundtrip.entities.is_empty());
        let entities = vec![
            ctor::MessageEntityBold {
                offset: 0,
                length: 2,
            }
            .into(),
        ];
        let roundtrip = parse_pyroblack_markdown(&unparse_pyroblack_markdown(">a", &entities));
        assert_eq!(roundtrip.text, ">a");
        assert_eq!(roundtrip.entities, entities);
    }

    #[test]
    fn pyroblack_markdown_preserves_unrepresentable_text_and_numeric_mentions() {
        let entities = vec![
            ctor::MessageEntityBold {
                offset: 1,
                length: 1,
            }
            .into(),
            ctor::MessageEntityTextUrl {
                offset: 2,
                length: 3,
                url: "javascript:ignored".into(),
            }
            .into(),
            ctor::MessageEntityCode {
                offset: 2,
                length: 3,
            }
            .into(),
        ];
        let text = "\u{1f642}x`y";
        let roundtrip = parse_pyroblack_markdown(&unparse_pyroblack_markdown(text, &entities));
        assert_eq!(roundtrip.text, text);
        assert!(roundtrip.entities.is_empty());
        let mention = ctor::MessageEntityMentionName {
            offset: 0,
            length: 5,
            user_id: 42,
        }
        .into();
        assert_eq!(
            unparse_pyroblack_markdown("alice", &[mention]),
            "[alice](tg://user?id=42)"
        );
    }

    #[test]
    fn pyroblack_quotes_round_trip_inline_styles_fences_and_crlf() {
        let source = concat!(
            "\u{1f642}\r\n>__one__\r\n>two\r\n",
            "**>```rust\r\n>let n = 1;\r\n>```||\r\nend"
        );
        let parsed = parse_pyroblack_markdown(source);
        assert_eq!(parsed.entities.len(), 4);
        let mut spans = parsed.entities.clone();
        spans.reverse();
        let rendered = unparse_pyroblack_markdown(&parsed.text, &spans);
        // The quote preserves CRLF in the text; the fence header newline is markup.
        assert_eq!(rendered, source.replace("```rust\r\n", "```rust\n"));
        let reparsed = parse_pyroblack_markdown(&rendered);
        assert_eq!(
            (reparsed.text, reparsed.entities),
            (parsed.text, parsed.entities)
        );
    }

    #[test]
    fn adjacent_plain_quotes_are_distinct_even_with_an_ambiguous_tail_spoiler() {
        let first: types::MessageEntity = ctor::MessageEntityBlockquote {
            offset: 0,
            length: 3,
            collapsed: false,
        }
        .into();
        let second: types::MessageEntity = ctor::MessageEntityBlockquote {
            offset: 4,
            length: 3,
            collapsed: false,
        }
        .into();
        let spoiler = ctor::MessageEntitySpoiler {
            offset: 4,
            length: 3,
        }
        .into();
        let outer = ctor::MessageEntityItalic {
            offset: 0,
            length: 4,
        }
        .into();
        let rendered = unparse_pyroblack_markdown(
            "one\ntwo",
            &[second.clone(), outer, spoiler, first.clone()],
        );
        assert_eq!(rendered, ">one\n**>two");
        let parsed = parse_pyroblack_markdown(&rendered);
        assert_eq!(parsed.text, "one\ntwo");
        assert_eq!(parsed.entities, vec![first, second]);
    }

    #[test]
    fn invalid_quote_boundaries_keep_text_and_valid_inline_styles() {
        let quote = ctor::MessageEntityBlockquote {
            offset: 1,
            length: 3,
            collapsed: false,
        }
        .into();
        let bold: types::MessageEntity = ctor::MessageEntityBold {
            offset: 1,
            length: 3,
        }
        .into();
        let rendered = unparse_pyroblack_markdown("xone!", &[quote, bold.clone()]);
        assert_eq!(rendered, "x**one**!");
        assert_eq!(parse_pyroblack_markdown(&rendered).entities, vec![bold]);
        let quote = ctor::MessageEntityBlockquote {
            offset: 0,
            length: 2,
            collapsed: false,
        }
        .into();
        let rendered = unparse_pyroblack_markdown("a\r\nb", &[quote]);
        assert_eq!(rendered, "a\r\nb");
        assert!(parse_pyroblack_markdown(&rendered).entities.is_empty());
    }

    #[test]
    fn inline_style_ending_after_separator_does_not_consume_quote_prefix() {
        let style: types::MessageEntity = ctor::MessageEntityBold {
            offset: 0,
            length: 2,
        }
        .into();
        let quote: types::MessageEntity = ctor::MessageEntityBlockquote {
            offset: 2,
            length: 1,
            collapsed: false,
        }
        .into();
        let rendered = unparse_pyroblack_markdown("a\nb", &[style, quote.clone()]);
        assert_eq!(rendered, "a\n>b");
        assert_eq!(parse_pyroblack_markdown(&rendered).entities, vec![quote]);
    }

    #[test]
    fn inline_style_starting_on_separator_does_not_leak_into_quote() {
        for separator in ["\n", "\r\n"] {
            let text = format!("one{separator}two");
            let quote: types::MessageEntity = ctor::MessageEntityBlockquote {
                offset: 0,
                length: 3,
                collapsed: false,
            }
            .into();
            let italic = ctor::MessageEntityItalic {
                offset: 3,
                length: separator.len() as i32 + 3,
            }
            .into();
            let rendered = unparse_pyroblack_markdown(&text, &[quote.clone(), italic]);
            assert_eq!(rendered, format!(">{text}"));
            let parsed = parse_pyroblack_markdown(&rendered);
            assert_eq!((parsed.text, parsed.entities), (text, vec![quote]));
        }
    }

    #[test]
    fn touching_quote_ranges_do_not_emit_a_prefix_mid_line() {
        let first: types::MessageEntity = ctor::MessageEntityBlockquote {
            offset: 0,
            length: 4,
            collapsed: false,
        }
        .into();
        let second = ctor::MessageEntityBlockquote {
            offset: 4,
            length: 4,
            collapsed: false,
        }
        .into();
        let text = "one\n\ntwo";
        let rendered = unparse_pyroblack_markdown(text, &[first.clone(), second]);
        assert_eq!(rendered, ">one\n>\ntwo");
        let parsed = parse_pyroblack_markdown(&rendered);
        assert_eq!(parsed.text, text);
        assert_eq!(parsed.entities, vec![first]);
    }
}
