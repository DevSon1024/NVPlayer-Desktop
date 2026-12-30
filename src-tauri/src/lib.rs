pub mod app;
pub mod db;
pub mod errors;
pub mod library;
pub mod metadata;
pub mod player;
pub mod services;
pub mod ui_bridge;
pub mod windows;

#[cfg(test)]
mod tests {
    use super::errors::AppError;

    #[test]
    fn app_error_serializes_without_panicking() {
        let err = AppError::InvalidInput("bad argument".to_string());
        let value = serde_json::to_value(&err).expect("error should serialize cleanly");
        assert_eq!(value["code"], "InvalidInput");
        assert_eq!(value["message"], "bad argument");
    }
}
