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

use crate::tl::generated::types;

mod html_unparse;
mod markdown_unparse;
mod mixed;
pub use html_unparse::unparse_html;
pub use markdown_unparse::unparse_pyroblack_markdown;
pub use mixed::parse_pyroblack_mixed;

#[derive(Clone, Debug, PartialEq, Eq)]
enum EntityKind {
    Bold,
    Italic,
    Underline,
    Strike,
    Spoiler,
    Code,
    Pre(String),
    TextUrl(String),
    Quote { collapsed: bool },
    CustomEmoji(i64),
    FormattedDate { date: i32, format: String },
}

#[derive(Clone, Debug)]
struct ParsedEntity {
    offset: i32,
    length: i32,
    kind: EntityKind,
}

#[derive(Clone, Debug, Default)]
pub struct ParsedText {
    pub text: String,
    pub entities: Vec<types::MessageEntity>,
}

fn utf16_len(value: &str) -> i32 {
    value.encode_utf16().count().min(i32::MAX as usize) as i32
}

fn utf16_boundaries(text: &str) -> Vec<Option<usize>> {
    let mut boundaries = vec![Some(0)];
    for (offset, ch) in text.char_indices() {
        // There is no UTF-8 boundary between a UTF-16 surrogate pair.
        if ch.len_utf16() == 2 {
            boundaries.push(None);
        }
        boundaries.push(Some(offset + ch.len_utf8()));
    }
    boundaries
}

fn entity_byte_range(
    boundaries: &[Option<usize>],
    offset: i32,
    length: i32,
) -> Option<(usize, usize)> {
    if offset < 0 || length <= 0 {
        return None;
    }
    let end_offset = offset.checked_add(length)?;
    Some((
        boundaries.get(offset as usize).copied().flatten()?,
        boundaries.get(end_offset as usize).copied().flatten()?,
    ))
}

fn entity(offset: i32, length: i32, kind: EntityKind) -> types::MessageEntity {
    match kind {
        EntityKind::Bold => {
            types::MessageEntity::MessageEntityBold(types::ctor::MessageEntityBold {
                offset,
                length,
            })
        }
        EntityKind::Italic => {
            types::MessageEntity::MessageEntityItalic(types::ctor::MessageEntityItalic {
                offset,
                length,
            })
        }
        EntityKind::Underline => {
            types::MessageEntity::MessageEntityUnderline(types::ctor::MessageEntityUnderline {
                offset,
                length,
            })
        }
        EntityKind::Strike => {
            types::MessageEntity::MessageEntityStrike(types::ctor::MessageEntityStrike {
                offset,
                length,
            })
        }
        EntityKind::Spoiler => {
            types::MessageEntity::MessageEntitySpoiler(types::ctor::MessageEntitySpoiler {
                offset,
                length,
            })
        }
        EntityKind::Code => {
            types::MessageEntity::MessageEntityCode(types::ctor::MessageEntityCode {
                offset,
                length,
            })
        }
        EntityKind::Pre(language) => {
            types::MessageEntity::MessageEntityPre(types::ctor::MessageEntityPre {
                offset,
                length,
                language,
            })
        }
        EntityKind::TextUrl(url) => {
            types::MessageEntity::MessageEntityTextUrl(types::ctor::MessageEntityTextUrl {
                offset,
                length,
                url,
            })
        }
        EntityKind::Quote { collapsed } => {
            types::MessageEntity::MessageEntityBlockquote(types::ctor::MessageEntityBlockquote {
                collapsed,
                offset,
                length,
            })
        }
        EntityKind::CustomEmoji(document_id) => {
            types::MessageEntity::MessageEntityCustomEmoji(
                types::ctor::MessageEntityCustomEmoji {
                    offset,
                    length,
                    document_id,
                },
            )
        }
        EntityKind::FormattedDate { date, format } => {
            let relative = format.contains('r');
            let short_time = format.contains('t');
            let long_time = format.contains('T');
            let short_date = format.contains('d');
            let long_date = format.contains('D');
            let day_of_week = format.contains('w');
            types::MessageEntity::MessageEntityFormattedDate(
                types::ctor::MessageEntityFormattedDate {
                    relative,
                    short_time,
                    long_time,
                    short_date,
                    long_date,
                    day_of_week,
                    offset,
                    length,
                    date,
                },
            )
        }
    }
}

struct Segment {
    text: String,
    entities: Vec<ParsedEntity>,
    end: usize,
    closed: bool,
}

fn shift_entities(entities: &mut [ParsedEntity], shift: i32) {
    for entity in entities {
        entity.offset += shift;
    }
}

