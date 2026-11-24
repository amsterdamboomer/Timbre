//! ASS/SSA parser: [Script Info], styles ([V4+ Styles]/[V4 Styles]) and
//! [Events] dialogue lines. Style colors feed `ass_style_colors` (FR-3);
//! the Dialogue `name` field maps directly to a speaker.

use super::{is_bracketed_prefix, new_doc, normalize, slug};
use crate::model::{Cue, SubtitleDocument};
use anyhow::Result;
use std::collections::HashMap;

/// Parse an ASS timestamp `H:MM:SS.cc` (centiseconds) into seconds.
pub fn parse_timestamp(s: &str) -> Option<f64> {
    let s = s.trim();
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let h: f64 = parts[0].parse().ok()?;
    let m: f64 = parts[1].parse().ok()?;
    let sec: f64 = parts[2].parse().ok()?;
    if !(0.0..60.0).contains(&m) || !(0.0..60.0).contains(&sec) {
        return None;
    }
    Some(h * 3600.0 + m * 60.0 + sec)
}

/// Convert an ASS colour `&HAABBGGRR&` (or decimal) to RGB. ASS alpha is
/// inverted (00 = opaque); fully transparent colors return None.
pub fn parse_ass_color(s: &str) -> Option<[u8; 3]> {
    let s = s.trim().trim_matches('&');
    let hex = if let Some(h) = s.strip_prefix('H').or_else(|| s.strip_prefix('h')) {
        h.to_string()
    } else if s.chars().all(|c| c.is_ascii_digit()) && !s.is_empty() {
        // Decimal form (rare): convert to 8-hex.
        let v: u32 = s.parse().ok()?;
        format!("{v:08X}")
    } else {
        s.to_string()
    };
    if hex.len() != 8 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let b = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let g = u8::from_str_radix(&hex[4..6], 16).ok()?;
    let r = u8::from_str_radix(&hex[6..8], 16).ok()?;
    let alpha = u8::from_str_radix(&hex[0..2], 16).ok()?;
    if alpha == 0xFF {
        return None; // fully transparent — treat as absent
    }
    Some([r, g, b])
}

/// Strip ASS override tags `{…}` and normalize `\N`/`\n` to newlines.
fn clean_ass_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_braces = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => in_braces = true,
            '}' => in_braces = false,
            '\\' if !in_braces => match chars.peek() {
                Some('N') | Some('n') => {
                    chars.next();
                    out.push('\n');
                }
                Some('h') => {
                    chars.next();
                    out.push(' ');
                }
                _ => out.push('\\'),
            },
            _ if !in_braces => out.push(c),
            _ => {}
        }
    }
    out
}

/// Parse ASS/SSA text into a document.
pub fn parse(raw: &str) -> Result<SubtitleDocument> {
    let text = normalize(raw);
    let mut doc = new_doc();
    let mut section = String::new();
    let mut style_format: Vec<String> = Vec::new();
    let mut event_format: Vec<String> = Vec::new();
    let mut style_colors: HashMap<String, [u8; 3]> = HashMap::new();

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_ascii_lowercase();
            continue;
        }
        let Some((key_raw, value)) = line.split_once(':') else {
            continue;
        };
        let key = key_raw.trim().to_ascii_lowercase();
        let value = value.trim();

        match section.as_str() {
            "v4+ styles" | "v4 styles" | "v4++ styles" => {
                if key == "format" {
                    style_format = value.split(',').map(|f| f.trim().to_lowercase()).collect();
                } else if key == "style" {
                    parse_style_line(value, &style_format, &mut style_colors);
                }
            }
            "events" => {
                if key == "format" {
                    event_format = value.split(',').map(|f| f.trim().to_lowercase()).collect();
                } else if key == "dialogue" {
                    if let Some(cue) =
                        parse_dialogue_line(value, &event_format, &style_colors, &mut doc)
                    {
                        doc.cues.push(cue);
                    }
                }
            }
            _ => {}
        }
    }
    doc.ass_style_colors = style_colors;
    Ok(doc)
}

fn parse_style_line(value: &str, format: &[String], colors: &mut HashMap<String, [u8; 3]>) {
    if format.is_empty() {
        return; // format line must precede styles
    }
    let fields: Vec<&str> = value.split(',').collect();
    let get = |name: &str| -> Option<&str> {
        format
            .iter()
            .position(|f| f == name)
            .and_then(|i| fields.get(i).copied())
    };
    if let (Some(name), Some(color)) = (get("name"), get("primarycolour").and_then(parse_ass_color))
    {
        colors.insert(name.trim().to_string(), color);
    }
}

