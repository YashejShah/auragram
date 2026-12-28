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

use super::html_unparse::push_escaped;
use super::{
    EntityKind, ParsedText, decode_html_entities, entity_offset, markdown_blockquote,
    markdown_special_link, parse_code, parse_html, parse_link,
};
use std::fmt::Write;

const STYLES: [(&str, &str, &str); 5] = [
    ("**", "<b>", "</b>"),
    ("__", "<i>", "</i>"),
    ("--", "<u>", "</u>"),
    ("~~", "<s>", "</s>"),
    ("||", "<tg-spoiler>", "</tg-spoiler>"),
];

struct Marker {
    offset: usize,
    replacement: Option<&'static str>,
}

fn mixed_tag_end(input: &str) -> Option<usize> {
    let mut quote = None;
    for (index, byte) in input.bytes().enumerate().skip(1) {
        match (quote, byte) {
            (Some(active), byte) if active == byte => quote = None,
            (None, b'\'' | b'"') => quote = Some(byte),
            (None, b'>') => return Some(index),
            (None, b'<') => return None,
            _ => {}
        }
    }
    None
}

// Return a complete tag and its name. Whitespace immediately after '<' is
// text, so a comparison can't swallow a following valid tag.
fn tag(input: &str) -> Option<(&str, &str, bool)> {
    let inside = input.strip_prefix('<')?;
    let closing = inside.starts_with('/');
    let inside = inside.strip_prefix('/').unwrap_or(inside);
    if !inside.as_bytes().first()?.is_ascii_alphabetic() {
        return None;
    }
    let end = mixed_tag_end(input)?;
    let inner = &input[usize::from(closing) + 1..end];
    let name_end = inner
        .find(|c: char| c.is_ascii_whitespace() || c == '/')
        .unwrap_or(inner.len());
    let name = &inner[..name_end];
    if !name
        .bytes()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == b'-')
    {
        return None;
    }
    Some((&input[..=end], name, closing))
}

fn supported_tag(name: &str) -> bool {
    [
        "b",
        "strong",
        "i",
        "em",
        "u",
        "ins",
        "s",
        "strike",
        "del",
        "spoiler",
        "tg-spoiler",
        "span",
        "code",
        "pre",
        "a",
        "blockquote",
        "tg-emoji",
        "emoji",
        "tg-time",
    ]
    .iter()
    .any(|tag| name.eq_ignore_ascii_case(tag))
}

fn raw_code_end(input: &str, opening_len: usize, name: &str) -> usize {
    let mut offset = opening_len;
    while let Some(relative) = input[offset..].find('<') {
        let start = offset + relative;
        if let Some((raw, scanned, closing)) = tag(&input[start..]) {
            offset = start + raw.len();
            if closing && scanned.eq_ignore_ascii_case(name) {
                return offset;
            }
        } else {
            offset = start + 1;
        }
    }
    input.len()
}

fn mixed_link(output: &mut String, label: &str, url: &str, special: Option<Option<EntityKind>>) {
    match special {
        Some(Some(EntityKind::CustomEmoji(id))) => {
            let _ = write!(output, "<tg-emoji emoji-id=\"{id}\">");
            push_escaped(output, &decode_html_entities(label));
            output.push_str("</tg-emoji>");
        }
        Some(Some(EntityKind::FormattedDate { date, format })) => {
            let _ = write!(output, "<tg-time unix=\"{date}\" format=\"{format}\">");
            push_escaped(output, &decode_html_entities(label));
            output.push_str("</tg-time>");
        }
        Some(_) => push_escaped(output, &decode_html_entities(label)),
        None => {
            output.push_str("<a href=\"");
            push_escaped(output, &decode_html_entities(url));
            output.push_str("\">");
            push_escaped(output, &decode_html_entities(label));
            output.push_str("</a>");
        }
    }
}

