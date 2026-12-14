use rand::{rngs::StdRng, Rng, SeedableRng};
use serde::{Deserialize, Serialize};

use crate::models::{GameMode, NarrativeSource, PuzzleKind};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissionNarrative {
    pub title: String,
    pub story: String,
    pub npc_dialogue: String,
    pub objectives: Vec<String>,
    pub puzzle_titles: Vec<String>,
    pub dynamic_event_title: String,
    pub dynamic_event_message: String,
    pub source: NarrativeSource,
    pub model_name: Option<String>,
}

const SECTORS: &[&str] = &[
    "Kepler-442 Drift",
    "Vela Pulsar Corridor",
    "Tau Ceti Shadow",
    "Eridani Debris Belt",
    "Cygnus Rift",
];

const CRISES: &[(&str, &str)] = &[
    (
        "Subspace EMP Surge",
        "An electromagnetic pulse knocked out the primary power bus and scrambled bulkhead telemetry.",
    ),
    (
        "Micro-Meteoroid Cascade",
        "High-velocity debris punctured auxiliary relays and destabilized cabin O2 distribution.",
    ),
    (
        "Cryo-Core Oscillation",
        "Thermal runaway in the aft reactor forced an automated quarantine lock across deck labs.",
    ),
    (
        "Magnetar Static Storm",
        "Intense magnetar radiation drowned long-range comms and tripped emergency circuit breakers.",
    ),
];

const NPC_LINES: &[&str] = &[
    "AETHERIS MONITOR: \"Primary telemetry fragmented. Crew terminals hold isolated diagnostics — communicate and restore life support!\"",
    "AETHERIS MONITOR: \"Oxygen scrubbers are losing pressure. Cross-reference your private role logs to stabilize each deck.\"",
    "AETHERIS MONITOR: \"Emergency lockdown engaged! Coordinate Engineering, Laboratory, and Communications before hull collapse.\"",
];

const UNEXPECTED_EVENTS: &[(&str, &str)] = &[
    (
        "Solar Micro-Surge",
        "Secondary radiation spike overloaded Engineering conduits — check power reserves!",
    ),
    (
        "Bulkhead Seal Rupture",
        "Pressure drop rattled the forward corridor and damaged a deck bulkhead.",
    ),
    (
        "Subspace Echo Spike",
        "Ghost harmonics disrupted the Communications relay and drained capacitor banks.",
    ),
    (
        "Coolant Valve Lock",
        "Thermal backpressure jammed an Engineering interlock — repair damaged doors to pass!",
    ),
];

/// Validates both Ollama-generated and procedural mission narratives uniformly.
pub fn validate_mission_narrative(
    narrative: &MissionNarrative,
    expected_puzzle_count: usize,
) -> Result<(), String> {
    if narrative.title.trim().len() < 4 {
        return Err("Mission title is too short".to_string());
    }
    if narrative.story.trim().len() < 20 {
        return Err("Mission story is too short".to_string());
    }
    if narrative.npc_dialogue.trim().is_empty() {
        return Err("NPC dialogue cannot be empty".to_string());
    }
    if narrative.objectives.is_empty() {
        return Err("Mission must have at least one objective".to_string());
    }
    if narrative.puzzle_titles.len() < expected_puzzle_count {
        return Err("Insufficient puzzle titles for mission templates".to_string());
    }
    if narrative.dynamic_event_title.trim().is_empty()
        || narrative.dynamic_event_message.trim().is_empty()
    {
        return Err("Dynamic event must include title and message".to_string());
    }
    Ok(())
}

