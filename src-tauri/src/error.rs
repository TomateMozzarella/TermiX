use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    Command(String),
    #[error("{0}")]
    Validation(String),
    #[error("Storage error: {0}")]
    Storage(#[from] std::io::Error),
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("Session not found: {0}")]
    NotFound(String),
    #[error("State lock is poisoned")]
    LockPoisoned,
}

impl serde::Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let (code, detail) = match self {
            Self::Command(value) | Self::Validation(value)
                if !value.is_empty() && value.bytes().all(|byte|
                    byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_') =>
                (value.as_str(), None),
            Self::Command(message) => ("command_failed", Some(message.as_str())),
            Self::Validation(message) => ("invalid_input", Some(message.as_str())),
            Self::Storage(_) => ("storage_failed", None),
            Self::Serialization(_) => ("serialization_failed", None),
            Self::NotFound(_) => ("session_missing", None),
            Self::LockPoisoned => ("state_unavailable", None),
        };
        let mut state = serializer.serialize_struct("AppError", if detail.is_some() { 2 } else { 1 })?;
        state.serialize_field("code", code)?;
        if let Some(detail) = detail {
            state.serialize_field("detail", detail)?;
        }
        state.end()
    }
}

impl From<String> for AppError {
    fn from(code: String) -> Self {
        Self::Command(code)
    }
}

impl From<&str> for AppError {
    fn from(code: &str) -> Self {
        Self::Command(code.to_owned())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn serializes_codes_and_preserves_legacy_command_messages() {
        let error = super::AppError::from("preferences_save_failed");
        assert_eq!(serde_json::to_value(error).unwrap(), serde_json::json!({"code": "preferences_save_failed"}));
        let error = super::AppError::from("Terminal not found");
        assert_eq!(serde_json::to_value(error).unwrap(), serde_json::json!({"code": "command_failed", "detail": "Terminal not found"}));
    }
}
