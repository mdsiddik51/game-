use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::{Mutex, Semaphore};

use crate::{
    models::{GameMode, NarrativeSource, PuzzleKind},
    procedural::{
        generate_procedural_hint, generate_procedural_mission, validate_mission_narrative,
        MissionNarrative,
    },
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HintPayload {
    pub hint: String,
    pub source: NarrativeSource,
    pub model_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct OllamaMissionOutput {
    pub title: String,
    pub story: String,
    pub npc_dialogue: String,
    pub objectives: Vec<String>,
    pub puzzle_titles: Vec<String>,
    pub dynamic_event_title: String,
    pub dynamic_event_message: String,
}

#[derive(Debug, Deserialize)]
struct OllamaHintOutput {
    hint: String,
}

#[derive(Debug, Deserialize)]
struct OllamaChatEnvelope {
    message: Option<OllamaChatMessage>,
}

#[derive(Debug, Deserialize)]
struct OllamaChatMessage {
    content: String,
}

struct CachedMission {
    value: MissionNarrative,
    inserted_at: Instant,
}

pub struct OllamaService {
    client: Client,
    base_url: String,
    model: String,
    semaphore: Arc<Semaphore>,
    cache: Arc<Mutex<HashMap<String, CachedMission>>>,
    rate_window: Arc<Mutex<Vec<Instant>>>,
}

impl OllamaService {
    pub fn new(base_url: String, model: String, timeout_secs: u64, max_concurrent: usize) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(timeout_secs.max(3)))
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            client,
            base_url: base_url.trim_end_matches('/').to_string(),
            model,
            semaphore: Arc::new(Semaphore::new(max_concurrent.max(1))),
            cache: Arc::new(Mutex::new(HashMap::new())),
            rate_window: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn model_name(&self) -> &str {
        &self.model
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Quick non-blocking reachability check against local Ollama `/api/tags`.
    pub async fn is_available(&self) -> bool {
        let url = format!("{}/api/tags", self.base_url);
        let res = tokio::time::timeout(Duration::from_secs(2), self.client.get(url).send()).await;
        matches!(res, Ok(Ok(r)) if r.status().is_success())
    }

    async fn check_rate_limit(&self) -> bool {
        let mut window = self.rate_window.lock().await;
        let now = Instant::now();
        window.retain(|t| now.duration_since(*t) < Duration::from_secs(60));
        if window.len() >= 25 {
            return false;
        }
        window.push(now);
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn generate_mission_narrative(
        &self,
        mode: GameMode,
        difficulty: u8,
        wave: u32,
        player_count: usize,
        puzzle_kinds: &[PuzzleKind],
        seed: u64,
        cache_key: &str,
    ) -> MissionNarrative {
        // 1. Check short-lived cache (10 minutes)
        {
            let mut cache = self.cache.lock().await;
            if let Some(entry) = cache.get(cache_key) {
                if entry.inserted_at.elapsed() < Duration::from_secs(600) {
                    return entry.value.clone();
                }
            }
            cache.retain(|_, v| v.inserted_at.elapsed() < Duration::from_secs(600));
        }

        if !self.check_rate_limit().await {
            tracing::warn!("Local Ollama rate limit reached; using procedural mission generator");
            return generate_procedural_mission(mode, difficulty, wave, puzzle_kinds, seed);
        }

        let Ok(_permit) = self.semaphore.acquire().await else {
            return generate_procedural_mission(mode, difficulty, wave, puzzle_kinds, seed);
        };

        let kinds_list: Vec<String> = puzzle_kinds.iter().map(|k| format!("{k:?}")).collect();
        let system_msg = "You are the ship AI director for SIGNAL LOST, a cooperative sci-fi survival game. Output strict JSON matching the requested schema.";
        let user_msg = format!(
            "Create a concise, atmospheric mission briefing for mode={:?}, difficulty={}/5, wave={}, crew_size={}. \
             The vessel USCSS Aetheris has 6 rooms (Command Center, Engineering, Oxygen Control, Laboratory, Medical Bay, Communications). \
             Provide 3-4 clear objectives and {} short puzzle_titles matching these puzzle types in order: {}.",
            mode,
            difficulty,
            wave,
            player_count,
            puzzle_kinds.len(),
            kinds_list.join(", ")
        );

        let schema = json!({
            "type": "object",
            "properties": {
                "title": { "type": "string" },
                "story": { "type": "string" },
                "npc_dialogue": { "type": "string" },
                "objectives": {
                    "type": "array",
                    "items": { "type": "string" }
                },
                "puzzle_titles": {
                    "type": "array",
                    "items": { "type": "string" }
                },
                "dynamic_event_title": { "type": "string" },
                "dynamic_event_message": { "type": "string" }
            },
            "required": [
                "title",
                "story",
                "npc_dialogue",
                "objectives",
                "puzzle_titles",
                "dynamic_event_title",
                "dynamic_event_message"
            ]
        });

        let endpoint = format!("{}/api/chat", self.base_url);
        let body = json!({
            "model": self.model,
            "messages": [
                { "role": "system", "content": system_msg },
                { "role": "user", "content": user_msg }
            ],
            "stream": false,
            "options": {
                "num_ctx": 2048,
                "temperature": 0.7
            },
            "format": schema
        });

        // Limited retry (max 2 attempts); immediately fall back to procedural generator on error/timeout
        for attempt in 1..=2 {
            match self.client.post(&endpoint).json(&body).send().await {
                Ok(resp) if resp.status().is_success() => {
                    if let Ok(raw_val) = resp.json::<serde_json::Value>().await {
                        if let Some(parsed) = Self::extract_mission_json(&raw_val) {
                            let mut candidate = MissionNarrative {
                                title: parsed.title.chars().take(120).collect(),
                                story: parsed.story.chars().take(500).collect(),
                                npc_dialogue: parsed.npc_dialogue.chars().take(280).collect(),
                                objectives: parsed
                                    .objectives
                                    .into_iter()
                                    .filter(|s| !s.trim().is_empty())
                                    .take(5)
                                    .collect(),
                                puzzle_titles: parsed
                                    .puzzle_titles
                                    .into_iter()
                                    .filter(|s| !s.trim().is_empty())
                                    .take(puzzle_kinds.len())
                                    .collect(),
                                dynamic_event_title: parsed
                                    .dynamic_event_title
                                    .chars()
                                    .take(80)
                                    .collect(),
                                dynamic_event_message: parsed
                                    .dynamic_event_message
                                    .chars()
                                    .take(240)
                                    .collect(),
                                source: NarrativeSource::Ollama,
                                model_name: Some(self.model.clone()),
                            };

                            // Pad puzzle titles from procedural defaults if LLM returned fewer items
                            if candidate.puzzle_titles.len() < puzzle_kinds.len() {
                                let fallback = generate_procedural_mission(
                                    mode,
                                    difficulty,
                                    wave,
                                    puzzle_kinds,
                                    seed,
                                );
                                for idx in candidate.puzzle_titles.len()..puzzle_kinds.len() {
                                    if let Some(t) = fallback.puzzle_titles.get(idx) {
                                        candidate.puzzle_titles.push(t.clone());
                                    }
                                }
                            }

                            if validate_mission_narrative(&candidate, puzzle_kinds.len()).is_ok() {
                                let mut cache = self.cache.lock().await;
                                cache.insert(
                                    cache_key.to_string(),
                                    CachedMission {
                                        value: candidate.clone(),
                                        inserted_at: Instant::now(),
                                    },
                                );
                                return candidate;
                            }
                            tracing::warn!(attempt, "Ollama mission output failed validation");
                        }
                    }
                }
                Ok(resp) => {
                    tracing::warn!(status = %resp.status(), attempt, "Ollama /api/chat returned non-200");
                }
                Err(err) => {
                    tracing::info!(error = %err, attempt, "Local Ollama unavailable; falling back to procedural generator");
                    break; // Connection refused / unavailable -> fall back immediately without stalling
                }
            }
        }

        generate_procedural_mission(mode, difficulty, wave, puzzle_kinds, seed)
    }

    pub async fn generate_contextual_hint(
        &self,
        puzzle_title: &str,
        puzzle_description: &str,
        clue_summary: &str,
    ) -> HintPayload {
        if !self.check_rate_limit().await {
            return HintPayload {
                hint: generate_procedural_hint(puzzle_title, clue_summary),
                source: NarrativeSource::Procedural,
                model_name: None,
            };
        }

        let Ok(_permit) = self.semaphore.acquire().await else {
            return HintPayload {
                hint: generate_procedural_hint(puzzle_title, clue_summary),
                source: NarrativeSource::Procedural,
                model_name: None,
            };
        };

        let endpoint = format!("{}/api/chat", self.base_url);
        let prompt = format!(
            "Give a concise 1-sentence tactical hint (guiding which crew roles must coordinate without revealing exact numbers) for puzzle '{puzzle_title}': '{puzzle_description}'. Context: '{clue_summary}'."
        );

        let body = json!({
            "model": self.model,
            "messages": [
                { "role": "system", "content": "Respond with valid JSON matching {\"hint\": string}." },
                { "role": "user", "content": prompt }
            ],
            "stream": false,
            "options": { "num_ctx": 1024, "temperature": 0.5 },
            "format": {
                "type": "object",
                "properties": {
                    "hint": { "type": "string" }
                },
                "required": ["hint"]
            }
        });

        if let Ok(resp) = self.client.post(&endpoint).json(&body).send().await {
            if resp.status().is_success() {
                if let Ok(envelope) = resp.json::<OllamaChatEnvelope>().await {
                    if let Some(msg) = envelope.message {
                        if let Ok(parsed) = serde_json::from_str::<OllamaHintOutput>(&msg.content) {
                            if !parsed.hint.trim().is_empty() {
                                return HintPayload {
                                    hint: parsed.hint.chars().take(240).collect(),
                                    source: NarrativeSource::Ollama,
                                    model_name: Some(self.model.clone()),
                                };
                            }
                        }
                    }
                }
            }
        }

        HintPayload {
            hint: generate_procedural_hint(puzzle_title, clue_summary),
            source: NarrativeSource::Procedural,
            model_name: None,
        }
    }

    pub fn extract_mission_json(raw: &serde_json::Value) -> Option<OllamaMissionOutput> {
        let content = raw.pointer("/message/content").and_then(|t| t.as_str())?;
        serde_json::from_str::<OllamaMissionOutput>(content).ok()
    }
}
