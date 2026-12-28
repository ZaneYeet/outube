use std::time::Duration;

use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::models::{AiDiscoveredFormat, AnalysisType, AppSettings, Video};

/// Increment this when prompt templates change so cached analyses stay separated.
pub const PROMPT_VERSION: &str = "v1";

/// Errors returned by AI analysis providers.
#[derive(Debug, Error)]
pub enum AiError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("AI endpoint returned {status}: {body}")]
    ApiStatus { status: u16, body: String },

    #[error("insecure AI endpoint URL: {0}")]
    InsecureEndpoint(String),

    #[error("missing response content from AI provider")]
    EmptyResponse,
}

/// Reject plaintext `http://` AI endpoints unless pointing to local loopback
/// (Ollama / LM Studio) so bearer API keys are never transmitted in cleartext.
pub fn validate_ai_base_url(raw: &str) -> Result<String, AiError> {
    let trimmed = raw.trim().trim_end_matches('/');
    let parsed = url::Url::parse(trimmed)
        .map_err(|e| AiError::InsecureEndpoint(format!("invalid URL: {e}")))?;
    match parsed.scheme() {
        "https" => Ok(trimmed.to_string()),
        "http" => {
            let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
            if host == "localhost" || host == "127.0.0.1" || host == "::1" || host == "[::1]" {
                Ok(trimmed.to_string())
            } else {
                Err(AiError::InsecureEndpoint(
                    "remote AI endpoints must use https:// (http:// is allowed only for localhost)".to_string(),
                ))
            }
        }
        other => Err(AiError::InsecureEndpoint(format!("unsupported scheme: {other}"))),
    }
}

/// Request payload for an AI content analysis.
#[derive(Debug, Clone)]
pub struct AnalysisRequest {
    pub video: Video,
    pub analysis_type: AnalysisType,
    pub target_niche: String,
    pub top_comments: Vec<String>,
}

/// Pluggable async AI provider trait (OpenAI-compatible HTTP, Gemini compat, Ollama, LM Studio).
#[async_trait]
pub trait AiProvider: Send + Sync {
    async fn analyze(&self, req: &AnalysisRequest) -> Result<String, AiError>;
    fn model_name(&self) -> &str;
}

/// Generic OpenAI-compatible `/chat/completions` client.
pub struct OpenAiCompatProvider {
    client: Client,
    base_url: String,
    model: String,
    api_key: String,
    temperature: f32,
}

impl OpenAiCompatProvider {
    pub fn from_settings(settings: &AppSettings) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            client,
            base_url: settings.ai_base_url.trim_end_matches('/').to_string(),
            model: settings.ai_model.trim().to_string(),
            api_key: settings.ai_api_key.trim().to_string(),
            temperature: settings.ai_temperature,
        }
    }

    pub fn local_fallback_from_settings(settings: &AppSettings) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            client,
            base_url: settings.local_ai_base_url.trim_end_matches('/').to_string(),
            model: settings.local_ai_model.trim().to_string(),
            api_key: String::new(),
            temperature: settings.ai_temperature,
        }
    }

    /// Prioritize the configured API endpoint (OmniRoute / OpenAI / Gemini / custom base URL)
    /// and automatically fall back to local AI (Ollama / LM Studio) if the API fails.
    pub async fn analyze_with_fallback(
        settings: &AppSettings,
        req: &AnalysisRequest,
    ) -> Result<(String, String), AiError> {
        let primary = Self::from_settings(settings);
        if !primary.base_url.is_empty() && !primary.model.is_empty() {
            match primary.analyze(req).await {
                Ok(text) => return Ok((text, primary.model_name().to_string())),
                Err(err) => {
                    tracing::warn!(%err, "primary AI API failed; falling back to local AI");
                }
            }
        }
        let local = Self::local_fallback_from_settings(settings);
        let text = local.analyze(req).await?;
        Ok((text, local.model_name().to_string()))
    }
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    temperature: f32,
    messages: Vec<ChatMessage<'a>>,
}

#[derive(Serialize)]
struct ChatMessage<'a> {
    role: &'a str,
    content: String,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<ChatChoice>,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatChoiceMessage,
}

#[derive(Deserialize)]
struct ChatChoiceMessage {
    content: String,
}

