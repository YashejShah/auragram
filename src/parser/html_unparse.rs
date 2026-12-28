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

use super::{entity_byte_range, utf16_boundaries};
use crate::tl::generated::types;
use std::borrow::Cow;
use std::cmp::Reverse;

struct Span {
    start: usize,
    end: usize,
    open: Cow<'static, str>,
    close: &'static str,
}

pub(super) fn push_escaped(output: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&#39;"),
            _ => output.push(ch),
        }
    }
}

fn escaped(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    push_escaped(&mut output, text);
    output
}

pub(super) fn safe_link(url: &str) -> bool {
    let Some((scheme, tail)) = url.split_once(':') else {
        return false;
    };
    !tail.is_empty()
        && !url.chars().any(|ch| ch.is_ascii_control())
        && ["http", "https", "tg", "mailto", "tel", "ftp", "ton"]
            .iter()
            .any(|allowed| scheme.eq_ignore_ascii_case(allowed))
}

pub(super) fn date_format(value: &types::ctor::MessageEntityFormattedDate) -> Option<String> {
    if value.date < 0
        || (value.short_date && value.long_date)
        || (value.short_time && value.long_time)
    {
        return None;
    }
    let mut format = String::new();
    for (present, flag) in [
        (value.day_of_week, 'w'),
        (value.short_date, 'd'),
        (value.long_date, 'D'),
        (value.short_time, 't'),
        (value.long_time, 'T'),
    ] {
        if present {
            format.push(flag);
        }
    }
    if value.relative {
        if !format.is_empty() {
            return None;
        }
        format.push('r');
    }
    Some(format)
}

fn span_for(entity: &types::MessageEntity, boundaries: &[Option<usize>]) -> Option<Span> {
    use types::MessageEntity::*;
    let (offset, length, open, close): (i32, i32, Cow<'static, str>, &'static str) = match entity {
        MessageEntityBold(value) => (value.offset, value.length, "<b>".into(), "</b>"),
        MessageEntityItalic(value) => (value.offset, value.length, "<i>".into(), "</i>"),
        MessageEntityUnderline(value) => (value.offset, value.length, "<u>".into(), "</u>"),
        MessageEntityStrike(value) => (value.offset, value.length, "<s>".into(), "</s>"),
        MessageEntitySpoiler(value) => (
            value.offset,
            value.length,
            "<tg-spoiler>".into(),
            "</tg-spoiler>",
        ),
        MessageEntityCode(value) => (value.offset, value.length, "<code>".into(), "</code>"),
        MessageEntityPre(value) if value.language.is_empty() => {
            (value.offset, value.length, "<pre>".into(), "</pre>")
        }
        MessageEntityPre(value) => (
            value.offset,
            value.length,
            format!(
                "<pre><code class=\"language-{}\">",
                escaped(&value.language)
            )
            .into(),
            "</code></pre>",
        ),
        MessageEntityBlockquote(value) => (
            value.offset,
            value.length,
            if value.collapsed {
                "<blockquote expandable>"
            } else {
                "<blockquote>"
            }
            .into(),
            "</blockquote>",
        ),
        MessageEntityTextUrl(value) if safe_link(&value.url) => (
            value.offset,
            value.length,
            format!("<a href=\"{}\">", escaped(&value.url)).into(),
            "</a>",
        ),
        MessageEntityMentionName(value) if value.user_id > 0 => (
            value.offset,
            value.length,
            format!("<a href=\"tg://user?id={}\">", value.user_id).into(),
            "</a>",
        ),
        MessageEntityCustomEmoji(value) if value.document_id > 0 => (
            value.offset,
            value.length,
            format!("<tg-emoji emoji-id=\"{}\">", value.document_id).into(),
            "</tg-emoji>",
        ),
        MessageEntityFormattedDate(value) => (
            value.offset,
            value.length,
            format!(
                "<tg-time unix=\"{}\" format=\"{}\">",
                value.date,
                date_format(value)?
            )
            .into(),
            "</tg-time>",
        ),
        _ => return None,
    };
    let (start, end) = entity_byte_range(boundaries, offset, length)?;
    Some(Span {
        start,
        end,
        open,
        close,
    })
}

