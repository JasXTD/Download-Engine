use std::{borrow::Cow, path::Path};

// Windows measures a name in UTF-16 units. Most Unix filesystems also enforce
// a 255-byte component limit in their native encoding.
const BYTE_LIMIT: usize = if cfg!(unix) { 255 } else { usize::MAX };

pub fn safe_filename(value: &str) -> String {
    sanitize(value, BYTE_LIMIT)
}

// A previously saved discovery may contain a safe title from an older version.
// Its actual destination is shortened again when it is published.
pub(crate) fn is_safe_filename_hint(value: &str) -> bool {
    sanitize(value, usize::MAX) == value
}

fn sanitize(value: &str, bytes: usize) -> String {
    // Bound the allocation even when a caller supplies a very long name. Control
    // characters become underscores, including tabs and newlines at an edge.
    let space = |c: char| c.is_whitespace() && !c.is_control();
    let name = value
        .trim_start_matches(space)
        .trim_end_matches(|c| c == '.' || space(c));
    let mut result: String = shorten_filename(name, 160, bytes)
        .chars()
        .map(|c| {
            if c.is_control()
                || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
                || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    result.truncate(result.trim_end_matches(|c| c == '.' || space(c)).len());
    if result.is_empty() {
        return "download".into();
    }
    let stem = result
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let device_number = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"));
    if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str())
        || device_number.is_some_and(|n| n.chars().count() == 1 && "123456789¹²³".contains(n))
    {
        return format!(
            "_{}",
            shorten_filename(&result, 159, bytes - 1).trim_end_matches(|c| c == '.' || space(c))
        );
    }
    result
}

fn shorten_filename(name: &str, limit: usize, bytes: usize) -> Cow<'_, str> {
    if name.len() <= limit.min(bytes) {
        return name.into();
    }
    fn prefix(text: &str, mut units: usize, mut bytes: usize) -> &str {
        for (index, ch) in text.char_indices() {
            if ch.len_utf16() > units || ch.len_utf8() > bytes {
                return &text[..index];
            }
            units -= ch.len_utf16();
            bytes -= ch.len_utf8();
        }
        text
    }
    let short = prefix(name, limit, bytes);
    if short.len() == name.len() {
        return name.into();
    }
    if let Some((stem, extension)) = name.rsplit_once('.')
        && let Some(first) = stem.chars().next()
    {
        let extension = prefix(
            extension,
            limit - 1 - first.len_utf16(),
            bytes - 1 - first.len_utf8(),
        );
        let stem = prefix(
            stem,
            limit - 1 - extension.encode_utf16().count(),
            bytes - 1 - extension.len(),
        );
        return format!("{stem}.{extension}").into();
    }
    short.into()
}

pub(crate) fn destination_filename(name: &str, index: usize) -> Cow<'_, str> {
    numbered_name(name, index, BYTE_LIMIT)
}

fn numbered_name(name: &str, index: usize, bytes: usize) -> Cow<'_, str> {
    if index == 0 {
        return shorten_filename(name, usize::MAX, bytes);
    }
    let suffix = format!(" ({index})");
    let short = shorten_filename(name, usize::MAX, bytes - suffix.len());
    let path = Path::new(short.as_ref());
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    match path.extension().and_then(|s| s.to_str()) {
        Some(extension) => format!("{stem}{suffix}.{extension}").into(),
        None => format!("{stem}{suffix}").into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_names_fit_the_byte_limit_with_their_extension_and_actual_collision_suffix() {
        let original = format!("{}.mp4", "界".repeat(83));
        assert_eq!(numbered_name(&original, 0, 255), original);
        for index in [1, 99, 9999] {
            let numbered = numbered_name(&original, index, 255);
            assert!(numbered.len() <= 255 && numbered.ends_with(&format!(" ({index}).mp4")));
        }
        let legacy = format!("{}.mp4", "界".repeat(100));
        assert!(is_safe_filename_hint(&legacy));
        assert!(!is_safe_filename_hint("../video.mp4"));
        assert_eq!(sanitize(&legacy, 255), original);
        assert_eq!(numbered_name(&legacy, 0, 255), original);
        let long_extension = format!("界.{}", "🎵".repeat(100));
        let numbered = numbered_name(&long_extension, 1, 255);
        assert!(numbered.len() <= 255 && numbered.starts_with("界 (1).🎵"));
    }
}
