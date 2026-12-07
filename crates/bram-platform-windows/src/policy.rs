use bram_core::CoreError;

pub fn validate_external_url(url: &str) -> Result<(), CoreError> {
    let trimmed = url.trim();
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        return Ok(());
    }
    Err(CoreError::InvalidInput(
        "Only http:// and https:// external URLs are allowed",
    ))
}

pub fn validate_invite_deep_link(link: &str) -> Result<String, CoreError> {
    let Some(rest) = link.trim().strip_prefix("bram://invite/") else {
        return Err(CoreError::InvalidInput(
            "Deep link must start with bram://invite/",
        ));
    };
    let code = rest.trim_matches('/');
    if code.is_empty()
        || code.len() > 64
        || !code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(CoreError::InvalidInput("Invalid invite code"));
    }
    Ok(code.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_url_and_invite_deep_link_policy() {
        assert!(validate_external_url("https://bram.app").is_ok());
        assert!(validate_external_url("javascript:alert(1)").is_err());
        assert!(validate_external_url("file:///C:/Windows/System32/cmd.exe").is_err());

        assert_eq!(
            validate_invite_deep_link("bram://invite/ABC-123").unwrap(),
            "ABC-123"
        );
        assert!(validate_invite_deep_link("bram://other/ABC").is_err());
        assert!(validate_invite_deep_link("bram://invite/../evil").is_err());
    }
}
