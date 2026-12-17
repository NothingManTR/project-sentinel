//! Sentinel v3 — Çoklu LLM Sağlayıcı Yönlendiricisi (Crucix `lib/llm` + OSIRIS BYOK esinli)
//! Desteklenen sağlayıcılar: Gemini, Ollama, OpenAI, Anthropic, OpenRouter, Groq, DeepSeek, Mistral.
//! Geriye dönük tam uyumludur: `[llm]` ayarlanmamışsa mevcut `api_keys.gemini_key` veya `ollama_url` kullanılır.

use crate::read_text_limited;
use anyhow::Result;
use argus_core::config::AppConfig;
use reqwest::Client;
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LlmProvider {
    Gemini,
    Ollama,
    OpenAi,
    Anthropic,
    OpenRouter,
    Groq,
    DeepSeek,
    Mistral,
}

impl LlmProvider {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_lowercase().as_str() {
            "gemini" | "google" => Some(Self::Gemini),
            "ollama" | "local" => Some(Self::Ollama),
            "openai" | "gpt" => Some(Self::OpenAi),
            "anthropic" | "claude" => Some(Self::Anthropic),
            "openrouter" => Some(Self::OpenRouter),
            "groq" => Some(Self::Groq),
            "deepseek" => Some(Self::DeepSeek),
            "mistral" => Some(Self::Mistral),
            _ => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Gemini => "Gemini",
            Self::Ollama => "Ollama",
            Self::OpenAi => "OpenAI",
            Self::Anthropic => "Anthropic",
            Self::OpenRouter => "OpenRouter",
            Self::Groq => "Groq",
            Self::DeepSeek => "DeepSeek",
            Self::Mistral => "Mistral",
        }
    }

    pub fn default_model(&self) -> &'static str {
        match self {
            Self::Gemini => "gemini-2.5-flash",
            Self::Ollama => "llama3.2",
            Self::OpenAi => "gpt-4o-mini",
            Self::Anthropic => "claude-3-5-sonnet-latest",
            Self::OpenRouter => "openrouter/auto",
            Self::Groq => "llama-3.3-70b-versatile",
            Self::DeepSeek => "deepseek-chat",
            Self::Mistral => "mistral-large-latest",
        }
    }

    pub fn default_openai_compat_url(&self) -> Option<&'static str> {
        match self {
            Self::OpenAi => Some("https://api.openai.com/v1/chat/completions"),
            Self::OpenRouter => Some("https://openrouter.ai/api/v1/chat/completions"),
            Self::Groq => Some("https://api.groq.com/openai/v1/chat/completions"),
            Self::DeepSeek => Some("https://api.deepseek.com/v1/chat/completions"),
            Self::Mistral => Some("https://api.mistral.ai/v1/chat/completions"),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedLlm {
    pub provider: LlmProvider,
    pub model: String,
    pub api_key: Option<String>,
    pub base_url: Option<String>,
}

/// Yapılandırmadan etkin LLM sağlayıcısını çözümler (`[llm]` > `gemini_key` > `ollama_url`).
pub fn resolve_llm(cfg: &AppConfig) -> Option<ResolvedLlm> {
    if let Some(ref p_str) = cfg.llm.provider {
        if let Some(provider) = LlmProvider::parse(p_str) {
            let model = cfg
                .llm
                .model
                .clone()
                .unwrap_or_else(|| provider.default_model().to_string());
            let api_key = cfg.llm.api_key.clone().or_else(|| match provider {
                LlmProvider::Gemini => cfg.api_keys.gemini_key.clone(),
                _ => None,
            });
            let base_url = cfg.llm.base_url.clone().or_else(|| match provider {
                LlmProvider::Ollama => cfg
                    .api_keys
                    .ollama_url
                    .clone()
                    .or_else(|| Some("http://127.0.0.1:11434".to_string())),
                _ => provider.default_openai_compat_url().map(String::from),
            });
            return Some(ResolvedLlm {
                provider,
                model,
                api_key,
                base_url,
            });
        }
    }
    if let Some(ref gkey) = cfg.api_keys.gemini_key {
        return Some(ResolvedLlm {
            provider: LlmProvider::Gemini,
            model: cfg
                .api_keys
                .gemini_model
                .clone()
                .unwrap_or_else(|| "gemini-2.5-flash".to_string()),
            api_key: Some(gkey.clone()),
            base_url: None,
        });
    }
    if let Some(ref ourl) = cfg.api_keys.ollama_url {
        return Some(ResolvedLlm {
            provider: LlmProvider::Ollama,
            model: cfg
                .api_keys
                .ollama_model
                .clone()
                .unwrap_or_else(|| "llama3.2".to_string()),
            api_key: None,
            base_url: Some(ourl.clone()),
        });
    }
    None
}

pub fn build_openai_compat_payload(model: &str, system_prompt: &str, user_prompt: &str) -> Value {
    json!({
        "model": model,
        "temperature": 0.3,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_prompt }
        ]
    })
}

pub fn build_anthropic_payload(model: &str, system_prompt: &str, user_prompt: &str) -> Value {
    json!({
        "model": model,
        "max_tokens": 2048,
        "system": system_prompt,
        "messages": [
            { "role": "user", "content": user_prompt }
        ]
    })
}