const LEGACY_DELIMITERS: [(&str, EntityKind); 5] = [
    ("**", EntityKind::Bold),
    ("__", EntityKind::Underline),
    ("~~", EntityKind::Strike),
    ("||", EntityKind::Spoiler),
    ("_", EntityKind::Italic),
];

const PYROBLACK_DELIMITERS: [(&str, EntityKind); 5] = [
    ("**", EntityKind::Bold),
    ("__", EntityKind::Italic),
    ("--", EntityKind::Underline),
    ("~~", EntityKind::Strike),
    ("||", EntityKind::Spoiler),
];

fn parse_link(input: &str, start: usize) -> Option<(&str, &str, usize)> {
    if !input[start..].starts_with('[') {
        return None;
    }
    let label_end = input[start + 1..].find("](")? + start + 1;
    let url_end = input[label_end + 2..].find(')')? + label_end + 2;
    let label = &input[start + 1..label_end];
    let url = &input[label_end + 2..url_end];
    if label.is_empty() || url.is_empty() {
        return None;
    }
    Some((label, url, url_end + 1))
}

// The outer Option distinguishes unknown URL forms from recognized but invalid entities.
fn markdown_special_link(url: &str) -> Option<Option<EntityKind>> {
    if let Some(query) = url.strip_prefix("tg://emoji?") {
        let id = markdown_query_parameter(query, "id")
            .and_then(|id| id.parse::<i64>().ok())
            .filter(|id| *id > 0);
        return Some(id.map(EntityKind::CustomEmoji));
    }
    let query = url.strip_prefix("tg://time?")?;
    let format = markdown_query_parameter(query, "format").unwrap_or_default();
    let date = markdown_query_parameter(query, "unix")
        .and_then(|date| date.parse::<i32>().ok())
        .filter(|date| *date >= 0);
    Some(date.filter(|_| valid_date_format(format)).map(|date| {
        EntityKind::FormattedDate {
            date,
            format: format.to_owned(),
        }
    }))
}

fn markdown_query_parameter<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find_map(|(name, value)| (name == key).then_some(value))
}

fn parse_code(input: &str, start: usize) -> Option<(String, EntityKind, usize)> {
    if input[start..].starts_with("```") {
        let after_open = start + 3;
        let close = input[after_open..].find("```")? + after_open;
        let raw = &input[after_open..close];
        let (language, body) = if let Some(newline) = raw.find('\n') {
            let first = raw[..newline].trim();
            if !first.is_empty()
                && first
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '#')
            {
                (first.to_string(), &raw[newline + 1..])
            } else {
                (String::new(), raw)
            }
        } else {
            (String::new(), raw)
        };
        return Some((body.to_string(), EntityKind::Pre(language), close + 3));
    }
    if input[start..].starts_with('`') {
        let after_open = start + 1;
        let close = input[after_open..].find('`')? + after_open;
        return Some((
            input[after_open..close].to_string(),
            EntityKind::Code,
            close + 1,
        ));
    }
    None
}

fn markdown_blockquote(input: &str) -> Option<(String, bool, usize)> {
    let (mut line, expandable) = if let Some(line) = input.strip_prefix("**>") {
        (line, true)
    } else {
        (input.strip_prefix('>')?, false)
    };
    let mut body = String::new();
    let remaining = loop {
        let Some(newline) = line.find('\n') else {
            body.push_str(line);
            break "";
        };
        let (content, separator) = match line[..newline].strip_suffix('\r') {
            Some(content) => (content, "\r\n"),
            None => (&line[..newline], "\n"),
        };
        body.push_str(content);
        let Some(next) = line[newline + 1..].strip_prefix('>') else {
            // Leave the terminator outside the blockquote entity.
            break &line[content.len()..];
        };
        body.push_str(separator);
        line = next;
    };
    let collapsed = expandable && body.ends_with("||");
    if collapsed {
        body.truncate(body.len() - 2);
    }
    Some((body, collapsed, input.len() - remaining.len()))
}