/// Serialize Telegram message entities into the supported HTML dialect.
///
/// Entity offsets and lengths use UTF-16 code units. Invalid ranges, unknown
/// entities, crossing spans, nested links or blockquotes, and overlapping
/// formatted dates leave their text intact. Text URLs are emitted only for
/// `http`, `https`, `tg`, `mailto`, `tel`, `ftp`, and `ton`. Numeric mentions become `tg://user` links; parsing
/// those links again does not resolve the user or its access hash.
pub fn unparse_html(text: &str, entities: &[types::MessageEntity]) -> String {
    if entities.is_empty() {
        return escaped(text);
    }
    let boundaries = utf16_boundaries(text);
    let mut spans: Vec<_> = entities
        .iter()
        .filter_map(|entity| span_for(entity, &boundaries))
        .collect();
    spans.sort_by_key(|span| (span.start, Reverse(span.end), span.close != "</blockquote>"));

    let mut output = String::with_capacity(text.len());
    let mut stack: Vec<(usize, &'static str)> = Vec::new();
    let mut cursor = 0;
    let mut furthest_end = 0;
    for (index, span) in spans.iter().enumerate() {
        let overlaps = span.start < furthest_end
            || spans
                .get(index + 1)
                .is_some_and(|next| next.start < span.end);
        furthest_end = furthest_end.max(span.end);
        if span.close == "</tg-time>" && overlaps {
            continue;
        }
        while stack.last().is_some_and(|(end, _)| *end <= span.start) {
            let (end, close) = stack.pop().expect("active tag");
            push_escaped(&mut output, &text[cursor..end]);
            output.push_str(close);
            cursor = end;
        }
        if stack.last().is_some_and(|(end, _)| span.end > *end) {
            continue;
        }
        if matches!(span.close, "</a>" | "</blockquote>")
            && stack.iter().any(|(_, close)| *close == span.close)
        {
            continue;
        }
        push_escaped(&mut output, &text[cursor..span.start]);
        output.push_str(&span.open);
        cursor = span.start;
        stack.push((span.end, span.close));
    }
    while let Some((end, close)) = stack.pop() {
        push_escaped(&mut output, &text[cursor..end]);
        output.push_str(close);
        cursor = end;
    }
    push_escaped(&mut output, &text[cursor..]);
    output
}

#[cfg(test)]
mod tests {
    use super::super::parse_html;
    use super::*;

    #[test]
    fn round_trips_canonical_telegram_html_and_unordered_entities() {
        let html = concat!(
            "\u{1f642}&lt;<blockquote expandable><b>A&amp;<i>B</i></b></blockquote>",
            "<tg-emoji emoji-id=\"42\">\u{1f642}</tg-emoji>",
            "<tg-time unix=\"1700000000\" format=\"wDT\">soon</tg-time>",
            "<tg-spoiler><u>secret</u></tg-spoiler><s>old</s><code>x</code>&gt;",
        );
        let mut parsed = parse_html(html);
        parsed.entities.reverse();
        let rendered = unparse_html(&parsed.text, &parsed.entities);
        assert_eq!(rendered, html);
        let roundtrip = parse_html(&rendered);
        parsed.entities.reverse();
        assert_eq!(roundtrip.text, parsed.text);
        assert_eq!(roundtrip.entities, parsed.entities);
    }

    #[test]
    fn escapes_plain_text_link_attributes_and_pre_language() {
        assert_eq!(unparse_html("<&>\"'", &[]), "&lt;&amp;&gt;&quot;&#39;");
        let html = concat!(
            "<a href=\"https://example.com/?q=&quot;&amp;x=&lt;\">link</a>",
            "<pre><code class=\"language-rust&quot;&amp;\">&lt;&amp;&gt;</code></pre>",
        );
        let parsed = parse_html(html);
        assert_eq!(unparse_html(&parsed.text, &parsed.entities), html);
        let unsafe_link = types::ctor::MessageEntityTextUrl {
            offset: 0,
            length: 1,
            url: "javascript:ignored".into(),
        }
        .into();
        assert_eq!(unparse_html("&", &[unsafe_link]), "&amp;");
    }

    #[test]
    fn ignores_invalid_utf16_boundaries_crossing_spans_and_overlapping_dates() {
        let bold = types::ctor::MessageEntityBold {
            offset: 2,
            length: 2,
        }
        .into();
        let cross = types::ctor::MessageEntityItalic {
            offset: 3,
            length: 2,
        }
        .into();
        let surrogate = types::ctor::MessageEntityUnderline {
            offset: 1,
            length: 1,
        }
        .into();
        let overflow = types::ctor::MessageEntityBold {
            offset: i32::MAX,
            length: 1,
        }
        .into();
        let mut entities = parse_html("<tg-time unix='1'>\u{1f642}a</tg-time>").entities;
        entities.extend([bold, cross, surrogate, overflow]);
        assert_eq!(
            unparse_html("\u{1f642}ab<", &entities),
            "\u{1f642}<b>ab</b>&lt;"
        );
    }

    #[test]
    fn keeps_the_outer_link_when_malformed_entities_nest_links() {
        let entities = [
            types::ctor::MessageEntityTextUrl {
                offset: 0,
                length: 3,
                url: "https://example.com/".into(),
            }
            .into(),
            types::ctor::MessageEntityMentionName {
                offset: 1,
                length: 1,
                user_id: 42,
            }
            .into(),
            types::ctor::MessageEntityBold {
                offset: 1,
                length: 1,
            }
            .into(),
        ];
        assert_eq!(
            unparse_html("abc", &entities),
            "<a href=\"https://example.com/\">a<b>b</b>c</a>"
        );
    }

    #[test]
    fn serializes_numeric_mentions_without_resolving_them() {
        let mention = types::ctor::MessageEntityMentionName {
            offset: 0,
            length: 3,
            user_id: 42,
        }
        .into();
        let html = unparse_html("Tom", &[mention]);
        assert_eq!(html, "<a href=\"tg://user?id=42\">Tom</a>");
        assert!(matches!(
            parse_html(&html).entities.as_slice(),
            [types::MessageEntity::MessageEntityTextUrl(_)]
        ));
    }
}
