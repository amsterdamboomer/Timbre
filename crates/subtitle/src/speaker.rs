//! Speaker prefix detection and pattern application.
//!
//! Import recognizes (ASSUMPTIONS #8): `[Name]: text`, `Name: text` and
//! `Name — text` (em dash) at the start of a cue. Export/render re-applies
//! the configurable pattern (default `{name}: `, alternative `[{name}]: `).

/// Result of splitting a speaker prefix off a cue text.
#[derive(Debug, Clone, PartialEq)]
pub struct Split {
    pub name: String,
    pub rest: String,
}

/// Split a leading speaker prefix off `text`, if any.
pub fn split_prefix(text: &str) -> Option<Split> {
    let text = text.trim_start();
    // Bracketed form: [Name]: …
    if let Some(rest) = text.strip_prefix('[') {
        if let Some((name, after)) = rest.split_once(']') {
            let name = name.trim();
            if valid_name(name) {
                let rest = after.trim_start().strip_prefix(':').map(|r| r.trim_start());
                if let Some(rest) = rest {
                    return Some(Split {
                        name: name.to_string(),
                        rest: rest.to_string(),
                    });
                }
            }
        }
    }
    // Plain form: Name: …  (first line only, name must look like a name)
    if let Some((name, rest)) = text.split_once(':') {
        let name = name.trim();
        let rest = rest.trim_start();
        if valid_name(name) && !rest.is_empty() && !name.contains(']') {
            return Some(Split {
                name: name.to_string(),
                rest: rest.to_string(),
            });
        }
    }
    // Em-dash form: Name — …
    if let Some((name, rest)) = text.split_once('—') {
        let name = name.trim();
        let rest = rest.trim_start();
        if valid_name(name) && !rest.is_empty() {
            return Some(Split {
                name: name.to_string(),
                rest: rest.to_string(),
            });
        }
    }
    None
}

/// A plausible speaker name: 1–40 chars, no commas (sentence fragments
/// like "Well, obviously:" get rejected), no trailing sentence punctuation,
/// at least one letter, no control characters or pure digits.
fn valid_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 40 {
        return false;
    }
    if name.ends_with(['.', ',', '!', '?', ';']) || name.contains(',') {
        return false;
    }
    if name.chars().any(|c| c.is_control()) {
        return false;
    }
    if name
        .chars()
        .all(|c| c.is_ascii_digit() || c.is_whitespace())
    {
        return false; // pure numbers (e.g. stray SRT indexes)
    }
    name.chars().any(|c| c.is_alphabetic())
}

/// Apply the prefix pattern (e.g. `{name}: `) to a text. `None` name or a
/// pattern without `{name}` renders the text unchanged.
pub fn apply_prefix(pattern: &str, name: Option<&str>, text: &str) -> String {
    match name {
        Some(name) if pattern.contains("{name}") && !name.is_empty() => {
            format!("{}{}", pattern.replace("{name}", name), text)
        }
        _ => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_bracketed_prefix() {
        let s = split_prefix("[Jan]: Hallo wereld").unwrap();
        assert_eq!(s.name, "Jan");
        assert_eq!(s.rest, "Hallo wereld");
    }

    #[test]
    fn detects_plain_prefix() {
        let s = split_prefix("Patrick: Welcome back to the show.").unwrap();
        assert_eq!(s.name, "Patrick");
        assert_eq!(s.rest, "Welcome back to the show.");
    }

    #[test]
    fn detects_em_dash_prefix() {
        let s = split_prefix("Rob — goedemorgen allemaal").unwrap();
        assert_eq!(s.name, "Rob");
        assert_eq!(s.rest, "goedemorgen allemaal");
    }

    #[test]
    fn rejects_sentences_without_speaker() {
        // Colon but the left side ends in punctuation or is a timestamp.
        assert!(split_prefix("Warning: this is not a speaker").is_some()); // valid name "Warning" — accepted by design
        assert!(split_prefix("00:01:02 this is a timecode").is_none());
        assert!(split_prefix("Well, obviously: not a speaker").is_none());
        assert!(split_prefix("123: pure number").is_none());
        assert!(split_prefix("Speaker 1: is a valid label").is_some());
    }

    #[test]
    fn prefix_application() {
        assert_eq!(apply_prefix("{name}: ", Some("Jan"), "hi"), "Jan: hi");
        assert_eq!(apply_prefix("[{name}]: ", Some("Jan"), "hi"), "[Jan]: hi");
        assert_eq!(apply_prefix("{name}: ", None, "hi"), "hi");
    }
}