pub fn parse_openai_compat_response(val: &Value) -> Option<String> {
    val.get("choices")?
        .as_array()?
        .first()?
        .get("message")?
        .get("content")?
        .as_str()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn parse_anthropic_response(val: &Value) -> Option<String> {
    val.get("content")?
        .as_array()?
        .iter()
        .filter_map(|b| b.get("text").and_then(|v| v.as_str()))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
        .into()
}

/// Yapılandırılmış herhangi bir LLM sağlayıcısından metin analizi üretir.
pub async fn generate_routed_completion(
    cfg: &AppConfig,
    system_prompt: &str,
    user_prompt: &str,
) -> Result<String> {
    let resolved = resolve_llm(cfg)
        .ok_or_else(|| anyhow::anyhow!("Yapilandirilmis LLM saglayicisi bulunamadi"))?;

    match resolved.provider {
        LlmProvider::Gemini => {
            let key = resolved
                .api_key
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("Gemini API anahtari eksik"))?;
            let combined = format!("{}\n\n{}", system_prompt, user_prompt);
            crate::gemini_intel::generate_ai_sitrep(key, Some(&resolved.model), &combined).await
        }
        LlmProvider::Ollama => {
            let url = resolved
                .base_url
                .as_deref()
                .unwrap_or("http://127.0.0.1:11434");
            let combined = format!("{}\n\n{}", system_prompt, user_prompt);
            crate::gemini_intel::generate_ollama_sitrep(url, &resolved.model, &combined).await
        }
        LlmProvider::Anthropic => {
            let key = resolved
                .api_key
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("Anthropic API anahtari eksik"))?;
            let url = resolved
                .base_url
                .as_deref()
                .unwrap_or("https://api.anthropic.com/v1/messages");
            let client = Client::builder()
                .timeout(Duration::from_secs(60))
                .build()?;
            let payload = build_anthropic_payload(&resolved.model, system_prompt, user_prompt);
            let resp = client
                .post(url)
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01")
                .json(&payload)
                .send()
                .await?;
            if !resp.status().is_success() {
                anyhow::bail!("Anthropic HTTP {}", resp.status());
            }
            let txt = read_text_limited(resp, 512_000).await?;
            let val: Value = serde_json::from_str(&txt)?;
            let out = parse_anthropic_response(&val)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow::anyhow!("Anthropic bos yanit"))?;
            Ok(format!("[Anthropic: {}]\n{}", resolved.model, out))
        }
        LlmProvider::OpenAi
        | LlmProvider::OpenRouter
        | LlmProvider::Groq
        | LlmProvider::DeepSeek
        | LlmProvider::Mistral => {
            let key = resolved
                .api_key
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("{} API anahtari eksik", resolved.provider.name()))?;
            let url = resolved
                .base_url
                .as_deref()
                .or_else(|| resolved.provider.default_openai_compat_url())
                .ok_or_else(|| anyhow::anyhow!("LLM endpoint URL eksik"))?;
            let client = Client::builder()
                .timeout(Duration::from_secs(60))
                .build()?;
            let payload = build_openai_compat_payload(&resolved.model, system_prompt, user_prompt);
            let resp = client
                .post(url)
                .bearer_auth(key)
                .header("HTTP-Referer", "https://github.com/NothingManTR/project-sentinel")
                .header("X-Title", "Project Sentinel v3")
                .json(&payload)
                .send()
                .await?;
            if !resp.status().is_success() {
                anyhow::bail!("{} HTTP {}", resolved.provider.name(), resp.status());
            }
            let txt = read_text_limited(resp, 512_000).await?;
            let val: Value = serde_json::from_str(&txt)?;
            let out = parse_openai_compat_response(&val)
                .ok_or_else(|| anyhow::anyhow!("{} bos yanit", resolved.provider.name()))?;
            Ok(format!("[{}: {}]\n{}", resolved.provider.name(), resolved.model, out))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_llm_provider_resolution_and_payload_parsers() {
        let mut cfg = AppConfig::default();
        assert!(resolve_llm(&cfg).is_none());

        cfg.api_keys.gemini_key = Some("test-g".into());
        let r1 = resolve_llm(&cfg).expect("gemini fallback");
        assert_eq!(r1.provider, LlmProvider::Gemini);

        cfg.llm.provider = Some("anthropic".into());
        cfg.llm.api_key = Some("test-a".into());
        let r2 = resolve_llm(&cfg).expect("explicit anthropic");
        assert_eq!(r2.provider, LlmProvider::Anthropic);
        assert_eq!(r2.model, "claude-3-5-sonnet-latest");

        let oa_resp = json!({"choices":[{"message":{"content":"SITREP OK"}}]});
        assert_eq!(parse_openai_compat_response(&oa_resp).as_deref(), Some("SITREP OK"));

        let an_resp = json!({"content":[{"type":"text","text":"CLAUDE OK"}]});
        assert_eq!(parse_anthropic_response(&an_resp).as_deref(), Some("CLAUDE OK"));
    }
}