#[async_trait]
impl AiProvider for OpenAiCompatProvider {
    async fn analyze(&self, req: &AnalysisRequest) -> Result<String, AiError> {
        let base = validate_ai_base_url(&self.base_url)?;
        let url = format!("{base}/chat/completions");
        let prompt = build_prompt(req);

        let body = ChatRequest {
            model: &self.model,
            temperature: self.temperature,
            messages: vec![
                ChatMessage {
                    role: "system",
                    content: "You are a concise, sharp YouTube growth strategist. Respond in clean Markdown with tight bullet points and no fluff.".to_string(),
                },
                ChatMessage {
                    role: "user",
                    content: prompt,
                },
            ],
        };

        let mut http_req = self.client.post(&url).json(&body);
        if !self.api_key.is_empty() {
            http_req = http_req.bearer_auth(&self.api_key);
        }

        let resp = http_req.send().await?;
        let status = resp.status();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(AiError::ApiStatus {
                status: status.as_u16(),
                body: text,
            });
        }

        let parsed: ChatResponse = resp.json().await?;
        parsed
            .choices
            .into_iter()
            .next()
            .map(|c| c.message.content.trim().to_string())
            .filter(|s| !s.is_empty())
            .ok_or(AiError::EmptyResponse)
    }

    fn model_name(&self) -> &str {
        &self.model
    }
}

/// Build the structured prompt for the requested analysis mode.
pub fn build_prompt(req: &AnalysisRequest) -> String {
    let v = &req.video;
    let format_label = if v.is_short { "Short" } else { "Long-form" };
    let engagement = v
        .engagement_rate
        .map(|r| format!("{:.2}%", r * 100.0))
        .unwrap_or_else(|| "hidden".to_string());

    let header = format!(
        "Video: \"{}\"\nChannel: {}\nFormat: {} ({}s)\nViews: {} | Outlier Score: {:.2}x | VPH: {:.0} | Engagement: {}\n",
        v.title, v.channel_title, format_label, v.duration_sec, v.views, v.outlier_score, v.vph, engagement
    );

    match req.analysis_type {
        AnalysisType::OutlierBreakdown => format!(
            "{header}\nAnalyze why this video outperformed its channel baseline:\n\
             1. Title Hook & Curiosity Gap\n\
             2. Topic Angle & Framing\n\
             3. Timing & Format Fit\n\
             4. Reusable Title Template (one line)"
        ),
        AnalysisType::DerivativeIdeas => format!(
            "{header}\nTarget niche: {}\n\n\
             Generate 5 original title + concept adaptations inspired by the structural hook of this outlier \
             (never copy the video directly). For each idea include: Title, Core Hook, and Format.",
            req.target_niche
        ),
        AnalysisType::CommentSentiment => {
            let sample = if req.top_comments.is_empty() {
                "(No comments fetched — infer likely viewer questions from the title and topic.)".to_string()
            } else {
                req.top_comments
                    .iter()
                    .take(25)
                    .enumerate()
                    .map(|(i, c)| format!("{}. {}", i + 1, c.replace('\n', " ")))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            format!(
                "{header}\nTop comments:\n{sample}\n\n\
                 Summarize: overall sentiment, top viewer demands/pain points, and 3 follow-up video questions."
            )
        }
    }
}

#[derive(Deserialize)]
struct ModelsListResponse {
    #[serde(default)]
    data: Vec<ModelEntry>,
}

#[derive(Deserialize)]
struct ModelEntry {
    id: String,
}

/// Validate an OpenAI-compatible AI endpoint + API key by calling `GET /models`,
/// returning the sorted, deduplicated list of available model IDs.
pub async fn validate_and_list_models(base_url: &str, api_key: &str) -> Result<Vec<String>, AiError> {
    let base = validate_ai_base_url(base_url)?;
    let endpoint = format!("{base}/models");
    let client = Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap_or_else(|_| Client::new());

    let mut req = client.get(&endpoint);
    let key = api_key.trim();
    if !key.is_empty() {
        req = req.bearer_auth(key);
    }

    let resp = req.send().await?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AiError::ApiStatus {
            status: status.as_u16(),
            body: body.chars().take(240).collect(),
        });
    }

    let parsed: ModelsListResponse = resp.json().await?;
    let mut ids: Vec<String> = parsed
        .data
        .into_iter()
        .map(|m| m.id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect();
    ids.sort();
    ids.dedup();
    Ok(ids)
}

