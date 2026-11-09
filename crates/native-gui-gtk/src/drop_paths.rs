//! Backend-free URI conversion for GTK's text/uri-list drop bridge.

pub(crate) fn file_drop_path(entry: &str) -> Option<String> {
    let Some(uri) = entry.strip_prefix("file://") else {
        // Raw native paths are not URI encoded (a literal %20 must survive).
        return Some(entry.to_owned());
    };
    let path = if uri.starts_with('/') {
        uri
    } else {
        uri.strip_prefix("localhost")
            .filter(|p| p.starts_with('/'))?
    };
    let mut bytes = Vec::with_capacity(path.len());
    let input = path.as_bytes();
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'%' && i + 2 < input.len() {
            if let Some(value) = std::str::from_utf8(&input[i + 1..i + 3])
                .ok()
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
            {
                bytes.push(value);
                i += 3;
                continue;
            }
        }
        bytes.push(input[i]);
        i += 1;
    }
    let decoded = String::from_utf8(bytes).ok()?;
    let bytes = decoded.as_bytes();
    let windows_drive = bytes.len() >= 4
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
        && bytes[3] == b'/';
    Some(if windows_drive {
        decoded[1..].to_owned()
    } else {
        decoded
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gtk_files_dropped_contains_decoded_native_paths() {
        for (uri, expected) in [
            ("file:///tmp/a%20b.txt", "/tmp/a b.txt"),
            ("file://localhost/tmp/%C3%A9.txt", "/tmp/é.txt"),
            ("file:///C:/a%20b.txt", "C:/a b.txt"),
            ("/tmp/a%20b.txt", "/tmp/a%20b.txt"),
            ("file:///tmp/a%2520b.txt", "/tmp/a%20b.txt"),
        ] {
            assert_eq!(file_drop_path(uri).as_deref(), Some(expected));
        }
        assert_eq!(file_drop_path("file://remote/tmp/a"), None);
    }
}
