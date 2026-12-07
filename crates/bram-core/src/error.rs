use serde::Serialize;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCategory {
    InvalidInput,
    Conflict,
    Filesystem,
    Platform,
    Network,
    Auth,
    Crypto,
    Internal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    InvalidInput(&'static str),
    Conflict(&'static str),
    Filesystem(&'static str),
    Platform(&'static str),
    Network(String),
    Auth(String),
    Crypto(&'static str),
    Internal(&'static str),
}

impl CoreError {
    pub fn category(&self) -> ErrorCategory {
        match self {
            Self::InvalidInput(_) => ErrorCategory::InvalidInput,
            Self::Conflict(_) => ErrorCategory::Conflict,
            Self::Filesystem(_) => ErrorCategory::Filesystem,
            Self::Platform(_) => ErrorCategory::Platform,
            Self::Network(_) => ErrorCategory::Network,
            Self::Auth(_) => ErrorCategory::Auth,
            Self::Crypto(_) => ErrorCategory::Crypto,
            Self::Internal(_) => ErrorCategory::Internal,
        }
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(m)
            | Self::Conflict(m)
            | Self::Filesystem(m)
            | Self::Platform(m)
            | Self::Crypto(m)
            | Self::Internal(m) => f.write_str(m),
            Self::Network(m) | Self::Auth(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for CoreError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_categories_map_correctly() {
        assert_eq!(
            CoreError::InvalidInput("bad").category(),
            ErrorCategory::InvalidInput
        );
        assert_eq!(CoreError::Crypto("sig").category(), ErrorCategory::Crypto);
        assert_eq!(CoreError::Network("timeout".into()).to_string(), "timeout");
    }
}