/// Run a free-form automatic trend/channel radar prompt through the configured
/// primary API (OmniRoute / OpenAI / Gemini / custom) with automatic local AI fallback.
pub async fn generate_auto_trend_report(
    settings: &AppSettings,
    prompt: &str,
) -> Result<(String, String), AiError> {
    let mut candidates = Vec::new();
    let primary_base = settings.ai_base_url.trim().trim_end_matches('/');
    let primary_model = settings.ai_model.trim();
    if !primary_base.is_empty() && !primary_model.is_empty() {
        candidates.push((
            primary_base.to_string(),
            primary_model.to_string(),
            settings.ai_api_key.trim().to_string(),
        ));
    }
    let local_base = settings.local_ai_base_url.trim().trim_end_matches('/');
    let local_model = settings.local_ai_model.trim();
    if !local_base.is_empty() && !local_model.is_empty() {
        candidates.push((
            local_base.to_string(),
            local_model.to_string(),
            String::new(),
        ));
    }
    if candidates.is_empty() {
        return Err(AiError::EmptyResponse);
    }

    let client = Client::builder()
        .timeout(Duration::from_secs(75))
        .build()
        .unwrap_or_else(|_| Client::new());

    let mut last_err = AiError::EmptyResponse;
    for (base_raw, model, api_key) in candidates {
        let base = match validate_ai_base_url(&base_raw) {
            Ok(b) => b,
            Err(e) => {
                last_err = e;
                continue;
            }
        };
        let endpoint = format!("{base}/chat/completions");
        let payload = ChatRequest {
            model: &model,
            temperature: settings.ai_temperature,
            messages: vec![
                ChatMessage {
                    role: "system",
                    content: "You are a structured YouTube format classifier. Return ONLY valid JSON (no markdown, no prose) with shape: {\"formats\":[{\"pattern\":\"Template [Topic]\",\"why_it_works\":\"short reason\",\"video_ids\":[\"id1\",\"id2\"]}]}. Only use video_ids provided in the user prompt.".to_string(),
                },
                ChatMessage {
                    role: "user",
                    content: prompt.to_string(),
                },
            ],
        };
        let mut req = client.post(&endpoint).json(&payload);
        if !api_key.is_empty() {
            req = req.bearer_auth(&api_key);
        }
        match req.send().await {
            Ok(resp) if resp.status().is_success() => {
                match resp.json::<ChatResponse>().await {
                    Ok(parsed) => {
                        if let Some(text) = parsed
                            .choices
                            .first()
                            .map(|c| c.message.content.trim())
                            .filter(|s| !s.is_empty())
                        {
                            return Ok((text.to_string(), model));
                        }
                        last_err = AiError::EmptyResponse;
                    }
                    Err(e) => last_err = AiError::Http(e),
                }
            }
            Ok(resp) => {
                let status = resp.status().as_u16();
                let body = resp.text().await.unwrap_or_default();
                last_err = AiError::ApiStatus {
                    status,
                    body: body.chars().take(240).collect(),
                };
            }
            Err(e) => last_err = AiError::Http(e),
        }
    }
    Err(last_err)
}

#[derive(Deserialize)]
struct AiFormatsEnvelope {
    #[serde(default)]
    formats: Vec<AiDiscoveredFormat>,
}

/// Extract a balanced JSON object starting at `start` (where `bytes[start] == b'{'`),
/// respecting JSON string literals and backslash escapes.
fn extract_balanced_json_object(s: &str, start: usize) -> Option<&str> {
    let bytes = s.as_bytes();
    if bytes.get(start) != Some(&b'{') {
        return None;
    }
    let mut depth = 0usize;
    let mut in_str = false;
    let mut escaped = false;
    for (offset, &b) in bytes[start..].iter().enumerate() {
        if in_str {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(&s[start..=start + offset]);
                }
            }
            _ => {}
        }
    }
    None
}

fn try_parse_formats_slice(candidate: &str) -> Option<Vec<AiDiscoveredFormat>> {
    let env: AiFormatsEnvelope = serde_json::from_str(candidate).ok()?;
    let list: Vec<AiDiscoveredFormat> = env
        .formats
        .into_iter()
        .filter(|f| !f.pattern.trim().is_empty())
        .map(|mut f| {
            f.pattern = f.pattern.trim().to_string();
            f.why_it_works = f.why_it_works.trim().to_string();
            f.video_ids.retain(|id| !id.trim().is_empty());
            f
        })
        .collect();
    if list.is_empty() {
        None
    } else {
        Some(list)
    }
}