fn parse_segment(
    input: &str,
    start: usize,
    closing: Option<&str>,
    delimiters: &[(&str, EntityKind)],
    blockquotes: bool,
) -> Segment {
    let mut output = String::new();
    let mut entities = Vec::new();
    let mut pos = start;
    while pos < input.len() {
        if let Some(closing) = closing {
            if input[pos..].starts_with(closing) {
                return Segment {
                    text: output,
                    entities,
                    end: pos + closing.len(),
                    closed: true,
                };
            }
        }

        let rest = &input[pos..];
        if blockquotes && (pos == 0 || input.as_bytes()[pos - 1] == b'\n') {
            if rest.starts_with("|>") {
                pos += 1;
                continue;
            }
            if let Some((body, collapsed, consumed)) = markdown_blockquote(rest) {
                let mut quote = parse_segment(&body, 0, None, delimiters, false);
                let offset = utf16_len(&output);
                let length = utf16_len(&quote.text);
                quote.entities.retain(|entity| !matches!(entity.kind, EntityKind::FormattedDate { .. }));
                shift_entities(&mut quote.entities, offset);
                entities.extend(quote.entities);
                if length > 0 {
                    entities.push(ParsedEntity { offset, length, kind: EntityKind::Quote { collapsed } });
                }
                output.push_str(&quote.text);
                pos += consumed;
                continue;
            }
        }
        if rest.starts_with('\\') && rest.len() > 1 {
            let ch = rest[1..].chars().next().unwrap_or('\\');
            if "**__~~||`[]()\\".contains(ch)
                || rest.starts_with("\\![")
                || (matches!(ch, '-' | '>')
                    && delimiters.iter().any(|(delimiter, _)| *delimiter == "--"))
            {
                output.push(ch);
                pos += 1 + ch.len_utf8();
                continue;
            }
        }

        if let Some((body, kind, end)) = parse_code(input, pos) {
            let offset = utf16_len(&output);
            let length = utf16_len(&body);
            output.push_str(&body);
            entities.push(ParsedEntity {
                offset,
                length,
                kind,
            });
            pos = end;
            continue;
        }

        if rest.starts_with("![") {
            if let Some((label, url, end)) = parse_link(input, pos + 1) {
                if let Some(kind) = markdown_special_link(url) {
                    if let Some(kind) = kind {
                        entities.push(ParsedEntity {
                            offset: utf16_len(&output),
                            length: utf16_len(label),
                            kind,
                        });
                    }
                    output.push_str(label);
                    pos = end;
                    continue;
                }
            }
        }

        if let Some((label, url, end)) = parse_link(input, pos) {
            let offset = utf16_len(&output);
            let length = utf16_len(label);
            output.push_str(label);
            entities.push(ParsedEntity {
                offset,
                length,
                kind: EntityKind::TextUrl(url.to_owned()),
            });
            pos = end;
            continue;
        }

        let mut matched = false;
        for (delimiter, kind) in delimiters {
            let delimiter = *delimiter;
            if !rest.starts_with(delimiter) || closing == Some(delimiter) {
                continue;
            }
            let inner = parse_segment(input, pos + delimiter.len(), Some(delimiter), delimiters, false);
            if inner.closed {
                let offset = utf16_len(&output);
                let length = utf16_len(&inner.text);
                let mut nested = inner.entities;
                // Telegram does not allow a date entity to overlap another style.
                nested.retain(|entity| !matches!(entity.kind, EntityKind::FormattedDate { .. }));
                shift_entities(&mut nested, offset);
                entities.extend(nested);
                entities.push(ParsedEntity {
                    offset,
                    length,
                    kind: kind.clone(),
                });
                output.push_str(&inner.text);
                pos = inner.end;
                matched = true;
                break;
            }
        }
        if matched {
            continue;
        }

        let ch = rest.chars().next().unwrap_or_default();
        output.push(ch);
        pos += ch.len_utf8();
    }
    Segment {
        text: output,
        entities,
        end: pos,
        closed: false,
    }
}

/// Parse Auragram's Markdown subset: **bold**,
/// _italic_, __underline__, ~~strike~~, ||spoiler||, `code`, ```pre``` and
/// `[text](url)`. `![label](tg://emoji?id=...)` and
/// `![label](tg://time?unix=...&format=...)` produce custom emoji and
/// formatted-date entities. Offsets are UTF-16 code units, matching Telegram entities.
pub fn parse_markdown(input: &str) -> ParsedText {
    parse_markdown_with_delimiters(input, &LEGACY_DELIMITERS, false)
}

/// Parse Markdown with PyroBlack's `__italic__` and `--underline--`.
/// Other inline syntax matches [`parse_markdown`]. At the start of a line,
/// `>` begins a blockquote; `**>` starts a new one and makes it expandable
/// if the final quoted line ends with `||`. Use `|>` for a literal `>`.
/// A backslash can also escape a literal `>`.
/// This is not MarkdownV2 or a mixed HTML/Markdown parser.
pub fn parse_pyroblack_markdown(input: &str) -> ParsedText {
    parse_markdown_with_delimiters(input, &PYROBLACK_DELIMITERS, true)
}

