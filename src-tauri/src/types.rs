use serde::{Deserialize, Serialize};
pub type Result<T = ()> = std::result::Result<T, AppError>;

#[derive(Clone, Debug, Serialize)]
pub struct AppError {
    pub code: &'static str,
    pub message: &'static str,
    #[serde(skip)]
    pub retry: Option<chrono::DateTime<chrono::Utc>>,
}
pub fn err(code: &'static str) -> AppError {
    AppError {
        code,
        message: "",
        retry: None,
    }
}
pub fn storage<T>(_: T) -> AppError {
    err("storage")
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Choice,
    Blank,
    TrueFalse,
    Matching,
    Open,
    None,
}
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Api {
    Gemini,
    Openai,
}
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Tr,
    En,
}
#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    System,
    Light,
    Dark,
}
#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Fast,
    Balanced,
    Deep,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub language: Language,
    pub theme: Theme,
    pub hotkey: String,
    pub effort: Effort,
    pub answer_only: bool,
    #[serde(default)]
    pub provider_mode: UseMode,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::Tr,
            theme: Theme::System,
            hotkey: "Ctrl+Shift+Q".into(),
            effort: Effort::Balanced,
            answer_only: false,
            provider_mode: UseMode::Fixed,
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInput {
    pub id: Option<String>,
    pub kind: Api,
    pub name: String,
    pub base_url: String,
    pub model: String,
    pub enabled: bool,
    #[serde(default)]
    pub key_mode: UseMode,
}
impl ProviderInput {
    pub fn id(&self) -> Result<&str> {
        self.id.as_deref().ok_or(err("not_found"))
    }
}
#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum UseMode {
    #[default]
    Fixed,
    Rotate,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderKey {
    pub id: String,
    pub name: String,
    pub hint: String,
    pub enabled: bool,
    #[serde(skip_deserializing)]
    pub status: KeyStatus,
    #[serde(skip_deserializing)]
    pub retry_at: Option<String>,
}
#[derive(Clone, Default, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyStatus {
    #[default]
    Ready,
    Limited,
    Invalid,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    #[serde(flatten)]
    pub input: ProviderInput,
    pub keys: Vec<ProviderKey>,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Answer {
    pub label: Option<String>,
    pub choice: Option<String>,
    pub text: String,
}
#[derive(Clone, Default, Serialize, Deserialize, Debug)]
pub struct Solution {
    pub kind: Option<Kind>,
    pub answers: Vec<Answer>,
    pub title: String,
    pub subject: String,
    #[serde(default)]
    pub explanation: String,
}
#[derive(Clone, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SolveState {
    pub id: String,
    pub phase: &'static str,
    #[serde(flatten)]
    pub solution: Solution,
    pub provider_name: String,
    pub model: String,
    pub answer_only: bool,
    pub error: Option<AppError>,
    pub history_id: Option<String>,
}

pub const GEMINI: &str = "https://generativelanguage.googleapis.com/v1beta";
pub const MODEL: &str = "gemini-helium";
pub fn uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}
impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code)
    }
}
impl std::error::Error for AppError {}