/// Extract and parse structured AI-discovered formats JSON even if surrounded by
/// prose, markdown code fences, or tool logs containing other `{...}` braces.
/// Bounded against O(N²) scans on very large pasted transcripts.
pub fn parse_ai_formats_json(raw: &str) -> Vec<AiDiscoveredFormat> {
    const MAX_INPUT_BYTES: usize = 5 * 1024 * 1024;
    const MAX_SCAN_WINDOW: usize = 256 * 1024;
    const MAX_BRACE_CANDIDATES: usize = 64;

    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_INPUT_BYTES {
        return Vec::new();
    }

    // 1. Direct parse fast-path.
    if let Some(parsed) = try_parse_formats_slice(trimmed) {
        return parsed;
    }

    // 2. Fallback: try each fenced code block individually (usually tiny & exact).
    for part in trimmed.split("```") {
        let cleaned = part.trim().trim_start_matches("json").trim();
        if cleaned.len() <= MAX_INPUT_BYTES
            && cleaned.contains("\"formats\"")
            && let Some(parsed) = try_parse_formats_slice(cleaned)
        {
            return parsed;
        }
    }

    // 3. Scan `{` backwards within a safe tail window so a final `{"formats":[...]}`
    //    JSON wins over earlier code/log braces without ever going O(N²).
    let scan_start = if trimmed.len() > MAX_SCAN_WINDOW {
        let mut idx = trimmed.len() - MAX_SCAN_WINDOW;
        while idx < trimmed.len() && !trimmed.is_char_boundary(idx) {
            idx += 1;
        }
        idx
    } else {
        0
    };
    let tail = &trimmed[scan_start..];
    let mut attempts = 0usize;
    for (idx, ch) in tail.char_indices().rev() {
        if ch == '{' {
            if let Some(slice) = extract_balanced_json_object(tail, idx)
                && slice.contains("\"formats\"")
            {
                attempts += 1;
                if let Some(parsed) = try_parse_formats_slice(slice) {
                    return parsed;
                }
                if attempts >= MAX_BRACE_CANDIDATES {
                    break;
                }
            }
        }
    }

    Vec::new()
}

fn normalized_pattern_tokens(pattern: &str) -> std::collections::HashSet<String> {
    const STOP: &[&str] = &["the", "a", "an", "of", "in", "on", "to", "for", "and", "or", "is"];
    pattern
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|tok| !tok.is_empty() && !STOP.contains(tok))
        .map(str::to_string)
        .collect()
}

fn jaccard_similarity(
    a: &std::collections::HashSet<String>,
    b: &std::collections::HashSet<String>,
) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let inter = a.intersection(b).count() as f64;
    let union = a.union(b).count() as f64;
    inter / union
}

fn video_overlap_ratio(a: &[String], b: &[String]) -> f64 {
    let min_len = a.len().min(b.len());
    if min_len == 0 {
        return 0.0;
    }
    let set_a: std::collections::HashSet<&str> = a.iter().map(String::as_str).collect();
    let shared = b.iter().filter(|id| set_a.contains(id.as_str())).count();
    shared as f64 / min_len as f64
}