fn mixed_html(input: &str, blockquotes: bool) -> String {
    let mut output = String::with_capacity(input.len());
    let mut markers: Vec<Marker> = Vec::new();
    let mut open: [Option<usize>; STYLES.len()] = [None; STYLES.len()];
    let mut pos = 0;
    while pos < input.len() {
        let rest = &input[pos..];
        if blockquotes && (pos == 0 || input.as_bytes()[pos - 1] == b'\n') {
            if rest.starts_with("|>") {
                output.push_str("&gt;");
                pos += 2;
                continue;
            }
            if let Some((body, collapsed, consumed)) = markdown_blockquote(rest) {
                output.push_str(if collapsed {
                    "<blockquote expandable>"
                } else {
                    "<blockquote>"
                });
                output.push_str(&mixed_html(&body, false));
                output.push_str("</blockquote>");
                pos += consumed;
                continue;
            }
        }
        if let Some(ch) = rest.strip_prefix('\\').and_then(|tail| tail.chars().next()) {
            if "*_~|`[]()\\-<>".contains(ch) || rest.starts_with("\\![") {
                let start = pos + 1;
                pos = start + ch.len_utf8();
                push_escaped(&mut output, &input[start..pos]);
                continue;
            }
        }
        if let Some((body, kind, end)) = parse_code(input, pos) {
            let close = match kind {
                EntityKind::Pre(language) => {
                    output.push_str("<pre language=\"");
                    push_escaped(&mut output, &language);
                    output.push_str("\">");
                    "</pre>"
                }
                _ => {
                    output.push_str("<code>");
                    "</code>"
                }
            };
            push_escaped(&mut output, &body);
            output.push_str(close);
            pos = end;
            continue;
        }
        if rest.starts_with("![") {
            if let Some((label, url, end)) = parse_link(input, pos + 1) {
                if let Some(special) = markdown_special_link(url) {
                    mixed_link(&mut output, label, url, Some(special));
                    pos = end;
                    continue;
                }
            }
        }
        if let Some((label, url, end)) = parse_link(input, pos) {
            mixed_link(&mut output, label, url, None);
            pos = end;
            continue;
        }
        if let Some((raw, name, closing)) = tag(rest) {
            if supported_tag(name) {
                let end = if !closing
                    && !raw.ends_with("/>")
                    && (name.eq_ignore_ascii_case("code") || name.eq_ignore_ascii_case("pre"))
                {
                    raw_code_end(rest, raw.len(), name)
                } else {
                    raw.len()
                };
                output.push_str(&rest[..end]);
                pos += end;
            } else {
                push_escaped(&mut output, raw);
                pos += raw.len();
            }
            continue;
        }
        if let Some((style, (delimiter, opening, closing))) = STYLES
            .iter()
            .enumerate()
            .find(|(_, (delimiter, _, _))| rest.starts_with(delimiter))
        {
            let index = markers.len();
            let replacement = if let Some(pair) = open[style].take() {
                markers[pair].replacement = Some(opening);
                Some(*closing)
            } else {
                open[style] = Some(index);
                None
            };
            markers.push(Marker {
                offset: output.len(),
                replacement,
            });
            output.push_str(delimiter);
            pos += delimiter.len();
            continue;
        }
        let ch = rest.chars().next().expect("nonempty remainder");
        if ch == '<' {
            output.push_str("&lt;");
        } else {
            output.push(ch);
        }
        pos += ch.len_utf8();
    }
    let mut html = String::with_capacity(output.len());
    let mut cursor = 0;
    for marker in markers {
        if let Some(replacement) = marker.replacement {
            html.push_str(&output[cursor..marker.offset]);
            html.push_str(replacement);
            // All supported style delimiters are two ASCII bytes.
            cursor = marker.offset + 2;
        }
    }
    html.push_str(&output[cursor..]);
    html
}

/// Parse mixed Telegram HTML and PyroBlack-style Markdown without network access.
/// Raw HTML can nest with Markdown styles. Markdown is literal inside code and
/// inside HTML tag attributes. Unknown tags are left as text. This opt-in parser
/// does not change the defaults of the HTML and Markdown send/edit methods.
pub fn parse_pyroblack_mixed(input: &str) -> ParsedText {
    let mut parsed = parse_html(&mixed_html(input, true));
    parsed.entities.sort_by_key(entity_offset);
    parsed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tl::generated::types::MessageEntity::*;

    #[test]
    fn mixes_nested_html_and_markdown_with_utf16_offsets() {
        let parsed =
            parse_pyroblack_mixed("\u{1f642} <b>__one__</b> **<u>two</u>** &amp; --three--");
        assert_eq!(parsed.text, "\u{1f642} one two & three");
        assert!(matches!(
            parsed.entities.as_slice(),
            [MessageEntityItalic(i), MessageEntityBold(first), MessageEntityUnderline(u), MessageEntityBold(second), MessageEntityUnderline(last)]
            if (i.offset, i.length) == (3, 3)
                && (first.offset, first.length) == (3, 3)
                && (u.offset, u.length) == (7, 3)
                && (second.offset, second.length) == (7, 3)
                && (last.offset, last.length) == (13, 5)
        ));
    }

    #[test]
    fn mixed_code_attributes_and_links_preserve_literal_data() {
        let parsed = parse_pyroblack_mixed(concat!(
            "<a href='https://example.com/?q=__x__'>web</a> ",
            "<pre><code class='language-rust'>**not bold** &lt;x&gt;</code></pre> ",
            "`<i>&amp;</i>` [x](https://example.com/?q=\"test\"&amp;b=1)"
        ));
        assert_eq!(parsed.text, "web **not bold** <x> <i>&amp;</i> x");
        assert!(matches!(
            parsed.entities.as_slice(),
            [MessageEntityTextUrl(a), MessageEntityPre(pre), MessageEntityCode(code), MessageEntityTextUrl(b)]
            if a.url == "https://example.com/?q=__x__"
                && pre.language == "rust"
                && code.length == 12
                && b.url == "https://example.com/?q=\"test\"&b=1"
        ));
    }

    #[test]
    fn mixed_quotes_dates_and_invalid_markup() {
        let parsed = parse_pyroblack_mixed(concat!(
            "**><u>one</u>\r\n>__two__ ![date](tg://time?unix=1)||\r\n",
            "![now](tg://time?unix=1) 1 < 2 <literal __attr__> **open"
        ));
        assert_eq!(
            parsed.text,
            "one\r\ntwo date\r\nnow 1 < 2 <literal __attr__> **open"
        );
        assert!(matches!(
            parsed.entities.as_slice(),
            [MessageEntityUnderline(_), MessageEntityBlockquote(q), MessageEntityItalic(_), MessageEntityFormattedDate(d)]
            if q.collapsed && q.length == 13 && d.date == 1
        ));
    }

    #[test]
    fn incomplete_tag_cannot_swallow_the_next_tag_but_attributes_can_contain_angles() {
        let parsed = parse_pyroblack_mixed(
            "x <broken <b>ok</b> <a href='https://example.com/?q=<x>'>web</a>",
        );
        assert_eq!(parsed.text, "x <broken ok web");
        assert!(matches!(
            parsed.entities.as_slice(),
            [MessageEntityBold(bold), MessageEntityTextUrl(link)]
            if (bold.offset, bold.length) == (10, 2) && link.url == "https://example.com/?q=<x>"
        ));
    }
}