fn parse_dialogue_line(
    value: &str,
    format: &[String],
    style_colors: &HashMap<String, [u8; 3]>,
    doc: &mut SubtitleDocument,
) -> Option<Cue> {
    if format.is_empty() {
        return None;
    }
    // The text field may contain commas — split only as many fields as the
    // format defines, the rest belongs to the text.
    let field_count = format.len();
    let fields: Vec<&str> = value.splitn(field_count, ',').collect();
    if fields.len() < field_count {
        return None;
    }
    let get = |name: &str| -> Option<String> {
        format
            .iter()
            .position(|f| f == name)
            .and_then(|i| fields.get(i).map(|f| f.trim().to_string()))
    };
    let start = parse_timestamp(get("start").as_deref()?)?;
    let end = parse_timestamp(get("end").as_deref()?)?;
    let text_field_idx = format.iter().position(|f| f == "text")?;
    let text_raw = fields[text_field_idx].to_string();
    let style = get("style").unwrap_or_default();
    let actor_name = get("name").unwrap_or_default();

    let body = clean_ass_text(&text_raw).trim().to_string();
    if body.is_empty() {
        return None;
    }

    // Speaker resolution: actor `name` field wins; then a `[Name]:` prefix in
    // the text; then the style name if it maps to a known speaker style.
    let mut cue = Cue::new(start, end, body.clone());
    if !actor_name.is_empty() {
        cue.speaker_id = Some(format!("spk_{}", slug(&actor_name)));
        cue.speaker_name = Some(actor_name);
    } else if let Some(split) = crate::speaker::split_prefix(&body) {
        cue.text = split.rest;
        cue.speaker_id = Some(format!("spk_{}", slug(&split.name)));
        cue.speaker_name = Some(split.name);
        if is_bracketed_prefix(&body) {
            doc.loaded_bracketed = Some(true);
        }
    } else if style_colors.contains_key(&style) {
        cue.speaker_id = Some(format!("spk_{}", slug(&style)));
        cue.speaker_name = Some(style);
    }
    // Import style colors for resolved speakers (registry rebuild picks these up).
    if let Some(name) = &cue.speaker_name {
        if let Some(color) = style_colors.get(name) {
            doc.ass_style_colors.insert(name.clone(), *color);
        }
    }
    Some(cue)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "[Script Info]\nScriptType: v4.00+\nPlayResX: 640\nPlayResY: 360\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, Bold, Outline, Alignment, MarginL, MarginR, MarginV\nStyle: Jan,Arial,20,&H00FFFF7F,0,1,2,10,10,20\nStyle: Default,Arial,20,&H00FFFFFF,0,1,2,10,10,20\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.50,Jan,,0,0,0,,Hello {\\i1}there{\\i0}, friends\nDialogue: 0,0:00:03.00,0:00:04.00,Default,Rob,0,0,0,,Second line\nDialogue: 0,0:00:05.00,0:00:06.00,Default,,0,0,0,,[Jan]: Bracketed speaker\n";

    #[test]
    fn parses_styles_events_and_speakers() {
        let doc = parse(SAMPLE).unwrap();
        assert_eq!(doc.cues.len(), 3);
        // Actor field.
        assert_eq!(doc.cues[1].speaker_name.as_deref(), Some("Rob"));
        // Bracketed prefix fallback.
        assert_eq!(doc.cues[2].speaker_name.as_deref(), Some("Jan"));
        assert_eq!(doc.cues[2].text, "Bracketed speaker");
        // Style-based speaker with color.
        assert_eq!(doc.cues[0].speaker_name.as_deref(), Some("Jan"));
        // &H00FFFF7F = BGR FF7F → R=0x7F, G=0xFF, B=0xFF.
        assert_eq!(doc.ass_style_colors.get("Jan"), Some(&[0x7F, 0xFF, 0xFF]));
        // Override tags stripped, text after comma intact.
        assert_eq!(doc.cues[0].text, "Hello there, friends");
    }

    #[test]
    fn timestamps_and_colors() {
        assert_eq!(parse_timestamp("0:01:02.50"), Some(62.5));
        assert_eq!(parse_timestamp("1:00:00.00"), Some(3600.0));
        assert_eq!(parse_timestamp("0:60:00.00"), None);
        assert_eq!(parse_ass_color("&H0000FF00&"), Some([0x00, 0xFF, 0x00]));
        assert_eq!(parse_ass_color("&HFF000000&"), None); // transparent
        assert_eq!(parse_ass_color("255"), Some([0xFF, 0x00, 0x00])); // decimal
    }

    #[test]
    fn newline_and_hardspace_escapes() {
        assert_eq!(clean_ass_text("a\\Nb\\hc"), "a\nb c");
        assert_eq!(clean_ass_text("{\\pos(1,2)}x"), "x");
    }
}
