use std::io::{self, BufRead};

fn validate_synthetic_request(line: &str) -> io::Result<()> {
    let request: serde_json::Value = serde_json::from_str(line)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    if request.get("synthetic") != Some(&serde_json::Value::Bool(true)) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "native task adapter is not implemented; explicit synthetic=true is required",
        ));
    }
    Ok(())
}

pub fn require_synthetic_request() -> io::Result<()> {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    validate_synthetic_request(&line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_synthetic_requests_are_admitted() {
        for request in ["{}", r#"{"synthetic":false}"#, r#"{"synthetic":1}"#, "[]"] {
            assert_eq!(
                validate_synthetic_request(request).unwrap_err().kind(),
                io::ErrorKind::Unsupported
            );
        }
        assert!(validate_synthetic_request(r#"{"synthetic":true}"#).is_ok());
    }

    #[test]
    fn missing_and_malformed_requests_fail_instead_of_emitting_markers() {
        for request in ["", "not-json"] {
            assert_eq!(
                validate_synthetic_request(request).unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
        }
    }
}