fn parse_markdown_with_delimiters(
    input: &str,
    delimiters: &[(&str, EntityKind)],
    blockquotes: bool,
) -> ParsedText {
    let parsed = parse_segment(input, 0, None, delimiters, blockquotes);
    let mut entities = parsed
        .entities
        .into_iter()
        .map(|value| entity(value.offset, value.length, value.kind))
        .collect::<Vec<_>>();
    entities.sort_by_key(entity_offset);
    ParsedText {
        text: parsed.text,
        entities,
    }
}

pub fn entity_offset(value: &types::MessageEntity) -> i32 {
    match value {
        types::MessageEntity::MessageEntityBold(value) => value.offset,
        types::MessageEntity::MessageEntityItalic(value) => value.offset,
        types::MessageEntity::MessageEntityUnderline(value) => value.offset,
        types::MessageEntity::MessageEntityStrike(value) => value.offset,
        types::MessageEntity::MessageEntitySpoiler(value) => value.offset,
        types::MessageEntity::MessageEntityCode(value) => value.offset,
        types::MessageEntity::MessageEntityPre(value) => value.offset,
        types::MessageEntity::MessageEntityTextUrl(value) => value.offset,
        types::MessageEntity::MessageEntityBlockquote(value) => value.offset,
        types::MessageEntity::MessageEntityCustomEmoji(value) => value.offset,
        types::MessageEntity::MessageEntityFormattedDate(value) => value.offset,
        _ => 0,
    }
}

fn decode_html_entities(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find('&') {
        output.push_str(&rest[..pos]);
        let tail = &rest[pos..];
        let Some(semi) = tail.find(';') else {
            output.push_str(tail);
            return output;
        };
        let entity = &tail[1..semi];
        let decoded = match entity {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if entity.starts_with("#x") => u32::from_str_radix(&entity[2..], 16)
                .ok()
                .and_then(char::from_u32),
            _ if entity.starts_with('#') => {
                entity[1..].parse::<u32>().ok().and_then(char::from_u32)
            }
            _ => None,
        };
        if let Some(decoded) = decoded {
            output.push(decoded);
            rest = &tail[semi + 1..];
        } else {
            output.push('&');
            rest = &tail[1..];
        }
    }
    output.push_str(rest);
    output
}

fn append_html_text(output: &mut String, offset: &mut i32, text: &str) {
    let text = decode_html_entities(text);
    *offset = offset.saturating_add(utf16_len(&text));
    output.push_str(&text);
}

fn html_attributes(mut rest: &str) -> impl Iterator<Item = (&str, Option<&str>)> {
    std::iter::from_fn(move || loop {
        rest = rest.trim_start();
        if rest.is_empty() || rest.starts_with('/') {
            return None;
        }
        let name_len = rest
            .find(|ch: char| ch.is_whitespace() || ch == '=')
            .unwrap_or(rest.len());
        if name_len == 0 {
            rest = &rest[1..];
            continue;
        }
        let name = &rest[..name_len];
        rest = rest[name_len..].trim_start();
        if !rest.starts_with('=') {
            return Some((name, None));
        }
        rest = rest[1..].trim_start();
        if let Some(quote) = rest
            .chars()
            .next()
            .filter(|ch| matches!(ch, '\'' | '"'))
        {
            let quoted = &rest[quote.len_utf8()..];
            let value = if let Some(end) = quoted.find(quote) {
                let value = &quoted[..end];
                rest = &quoted[end + quote.len_utf8()..];
                value
            } else {
                rest = "";
                quoted
            };
            return Some((name, Some(value)));
        }
        let value_len = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let value = &rest[..value_len];
        rest = &rest[value_len..];
        return Some((name, Some(value)));
    })
}

fn html_attribute<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    html_attributes(attrs).find_map(|(key, value)| {
        key.eq_ignore_ascii_case(name)
            .then_some(value)
            .flatten()
    })
}

fn valid_date_format(mut format: &str) -> bool {
    if format == "r" {
        return true;
    }
    format = format.strip_prefix('w').unwrap_or(format);
    if let Some(rest) = format.strip_prefix('d').or_else(|| format.strip_prefix('D')) {
        format = rest;
    }
    if let Some(rest) = format.strip_prefix('t').or_else(|| format.strip_prefix('T')) {
        format = rest;
    }
    format.is_empty()
}

