#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MenuId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MenuItemId(pub u64);

/// How a shared menu label renders its access-key marker (FS-312).
///
/// The portable convention is the Win32-native spelling: a `&` before the
/// mnemonic character, for example `"&File"` or `"New &Folder"`. `&&`
/// escapes a literal ampersand. Backends translate the marker to their
/// toolkit's spelling before creating the native menu item:
///
/// - Win32 supports the marker as written ([`AccessKeyStyle::Ampersand`])
///   and Windows underlines the key and opens the menu with `Alt`.
/// - GTK underlines the character after `_`, so the marker is rewritten
///   ([`AccessKeyStyle::Underscore`]).
/// - macOS menus carry no mnemonic underlines; the marker is stripped so a
///   stray `&` never reaches the title ([`AccessKeyStyle::Plain`]).
///
/// A label without a marker passes through every style unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccessKeyStyle {
    /// Keep the `&` marker as written (Win32 menus).
    Ampersand,
    /// Rewrite `&X` to `_X` (GTK menus).
    Underscore,
    /// Strip the marker (macOS menus).
    Plain,
}

/// Translates a shared menu label's access-key marker to a lane style.
///
/// See [`AccessKeyStyle`] for the convention. The translation is
/// deliberately total: labels without a marker are returned unchanged, `&&`
/// always renders a literal `&`, and a trailing `&` stays as written.
pub fn translate_access_keys(label: &str, style: AccessKeyStyle) -> String {
    let marker = match style {
        AccessKeyStyle::Ampersand => return label.to_owned(),
        AccessKeyStyle::Underscore => Some('_'),
        AccessKeyStyle::Plain => None,
    };

    let mut out = String::with_capacity(label.len());
    let mut chars = label.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '&' {
            out.push(ch);
            continue;
        }
        match chars.peek() {
            Some('&') => {
                // `&&` is the escape for a literal ampersand.
                out.push('&');
                chars.next();
            }
            Some(next) => {
                if let Some(marker) = marker {
                    out.push(marker);
                }
                let next = *next;
                chars.next();
                out.push(next);
            }
            None => out.push('&'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{translate_access_keys, AccessKeyStyle};

    #[test]
    fn access_key_markers_translate_per_lane_style() {
        assert_eq!(
            translate_access_keys("&File", AccessKeyStyle::Ampersand),
            "&File"
        );
        assert_eq!(
            translate_access_keys("&File", AccessKeyStyle::Underscore),
            "_File"
        );
        assert_eq!(
            translate_access_keys("&File", AccessKeyStyle::Plain),
            "File"
        );
        assert_eq!(
            translate_access_keys("New &Folder", AccessKeyStyle::Underscore),
            "New _Folder"
        );
        assert_eq!(
            translate_access_keys("New &Folder", AccessKeyStyle::Plain),
            "New Folder"
        );
    }

    #[test]
    fn access_key_translation_handles_escapes_and_plain_labels() {
        // `&&` stays a literal ampersand in every style.
        assert_eq!(
            translate_access_keys("Find && Replace", AccessKeyStyle::Underscore),
            "Find & Replace"
        );
        assert_eq!(
            translate_access_keys("Find && Replace", AccessKeyStyle::Plain),
            "Find & Replace"
        );
        // Labels without markers pass through untouched.
        assert_eq!(
            translate_access_keys("Refresh", AccessKeyStyle::Underscore),
            "Refresh"
        );
        assert_eq!(
            translate_access_keys("Refresh", AccessKeyStyle::Ampersand),
            "Refresh"
        );
        // A trailing marker cannot reference a character; keep it literal.
        assert_eq!(
            translate_access_keys("Odd &", AccessKeyStyle::Underscore),
            "Odd &"
        );
    }
}
