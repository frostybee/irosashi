/// Shiki's fallback editor colors for a theme with no usable default foreground or
/// background, chosen by the theme's `type`; anything but `light` counts as dark.
pub fn fallback_foreground(light: bool) -> &'static str {
    if light { "#333333" } else { "#bbbbbb" }
}

pub fn fallback_background(light: bool) -> &'static str {
    if light { "#fffffe" } else { "#1e1e1e" }
}

pub fn is_valid_color(value: &str) -> bool {
    let Some(hex) = value.trim().strip_prefix('#') else {
        return false;
    };
    matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validity() {
        assert!(is_valid_color("#abc"));
        assert!(is_valid_color("#ABCD"));
        assert!(is_valid_color(" #aabbcc "));
        assert!(is_valid_color("#aabbccdd"));
        assert!(!is_valid_color("aabbcc"));
        assert!(!is_valid_color("#aabbc"));
        assert!(!is_valid_color("#gggggg"));
        assert!(!is_valid_color(""));
    }

    #[test]
    fn fallbacks_follow_shiki() {
        assert_eq!(fallback_foreground(true), "#333333");
        assert_eq!(fallback_foreground(false), "#bbbbbb");
        assert_eq!(fallback_background(true), "#fffffe");
        assert_eq!(fallback_background(false), "#1e1e1e");
    }
}