fn html_tag_end(rest: &str) -> Option<usize> {
    let mut quote = None;
    for (index, ch) in rest.char_indices().skip(1) {
        match (quote, ch) {
            (Some(active), ch) if active == ch => quote = None,
            (None, '\'' | '"') => quote = Some(ch),
            (None, '>') => return Some(index),
            _ => {}
        }
    }
    None
}

fn html_tag_kind(name: &str, attrs: &str) -> Option<EntityKind> {
    match name {
        "b" | "strong" => Some(EntityKind::Bold),
        "i" | "em" => Some(EntityKind::Italic),
        "u" | "ins" => Some(EntityKind::Underline),
        "s" | "strike" | "del" => Some(EntityKind::Strike),
        "spoiler" | "tg-spoiler" => Some(EntityKind::Spoiler),
        "span" if html_attribute(attrs, "class") == Some("tg-spoiler") => {
            Some(EntityKind::Spoiler)
        }
        "code" => Some(EntityKind::Code),
        "pre" => {
            let language = html_attribute(attrs, "language")
                .map(decode_html_entities)
                .unwrap_or_default();
            Some(EntityKind::Pre(language))
        }
        "a" => html_attribute(attrs, "href")
            .map(|url| EntityKind::TextUrl(decode_html_entities(url))),
        "blockquote" => Some(EntityKind::Quote {
            collapsed: html_attributes(attrs)
                .any(|(key, _)| key.eq_ignore_ascii_case("expandable")),
        }),
        "tg-emoji" => html_attribute(attrs, "emoji-id")?
            .parse::<i64>()
            .ok()
            .filter(|id| *id > 0)
            .map(EntityKind::CustomEmoji),
        "emoji" => html_attribute(attrs, "id")?
            .parse::<i64>()
            .ok()
            .filter(|id| *id > 0)
            .map(EntityKind::CustomEmoji),
        "tg-time" => {
            let date = html_attribute(attrs, "unix")?
                .parse::<i32>()
                .ok()
                .filter(|date| *date >= 0)?;
            let format = html_attribute(attrs, "format").unwrap_or_default();
            valid_date_format(format).then(|| EntityKind::FormattedDate {
                date,
                format: format.to_owned(),
            })
        }
        _ => None,
    }
}

