#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Error = 1,
    Warn = 2,
    Info = 3,
    Debug = 4,
    Trace = 5,
}

pub fn default_level() -> LogLevel {
    if cfg!(debug_assertions) {
        LogLevel::Debug
    } else {
        LogLevel::Info
    }
}

/// Redacts sensitive tokens, passwords, and Windows user profile paths before logging.
pub fn redact(input: &str) -> String {
    let mut out = input.to_string();
    for marker in [
        "access_token=",
        "refresh_token=",
        "password=",
        "Bearer ",
        "X-Bram-Migration-Token:",
    ] {
        while let Some(pos) = out.find(marker) {
            let start = pos + marker.len();
            let end = out[start..]
                .find(|c: char| c.is_whitespace() || c == '&' || c == '"' || c == '\'')
                .map(|i| start + i)
                .unwrap_or(out.len());
            if &out[start..end] == "[REDACTED]" {
                break;
            }
            out.replace_range(start..end, "[REDACTED]");
        }
    }
    if let Ok(profile) = std::env::var("USERPROFILE")
        && !profile.is_empty()
    {
        out = out.replace(&profile, "%USERPROFILE%");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_masks_bearer_and_tokens() {
        let s = "auth Bearer eyJabc.def.ghi&access_token=secret123 ok";
        let r = redact(s);
        assert!(!r.contains("eyJabc"));
        assert!(!r.contains("secret123"));
        assert!(r.contains("[REDACTED]"));
    }
}