pub fn default_puzzle_title(kind: PuzzleKind, rng: &mut StdRng) -> String {
    let options: &[&str] = match kind {
        PuzzleKind::ElectricalCircuit => &[
            "Main Bus Circuit Repair",
            "Plasma Breaker Balancing",
            "Forward Grid Isolation",
        ],
        PuzzleKind::PasswordDecoding => &[
            "Quarantine Cipher Override",
            "Encrypted Bulkhead Lock",
            "Command Key Decryption",
        ],
        PuzzleKind::OxygenDistribution => &[
            "Life Support Valve Balancing",
            "Deck O2 Pressure Routing",
            "Scrubber Manifold Calibration",
        ],
        PuzzleKind::SignalFrequency => &[
            "Deep-Space Beacon Alignment",
            "Subspace Carrier Lock",
            "Distress Array Tuning",
        ],
        PuzzleKind::EmergencyPower => &[
            "Auxiliary Reactor Cold-Boot",
            "Emergency Core Ignition",
            "Backup Turbine Sequence",
        ],
        PuzzleKind::ScientificPattern => &[
            "Quantum Anomaly Calibration",
            "Telemetry Drift Pattern",
            "Radiation Harmonic Lock",
        ],
        PuzzleKind::PanelSync => &[
            "Dual-Key Bridge Override",
            "Synchronized Distress Launch",
            "Crew Safety Interlock",
        ],
    };
    options[rng.gen_range(0..options.len())].to_string()
}

/// Deterministic seeded procedural mission generator used whenever local Ollama AI is unavailable.
/// Produces valid, solvable mission configurations without claiming to be an LLM.
pub fn generate_procedural_mission(
    mode: GameMode,
    difficulty: u8,
    wave: u32,
    puzzle_kinds: &[PuzzleKind],
    seed: u64,
) -> MissionNarrative {
    let mut rng = StdRng::seed_from_u64(seed);
    let sector = SECTORS[rng.gen_range(0..SECTORS.len())];
    let (crisis_name, crisis_desc) = CRISES[rng.gen_range(0..CRISES.len())];
    let npc = NPC_LINES[rng.gen_range(0..NPC_LINES.len())];
    let (evt_title, evt_msg) = UNEXPECTED_EVENTS[rng.gen_range(0..UNEXPECTED_EVENTS.len())];

    let title = match mode {
        GameMode::Cooperative => format!("{crisis_name} — {sector}"),
        GameMode::Survival => format!("Endless Drift Wave {wave}: {crisis_name}"),
        GameMode::Daily => format!("Daily Directive ({sector}): {crisis_name}"),
    };

    let story = format!(
        "Operating in {sector} (Threat Level {difficulty}/5): {crisis_desc} Work with your crew to share private role diagnostics and stabilize every compromised subsystem before oxygen depletes."
    );

    let objectives = match mode {
        GameMode::Cooperative | GameMode::Daily => vec![
            "Restore Engineering bus & emergency power subsystems".to_string(),
            "Balance Oxygen Control reserves across active decks".to_string(),
            "Decode Laboratory telemetry & lock the Communications beacon".to_string(),
            "Execute synchronized Command Center override".to_string(),
        ],
        GameMode::Survival => vec![
            format!("Clear all Wave {wave} emergency repairs before timer expiry"),
            "Keep oxygen and hull integrity above critical thresholds".to_string(),
        ],
    };

    let puzzle_titles = puzzle_kinds
        .iter()
        .map(|k| default_puzzle_title(*k, &mut rng))
        .collect();

    MissionNarrative {
        title,
        story,
        npc_dialogue: npc.to_string(),
        objectives,
        puzzle_titles,
        dynamic_event_title: evt_title.to_string(),
        dynamic_event_message: evt_msg.to_string(),
        source: NarrativeSource::Procedural,
        model_name: None,
    }
}

pub fn generate_procedural_hint(puzzle_title: &str, clue_summary: &str) -> String {
    if clue_summary.trim().is_empty() {
        format!(
            "Procedural Relay: Inspect the '{puzzle_title}' console in its assigned room and verify requirements with your crew."
        )
    } else {
        format!("Procedural Relay: For '{puzzle_title}', share private crew logs ({clue_summary}).")
    }
}