/// Parse the HTML subset supported by Telegram/Pyrogram: b/strong, i/em,
/// u/ins, s/strike/del, code, pre, a href, spoiler/tg-spoiler, blockquote,
/// custom emoji, and formatted dates. Invalid custom emoji and date attributes
/// produce plain text instead of an entity.
pub fn parse_html(input: &str) -> ParsedText {
    #[derive(Clone)]
    struct OpenTag {
        name: String,
        offset: i32,
        kind: Option<EntityKind>,
        entity_start: usize,
        date_overlaps_open: bool,
    }

    let mut output = String::new();
    let mut offset = 0i32;
    let mut entities = Vec::new();
    let mut stack: Vec<OpenTag> = Vec::new();
    let mut pos = 0usize;
    while pos < input.len() {
        let rest = &input[pos..];
        if !rest.starts_with('<') {
            let next = rest.find('<').unwrap_or(rest.len());
            append_html_text(&mut output, &mut offset, &rest[..next]);
            pos += next;
            continue;
        }
        let Some(close_angle) = html_tag_end(rest) else {
            append_html_text(&mut output, &mut offset, rest);
            break;
        };
        let raw_tag = &rest[1..close_angle];
        let closing = raw_tag.starts_with('/');
        let trimmed = raw_tag.trim_start_matches('/').trim();
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let name = parts
            .next()
            .unwrap_or_default()
            .trim_end_matches('/')
            .to_ascii_lowercase();
        let attrs = parts.next().unwrap_or_default();
        if name.is_empty() {
            append_html_text(&mut output, &mut offset, &rest[..close_angle + 1]);
            pos += close_angle + 1;
            continue;
        }
        if closing {
            if let Some(index) = stack.iter().rposition(|tag| tag.name == name) {
                let tag = stack.remove(index);
                let length = offset - tag.offset;
                if let (true, Some(kind)) = (length > 0, tag.kind) {
                    let drop_date = matches!(&kind, EntityKind::FormattedDate { .. })
                        && (tag.date_overlaps_open
                            || tag.entity_start < entities.len()
                            || stack.iter().any(|open| open.kind.is_some()));
                    if !drop_date {
                        entities.push(ParsedEntity {
                            offset: tag.offset,
                            length,
                            kind,
                        });
                    }
                }
            } else {
                append_html_text(&mut output, &mut offset, &rest[..close_angle + 1]);
            }
        } else {
            let mut kind = html_tag_kind(&name, attrs);
            let mut force_push = false;
            if name == "code" {
                let mut inside_pre = false;
                if let Some(pre) = stack.iter_mut().rev().find(|tag| tag.name == "pre") {
                    inside_pre = true;
                    if let (Some(EntityKind::Pre(language)), Some(language_override)) = (
                        pre.kind.as_mut(),
                        html_attribute(attrs, "class")
                            .and_then(|class| class.strip_prefix("language-"))
                            .filter(|language| !language.is_empty()),
                    ) {
                        *language = decode_html_entities(language_override);
                    }
                }
                if inside_pre {
                    kind = None;
                    force_push = true;
                }
            }
            if force_push
                || kind.is_some()
                || matches!(name.as_str(), "tg-emoji" | "emoji" | "tg-time")
            {
                let date_overlaps_open = matches!(&kind, Some(EntityKind::FormattedDate { .. }))
                    && stack.iter().any(|tag| tag.kind.is_some());
                stack.push(OpenTag {
                    name,
                    offset,
                    kind,
                    entity_start: entities.len(),
                    date_overlaps_open,
                });
            }
        }
        pos += close_angle + 1;
    }

    ParsedText {
        text: output,
        entities: entities
            .into_iter()
            .map(|value| entity(value.offset, value.length, value.kind))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_markdown() {
        let parsed = parse_markdown("hello **bold** and `code` [link](https://example.com)");
        assert_eq!(parsed.text, "hello bold and code link");
        assert_eq!(parsed.entities.len(), 3);
        assert_eq!(entity_offset(&parsed.entities[0]), 6);
    }

    #[test]
    fn pyroblack_delimiters_are_opt_in_and_nest() {
        let legacy = parse_markdown("__a__ _b_ --c--");
        assert_eq!(legacy.text, "a b --c--");
        assert!(matches!(&legacy.entities[..], [types::MessageEntity::MessageEntityUnderline(_), types::MessageEntity::MessageEntityItalic(_)]));
        let pyro = parse_pyroblack_markdown("**__a__ --b--** _c_");
        assert_eq!(pyro.text, "a b _c_");
        assert!(matches!(&pyro.entities[..], [types::MessageEntity::MessageEntityItalic(a), types::MessageEntity::MessageEntityBold(bold), types::MessageEntity::MessageEntityUnderline(b)] if a.offset == 0 && bold.length == 3 && b.offset == 2));
        let escaped = parse_pyroblack_markdown(r"\-\-b\-\- __a__");
        assert_eq!(escaped.text, "--b-- a");
        assert_eq!(escaped.entities.len(), 1);
    }

    #[test]
    fn pyroblack_markdown_groups_quotes_and_preserves_utf16_and_crlf() {
        let parsed = parse_pyroblack_markdown(concat!(
            "\u{1f642}\r\n>__one__\r\n>>two\r\n",
            "**>more\r\n>last||\r\n|>literal\r\nend",
        ));
        assert_eq!(parsed.text, "\u{1f642}\r\none\r\n>two\r\nmore\r\nlast\r\n>literal\r\nend");
        assert!(matches!(&parsed.entities[..], [
            types::MessageEntity::MessageEntityItalic(italic),
            types::MessageEntity::MessageEntityBlockquote(normal),
            types::MessageEntity::MessageEntityBlockquote(expanded),
        ] if italic.offset == 4 && italic.length == 3
            && normal.offset == 4 && normal.length == 9 && !normal.collapsed
            && expanded.offset == 15 && expanded.length == 10 && expanded.collapsed));
    }

    #[test]
    fn pyroblack_markdown_quotes_respect_code_and_require_the_expandable_suffix() {
        let parsed = parse_pyroblack_markdown(concat!(
            "```rust\n>not a quote\n**>still code||\n```\n",
            "**>plain\n\n>![now](tg://time?unix=1)\n",
        ));
        assert_eq!(parsed.text, ">not a quote\n**>still code||\n\nplain\n\nnow\n");
        assert!(matches!(&parsed.entities[..], [
            types::MessageEntity::MessageEntityPre(code),
            types::MessageEntity::MessageEntityBlockquote(plain),
            types::MessageEntity::MessageEntityBlockquote(date_label),
        ] if code.language == "rust" && plain.length == 5 && !plain.collapsed
            && date_label.length == 3 && !date_label.collapsed));
    }

    #[test]
    fn markdown_blockquote_syntax_is_opt_in() {
        let parsed = parse_markdown(">quoted\n|>literal");
        assert_eq!(parsed.text, ">quoted\n|>literal");
        assert!(parsed.entities.is_empty());
    }

    #[test]
    fn markdown_special_links_preserve_utf16_spans_and_dates() {
        let input = "\u{1f642}![\u{1f525}](tg://emoji?id=42) ![soon](tg://time?format=wDT&unix=1700000000)";
        for parse in [parse_markdown, parse_pyroblack_markdown] {
            let parsed = parse(input);
            assert_eq!(parsed.text, "\u{1f642}\u{1f525} soon");
            assert!(matches!(&parsed.entities[..], [types::MessageEntity::MessageEntityCustomEmoji(emoji), types::MessageEntity::MessageEntityFormattedDate(date)] if emoji.document_id == 42 && emoji.offset == 2 && emoji.length == 2 && date.offset == 5 && date.length == 4 && date.date == 1_700_000_000 && date.day_of_week && date.long_date && date.long_time));
        }
    }

    #[test]
    fn markdown_special_links_respect_code_and_invalid_attribute_fallback() {
        let parsed = parse_markdown(concat!(
            "`![x](tg://emoji?id=42)` ![bad](tg://emoji?id=0) ",
            "![later](tg://time?unix=1&format=rw) **![now](tg://time?unix=1)** ",
            "[link](tg://emoji?id=42) ![other](https://example.com)",
        ));
        assert_eq!(parsed.text, "![x](tg://emoji?id=42) bad later now link !other");
        assert!(matches!(&parsed.entities[..], [types::MessageEntity::MessageEntityCode(_), types::MessageEntity::MessageEntityBold(_), types::MessageEntity::MessageEntityTextUrl(tg), types::MessageEntity::MessageEntityTextUrl(web)] if tg.url == "tg://emoji?id=42" && web.url == "https://example.com"));
    }

    #[test]
    fn parses_basic_html() {
        let parsed = parse_html("hello <b>bold</b> <a href=\"https://example.com\">link</a>");
        assert_eq!(parsed.text, "hello bold link");
        assert_eq!(parsed.entities.len(), 2);
    }

    #[test]
    fn parses_nested_entities() {
        let parsed = parse_markdown("**bold _inner_**");
        assert_eq!(parsed.text, "bold inner");
        assert_eq!(parsed.entities.len(), 2);
    }

    #[test]
    fn parses_expandable_and_plain_blockquotes_with_utf16_offsets() {
        let parsed = parse_html(
            "🙂<blockquote expandable><b>A&amp;B</b></blockquote><blockquote>cd</blockquote>",
        );
        assert_eq!(parsed.text, "🙂A&Bcd");
        assert_eq!(parsed.entities.len(), 3);
        assert!(matches!(
            &parsed.entities[0],
            types::MessageEntity::MessageEntityBold(value)
                if value.offset == 2 && value.length == 3
        ));
        assert!(matches!(
            &parsed.entities[1],
            types::MessageEntity::MessageEntityBlockquote(value)
                if value.collapsed && value.offset == 2 && value.length == 3
        ));
        assert!(matches!(
            &parsed.entities[2],
            types::MessageEntity::MessageEntityBlockquote(value)
                if !value.collapsed && value.offset == 5 && value.length == 2
        ));
    }

    #[test]
    fn parses_custom_emoji_tag_variants_with_positive_ids() {
        let first_id = 5_368_324_170_671_202_286i64;
        let second_id = 5_368_324_170_671_202_287i64;
        let parsed = parse_html(
            "<tg-emoji emoji-id='5368324170671202286'>🙂</tg-emoji><emoji id=\"5368324170671202287\">🙂</emoji>",
        );
        assert_eq!(parsed.text, "🙂🙂");
        assert_eq!(parsed.entities.len(), 2);
        assert!(matches!(
            &parsed.entities[0],
            types::MessageEntity::MessageEntityCustomEmoji(value)
                if value.document_id == first_id && value.offset == 0 && value.length == 2
        ));
        assert!(matches!(
            &parsed.entities[1],
            types::MessageEntity::MessageEntityCustomEmoji(value)
                if value.document_id == second_id && value.offset == 2 && value.length == 2
        ));

        let invalid = parse_html(
            "<tg-emoji emoji-id='0'>zero</tg-emoji><emoji id='abc'>bad</emoji>",
        );
        assert_eq!(invalid.text, "zerobad");
        assert!(invalid.entities.is_empty());
    }

    #[test]
    fn parses_formatted_date_flags_and_validates_format() {
        let parsed = parse_html("<tg-time unix='1700000000' format='wDT'>soon</tg-time>");
        assert_eq!(parsed.text, "soon");
        assert_eq!(parsed.entities.len(), 1);
        assert!(matches!(
            &parsed.entities[0],
            types::MessageEntity::MessageEntityFormattedDate(value)
                if value.date == 1_700_000_000
                    && value.offset == 0
                    && value.length == 4
                    && !value.relative
                    && value.day_of_week
                    && !value.short_date
                    && value.long_date
                    && !value.short_time
                    && value.long_time
        ));

        let relative_and_empty = parse_html(
            "<tg-time unix='1' format='r'>r</tg-time><tg-time unix='2' format=''>empty</tg-time>",
        );
        assert_eq!(relative_and_empty.text, "rempty");
        assert_eq!(relative_and_empty.entities.len(), 2);
        assert!(matches!(
            &relative_and_empty.entities[0],
            types::MessageEntity::MessageEntityFormattedDate(value)
                if value.relative
                    && !value.day_of_week
                    && !value.short_date
                    && !value.long_date
                    && !value.short_time
                    && !value.long_time
        ));
        assert!(matches!(
            &relative_and_empty.entities[1],
            types::MessageEntity::MessageEntityFormattedDate(value)
                if !value.relative
                    && !value.day_of_week
                    && !value.short_date
                    && !value.long_date
                    && !value.short_time
                    && !value.long_time
        ));

        for format in ["rw", "dw", "td", "dd", "ww"] {
            let input = format!("<tg-time unix='1' format='{format}'>x</tg-time>");
            let invalid = parse_html(&input);
            assert_eq!(invalid.text, "x", "{format}");
            assert!(invalid.entities.is_empty(), "{format}");
        }
        let negative = parse_html("<tg-time unix='-1'>x</tg-time>");
        assert_eq!(negative.text, "x");
        assert!(negative.entities.is_empty());
    }

    #[test]
    fn formatted_dates_overlapping_other_entities_are_dropped() {
        let outer = parse_html("<b><tg-time unix='1'>x</tg-time></b>");
        assert_eq!(outer.text, "x");
        assert_eq!(outer.entities.len(), 1);
        assert!(matches!(
            &outer.entities[0],
            types::MessageEntity::MessageEntityBold(value)
                if value.offset == 0 && value.length == 1
        ));

        let inner = parse_html("<tg-time unix='1'><i>x</i></tg-time>");
        assert_eq!(inner.text, "x");
        assert_eq!(inner.entities.len(), 1);
        assert!(matches!(
            &inner.entities[0],
            types::MessageEntity::MessageEntityItalic(value)
                if value.offset == 0 && value.length == 1
        ));
    }

    #[test]
    fn pre_nested_code_sets_language_without_nested_code_entity() {
        let parsed = parse_html("<pre><code class='language-rust'>A&amp;B</code></pre>");
        assert_eq!(parsed.text, "A&B");
        assert_eq!(parsed.entities.len(), 1);
        assert!(matches!(
            &parsed.entities[0],
            types::MessageEntity::MessageEntityPre(value)
                if value.language == "rust" && value.offset == 0 && value.length == 3
        ));

        let standalone = parse_html("<code>A&amp;B</code>");
        assert_eq!(standalone.text, "A&B");
        assert_eq!(standalone.entities.len(), 1);
        assert!(matches!(
            &standalone.entities[0],
            types::MessageEntity::MessageEntityCode(value)
                if value.offset == 0 && value.length == 3
        ));
    }

    #[test]
    fn html_attributes_support_quotes_spaces_entities_and_tag_close_in_quotes() {
        let parsed = parse_html(
            "<a data-unused = \"x>y\" href = 'https://example.com/?a=1&amp;b=2'>link</a>",
        );
        assert_eq!(parsed.text, "link");
        assert_eq!(parsed.entities.len(), 1);
        assert!(matches!(
            &parsed.entities[0],
            types::MessageEntity::MessageEntityTextUrl(value)
                if value.url == "https://example.com/?a=1&b=2"
                    && value.offset == 0
                    && value.length == 4
        ));

        let spoiler = parse_html("<span class=\"tg-spoiler\">secret</span>");
        assert_eq!(spoiler.text, "secret");
        assert_eq!(spoiler.entities.len(), 1);
        assert!(matches!(
            &spoiler.entities[0],
            types::MessageEntity::MessageEntitySpoiler(value)
                if value.offset == 0 && value.length == 6
        ));

        assert_eq!(html_attribute("href='unterminated", "href"), Some("unterminated"));
    }
}