/// Strip emoji, variation selectors, and unsupported symbols that render as
/// garbled tofu boxes in GPUI on Windows, and normalize smart punctuation to ASCII.
pub fn sanitize_display_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = false;
    for ch in raw.chars() {
        let mapped = match ch {
            '\u{2026}' => {
                out.push_str("...");
                prev_space = false;
                continue;
            }
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201C}' | '\u{201D}' => '"',
            '\u{2013}' | '\u{2014}' => '-',
            '\u{00A0}' => ' ',
            '\u{200B}'..='\u{200F}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' => continue,
            '\u{2190}'..='\u{2BFF}' | '\u{1F000}'..='\u{1FAFF}' => continue,
            c if c.is_control() && c != '\n' => continue,
            c => c,
        };
        if mapped.is_whitespace() {
            if !prev_space && !out.is_empty() {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(mapped);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

/// Merge incoming structured formats into existing ones without creating duplicate
/// cards or duplicate videos. Formats merge when their normalized patterns match
/// (Jaccard >= 0.60) OR when >= 50% of their smaller `video_ids` list overlaps.
pub fn merge_discovered_formats(
    existing: &[AiDiscoveredFormat],
    incoming: &[AiDiscoveredFormat],
) -> Vec<AiDiscoveredFormat> {
    let mut merged: Vec<AiDiscoveredFormat> = existing
        .iter()
        .cloned()
        .map(|mut f| {
            f.pattern = sanitize_display_text(&f.pattern);
            f.why_it_works = sanitize_display_text(&f.why_it_works);
            f
        })
        .collect();
    for fmt in &mut merged {
        let mut seen = std::collections::HashSet::new();
        fmt.video_ids.retain(|id| seen.insert(id.clone()));
    }

    for inc in incoming {
        let mut inc = inc.clone();
        inc.pattern = sanitize_display_text(&inc.pattern);
        inc.why_it_works = sanitize_display_text(&inc.why_it_works);
        if inc.pattern.is_empty() {
            continue;
        }
        let inc_tokens = normalized_pattern_tokens(&inc.pattern);
        let inc_key = inc.pattern.trim().to_lowercase();

        let match_idx = merged.iter().position(|ex| {
            if ex.pattern.trim().to_lowercase() == inc_key {
                return true;
            }
            let ex_tokens = normalized_pattern_tokens(&ex.pattern);
            if jaccard_similarity(&ex_tokens, &inc_tokens) >= 0.60 {
                return true;
            }
            video_overlap_ratio(&ex.video_ids, &inc.video_ids) >= 0.50
        });

        if let Some(idx) = match_idx {
            let target = &mut merged[idx];
            if target.why_it_works.trim().is_empty() && !inc.why_it_works.trim().is_empty() {
                target.why_it_works = inc.why_it_works.trim().to_string();
            }
            let mut seen: std::collections::HashSet<String> =
                target.video_ids.iter().cloned().collect();
            for vid in &inc.video_ids {
                if seen.insert(vid.clone()) {
                    target.video_ids.push(vid.clone());
                }
            }
        } else {
            let mut clean = inc.clone();
            let mut seen = std::collections::HashSet::new();
            clean.video_ids.retain(|id| seen.insert(id.clone()));
            merged.push(clean);
        }
    }

    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ai_formats_json_should_handle_markdown_fences() {
        let raw = "```json\n{\"formats\":[{\"pattern\":\"I Survived [Challenge]\",\"why_it_works\":\"High stakes\",\"video_ids\":[\"vid1\",\"vid2\"]}]}\n```";
        let out = parse_ai_formats_json(raw);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].pattern, "I Survived [Challenge]");
        assert_eq!(out[0].video_ids, vec!["vid1", "vid2"]);
    }

    #[test]
    fn parse_ai_formats_json_should_ignore_earlier_code_or_log_braces() {
        let raw = "Ran command: python3 -c \"print(f'{i:3d}|ok')\"\n\nresult = {'formats': [{'pattern': 'python'}]}\n\n{\"formats\":[{\"pattern\":\"All [Topic] Explained\",\"why_it_works\":\"Complete mastery\",\"video_ids\":[\"mg5WfiPEdPQ\",\"eGguwYPC32I\"]}]}";
        let out = parse_ai_formats_json(raw);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].pattern, "All [Topic] Explained");
        assert_eq!(out[0].video_ids, vec!["mg5WfiPEdPQ", "eGguwYPC32I"]);
    }

    #[test]
    fn merge_discovered_formats_should_dedup_and_merge_overlapping_formats() {
        let existing = vec![AiDiscoveredFormat {
            pattern: "All [Category] Explained in [N] Minutes".into(),
            why_it_works: "Complete overview".into(),
            video_ids: vec!["v1".into(), "v2".into()],
        }];
        let incoming = vec![
            // Duplicate / overlapping wording & video IDs -> MUST merge, no dup IDs
            AiDiscoveredFormat {
                pattern: "Every [Category] Explained in [N] Minutes".into(),
                why_it_works: "Fast mastery".into(),
                video_ids: vec!["v2".into(), "v3".into()],
            },
            // Distinct format -> MUST stay separate
            AiDiscoveredFormat {
                pattern: "Why [Figure] Quit [Industry]".into(),
                why_it_works: "Drama curiosity".into(),
                video_ids: vec!["v9".into(), "v9".into()],
            },
        ];

        let merged = merge_discovered_formats(&existing, &incoming);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].video_ids, vec!["v1", "v2", "v3"]);
        assert_eq!(merged[1].video_ids, vec!["v9"]);
    }

    #[test]
    fn sanitize_display_text_should_strip_emojis_and_normalize_punctuation() {
        assert_eq!(
            sanitize_display_text("[Luxury Brand] Aura ✨ (Short)"),
            "[Luxury Brand] Aura (Short)"
        );
        assert_eq!(
            sanitize_display_text("He/She Just Wanted… Twist 😭"),
            "He/She Just Wanted... Twist"
        );
    }
}
