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
        serializer.serialize_str(&self.to_string())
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
    fn command_codes_keep_the_existing_ipc_representation() {
        let error = super::AppError::from("preferences_save_failed");
        assert_eq!(serde_json::to_string(&error).unwrap(), "\"preferences_save_failed\"");
    }
}
