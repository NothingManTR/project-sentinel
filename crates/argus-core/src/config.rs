use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StationConfig {
    pub callsign: String,
    pub name: String,
    pub default_lat: f64,
    pub default_lon: f64,
    pub auto_ip_location: bool,
}

impl Default for StationConfig {
    fn default() -> Self {
        Self {
            callsign: "ARGUS-STATION".to_string(),
            name: "Istanbul Tactical OSINT Node".to_string(),
            default_lat: 41.0082,
            default_lon: 28.9784,
            auto_ip_location: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ApiKeysConfig {
    pub shodan_key: Option<String>,
    pub aisstream_key: Option<String>,
    pub nasa_firms_key: Option<String>,
    pub gemini_key: Option<String>,
    pub gemini_model: Option<String>,
    pub ollama_url: Option<String>,
    pub ollama_model: Option<String>,
    pub openweather_key: Option<String>,
    pub flightaware_key: Option<String>,
    pub local_adsb_url: Option<String>,
    /// Optional free FRED API key for macro yield curve & HY credit spread
    pub fred_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AcledConfig {
    pub email: Option<String>,
    pub password: Option<String>,
    pub token_url: Option<String>,
    pub api_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioConfig {
    pub enabled: bool,
    pub volume: f32,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            volume: 0.5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationsConfig {
    pub desktop_enabled: bool,
    pub webhook_url: Option<String>,
    pub cooldown_secs: u64,
    /// Sentinel v3: Optional Discord rich-embed webhook URL
    pub discord_webhook_url: Option<String>,
    /// Sentinel v3: Optional 2-way Telegram Ops Bot token (@BotFather)
    pub telegram_bot_token: Option<String>,
    /// Sentinel v3: Authorized Telegram chat_id (whitelist gate for inbound commands!)
    pub telegram_chat_id: Option<String>,
}

impl Default for NotificationsConfig {
    fn default() -> Self {
        Self {
            desktop_enabled: true,
            webhook_url: None,
            cooldown_secs: 300,
            discord_webhook_url: None,
            telegram_bot_token: None,
            telegram_chat_id: None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LlmConfig {
    /// "gemini" | "ollama" | "openai" | "anthropic" | "openrouter" | "groq" | "deepseek" | "mistral"
    pub provider: Option<String>,
    pub api_key: Option<String>,
    pub model: Option<String>,
    pub base_url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OsintConfig {
    /// Custom keyless public Telegram channels (without @); defaults used if empty
    pub telegram_channels: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    /// Interface language: "en" or "tr" (can also be overridden via `--lang` or `ARGUS_LANG`)
    pub language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfig {
    #[serde(default)]
    pub station: StationConfig,
    #[serde(default)]
    pub api_keys: ApiKeysConfig,
    #[serde(default)]
    pub acled: AcledConfig,
    #[serde(default)]
    pub audio: AudioConfig,
    #[serde(default)]
    pub notifications: NotificationsConfig,
    #[serde(default)]
    pub llm: LlmConfig,
    #[serde(default)]
    pub osint: OsintConfig,
    #[serde(default)]
    pub ui: UiConfig,
}

pub type ArgusConfig = AppConfig;

fn sanitize_opt_string(slot: &mut Option<String>) {
    if let Some(raw) = slot.take() {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            *slot = Some(trimmed.to_string());
        }
    }
}

impl AppConfig {
    pub fn load_from_file<P: AsRef<Path>>(path: P) -> anyhow::Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let mut config: AppConfig = toml::from_str(&content)?;
        config.apply_env_overrides();
        config.sanitize();
        Ok(config)
    }

    pub fn load_or_default() -> Self {
        if let Ok(cfg) = Self::load_from_file("config.toml") {
            return cfg;
        }
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            let trimmed = xdg.trim();
            if !trimmed.is_empty() {
                let xdg_cfg = PathBuf::from(trimmed)
                    .join("argus-osint")
                    .join("config.toml");
                if let Ok(cfg) = Self::load_from_file(xdg_cfg) {
                    return cfg;
                }
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            let trimmed = home.trim();
            if !trimmed.is_empty() {
                let home_cfg = PathBuf::from(trimmed)
                    .join(".config")
                    .join("argus-osint")
                    .join("config.toml");
                if let Ok(cfg) = Self::load_from_file(home_cfg) {
                    return cfg;
                }
            }
        }
        let mut cfg = Self::default();
        cfg.apply_env_overrides();
        cfg.sanitize();
        cfg
    }

    pub fn default_save_path() -> PathBuf {
        let local = PathBuf::from("config.toml");
        if local.exists() {
            return local;
        }
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            let trimmed = xdg.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed)
                    .join("argus-osint")
                    .join("config.toml");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            let trimmed = home.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed)
                    .join(".config")
                    .join("argus-osint")
                    .join("config.toml");
            }
        }
        local
    }

    pub fn save_to<P: AsRef<Path>>(&self, path: P) -> anyhow::Result<()> {
        let p = path.as_ref();
        if let Some(parent) = p.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut clean = self.clone();
        clean.sanitize();
        let raw = toml::to_string_pretty(&clean)?;
        std::fs::write(p, raw)?;
        Ok(())
    }

    pub fn save(&self) -> anyhow::Result<PathBuf> {
        let path = Self::default_save_path();
        self.save_to(&path)?;
        Ok(path)
    }

    pub fn sanitize(&mut self) {
        let def_station = StationConfig::default();
        if !self.station.default_lat.is_finite()
            || !(-90.0..=90.0).contains(&self.station.default_lat)
        {
            self.station.default_lat = def_station.default_lat;
        }
        if !self.station.default_lon.is_finite()
            || !(-180.0..=180.0).contains(&self.station.default_lon)
        {
            self.station.default_lon = def_station.default_lon;
        }
        if self.station.callsign.trim().is_empty() {
            self.station.callsign = def_station.callsign;
        }
        if self.audio.volume.is_finite() {
            self.audio.volume = self.audio.volume.clamp(0.0, 1.0);
        } else {
            self.audio.volume = AudioConfig::default().volume;
        }
        sanitize_opt_string(&mut self.api_keys.shodan_key);
        sanitize_opt_string(&mut self.api_keys.aisstream_key);
        sanitize_opt_string(&mut self.api_keys.nasa_firms_key);
        sanitize_opt_string(&mut self.api_keys.gemini_key);
        sanitize_opt_string(&mut self.api_keys.gemini_model);
        sanitize_opt_string(&mut self.api_keys.ollama_url);
        sanitize_opt_string(&mut self.api_keys.ollama_model);
        sanitize_opt_string(&mut self.api_keys.openweather_key);
        sanitize_opt_string(&mut self.api_keys.flightaware_key);
        sanitize_opt_string(&mut self.api_keys.local_adsb_url);
        sanitize_opt_string(&mut self.api_keys.fred_key);
        sanitize_opt_string(&mut self.acled.email);
        sanitize_opt_string(&mut self.acled.password);
        sanitize_opt_string(&mut self.acled.token_url);
        sanitize_opt_string(&mut self.acled.api_url);
        sanitize_opt_string(&mut self.notifications.webhook_url);
        sanitize_opt_string(&mut self.notifications.discord_webhook_url);
        sanitize_opt_string(&mut self.notifications.telegram_bot_token);
        sanitize_opt_string(&mut self.notifications.telegram_chat_id);
        sanitize_opt_string(&mut self.llm.provider);
        sanitize_opt_string(&mut self.llm.api_key);
        sanitize_opt_string(&mut self.llm.model);
        sanitize_opt_string(&mut self.llm.base_url);
        sanitize_opt_string(&mut self.ui.language);
    }

    pub fn apply_env_overrides(&mut self) {
        let non_empty_env = |name: &str| -> Option<String> {
            std::env::var(name)
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        if let Some(val) = non_empty_env("ARGUS_LANG") {
            self.ui.language = Some(val);
        }
        if let Some(val) = non_empty_env("ARGUS_SHODAN_KEY") {
            self.api_keys.shodan_key = Some(val);
        }
        if let Some(val) = non_empty_env("ARGUS_AISSTREAM_KEY") {
            self.api_keys.aisstream_key = Some(val);
        }
        if let Some(val) = non_empty_env("ARGUS_FIRMS_KEY") {
            self.api_keys.nasa_firms_key = Some(val);
        }
        if let Some(val) = non_empty_env("ARGUS_ACLED_EMAIL") {
            self.acled.email = Some(val);
        }
        if let Some(val) = non_empty_env("ARGUS_ACLED_PASSWORD") {
            self.acled.password = Some(val);
        }
        if let Some(val) =
            non_empty_env("ARGUS_GEMINI_KEY").or_else(|| non_empty_env("GEMINI_API_KEY"))
        {
            self.api_keys.gemini_key = Some(val);
        }
        if let Some(val) = non_empty_env("ARGUS_GEMINI_MODEL") {
            self.api_keys.gemini_model = Some(val);
        }
        if let Some(val) = non_empty_env("ARGUS_OPENWEATHER_KEY") {
            self.api_keys.openweather_key = Some(val);
        }
        if let Some(val) = non_empty_env("ARGUS_FLIGHTAWARE_KEY") {
            self.api_keys.flightaware_key = Some(val);
        }
        if let Some(val) = non_empty_env("ARGUS_LOCAL_ADSB_URL") {
            self.api_keys.local_adsb_url = Some(val);
        }
        if let Some(val) = non_empty_env("ARGUS_WEBHOOK_URL") {
            self.notifications.webhook_url = Some(val);
        }
        if let Some(val) =
            non_empty_env("ARGUS_OLLAMA_URL").or_else(|| non_empty_env("OLLAMA_HOST"))
        {
            self.api_keys.ollama_url = Some(val);
        }
        if let Some(val) = non_empty_env("ARGUS_OLLAMA_MODEL") {
            self.api_keys.ollama_model = Some(val);
        }
        if let Some(val) =
            non_empty_env("ARGUS_FRED_KEY").or_else(|| non_empty_env("FRED_API_KEY"))
        {
            self.api_keys.fred_key = Some(val);
        }
        if let Some(val) =
            non_empty_env("ARGUS_DISCORD_WEBHOOK").or_else(|| non_empty_env("DISCORD_WEBHOOK_URL"))
        {
            self.notifications.discord_webhook_url = Some(val);
        }
        if let Some(val) =
            non_empty_env("ARGUS_TELEGRAM_BOT_TOKEN").or_else(|| non_empty_env("TELEGRAM_BOT_TOKEN"))
        {
            self.notifications.telegram_bot_token = Some(val);
        }
        if let Some(val) =
            non_empty_env("ARGUS_TELEGRAM_CHAT_ID").or_else(|| non_empty_env("TELEGRAM_CHAT_ID"))
        {
            self.notifications.telegram_chat_id = Some(val);
        }
        if let Some(val) = non_empty_env("ARGUS_LLM_PROVIDER").or_else(|| non_empty_env("LLM_PROVIDER")) {
            self.llm.provider = Some(val);
        }
        if let Some(val) = non_empty_env("ARGUS_LLM_API_KEY").or_else(|| non_empty_env("LLM_API_KEY")) {
            self.llm.api_key = Some(val);
        }
        if let Some(val) = non_empty_env("ARGUS_LLM_MODEL") {
            self.llm.model = Some(val);
        }
        if let Some(val) = non_empty_env("ARGUS_LLM_BASE_URL") {
            self.llm.base_url = Some(val);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_partial_toml_and_sanitization() {
        let raw = r#"
[station]
callsign = "ANKARA-NODE"
default_lat = 999.0

[audio]
volume = 2.5

[api_keys]
gemini_key = "   "
shodan_key = " abc123 "
"#;
        let mut cfg: AppConfig = toml::from_str(raw).expect("partial toml should parse");
        cfg.sanitize();
        assert_eq!(cfg.station.callsign, "ANKARA-NODE");
        assert!((cfg.station.default_lat - 41.0082).abs() < 1e-6);
        assert!((cfg.station.default_lon - 28.9784).abs() < 1e-6);
        assert!(cfg.audio.enabled);
        assert!((cfg.audio.volume - 1.0).abs() < 1e-6);
        assert!(cfg.api_keys.gemini_key.is_none());
        assert_eq!(cfg.api_keys.shodan_key.as_deref(), Some("abc123"));
    }
}
