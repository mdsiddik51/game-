use rand::{rngs::StdRng, Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::models::{
    PlayerRole, PrivateClue, PuzzleKind, PuzzlePublicView, PuzzleStatus, ShipRoomId,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PuzzleSolution {
    ElectricalCircuit {
        switches: Vec<bool>,
    },
    PasswordDecoding {
        code: String,
    },
    OxygenDistribution {
        valves: [i32; 3],
    },
    SignalFrequency {
        frequency: i32,
        modulation: String,
        phase: i32,
    },
    EmergencyPower {
        sequence: Vec<String>,
    },
    ScientificPattern {
        values: [i32; 2],
    },
    PanelSync {
        required_syncs: usize,
        confirm_word: String,
    },
}

#[derive(Debug, Clone)]
pub struct PuzzleInstance {
    pub id: String,
    pub kind: PuzzleKind,
    pub title: String,
    pub description: String,
    pub ship_room: ShipRoomId,
    pub allowed_roles: Vec<PlayerRole>,
    pub requires_sync: bool,
    pub status: PuzzleStatus,
    pub attempts: u32,
    pub max_attempts: u32,
    pub public_config: Value,
    pub solution: PuzzleSolution,
    pub clues: Vec<PrivateClue>,
    pub synced_players: Vec<Uuid>,
    pub solved_by: Option<Uuid>,
}

impl PuzzleInstance {
    pub fn to_public_view(&self) -> PuzzlePublicView {
        PuzzlePublicView {
            id: self.id.clone(),
            kind: self.kind,
            title: self.title.clone(),
            description: self.description.clone(),
            ship_room: self.ship_room,
            allowed_roles: self.allowed_roles.clone(),
            requires_sync: self.requires_sync,
            status: self.status,
            attempts: self.attempts,
            max_attempts: self.max_attempts,
            public_config: self.public_config.clone(),
            synced_players: self.synced_players.clone(),
            solved_by: self.solved_by,
        }
    }

    pub fn validate_answer(&self, answer: &Value) -> Result<(), String> {
        match &self.solution {
            PuzzleSolution::ElectricalCircuit { switches } => {
                let submitted = answer
                    .get("switches")
                    .and_then(|v| v.as_array())
                    .ok_or_else(|| "Expected { switches: boolean[] }".to_string())?;
                if submitted.len() != switches.len() {
                    return Err(format!("Expected {} breaker states", switches.len()));
                }
                let parsed: Vec<bool> = submitted
                    .iter()
                    .map(|b| b.as_bool())
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| "All breaker states must be booleans".to_string())?;
                if &parsed == switches {
                    Ok(())
                } else {
                    Err(
                        "Breaker load mismatch — check the shorted coil clue with your crew"
                            .to_string(),
                    )
                }
            }
            PuzzleSolution::PasswordDecoding { code } => {
                let submitted = answer
                    .get("code")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_ascii_uppercase())
                    .ok_or_else(|| "Expected { code: string }".to_string())?;
                if submitted == *code {
                    Ok(())
                } else {
                    Err("Invalid override cipher — combine both crew halves".to_string())
                }
            }
            PuzzleSolution::OxygenDistribution { valves } => {
                let arr = answer
                    .get("valves")
                    .and_then(|v| v.as_array())
                    .ok_or_else(|| "Expected { valves: [number, number, number] }".to_string())?;
                if arr.len() != 3 {
                    return Err("Expected 3 sector valve percentages".to_string());
                }
                let nums: Vec<i64> = arr
                    .iter()
                    .map(|v| v.as_i64())
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| "Valve percentages must be integers".to_string())?;
                if nums[0] + nums[1] + nums[2] != 100 {
                    return Err("Total oxygen allocation must equal 100%".to_string());
                }
                if nums[0] == valves[0] as i64
                    && nums[1] == valves[1] as i64
                    && nums[2] == valves[2] as i64
                {
                    Ok(())
                } else {
                    Err("Sector pressure ratios do not match Life Support telemetry".to_string())
                }
            }
            PuzzleSolution::SignalFrequency {
                frequency,
                modulation,
                phase,
            } => {
                let sub_freq = answer
                    .get("frequency")
                    .and_then(|v| v.as_i64())
                    .ok_or_else(|| "Expected integer frequency".to_string())?;
                let sub_mod = answer
                    .get("modulation")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_ascii_uppercase())
                    .ok_or_else(|| "Expected modulation string".to_string())?;
                let sub_phase = answer
                    .get("phase")
                    .and_then(|v| v.as_i64())
                    .ok_or_else(|| "Expected integer phase".to_string())?;

                if sub_freq == *frequency as i64
                    && sub_mod == *modulation
                    && sub_phase == *phase as i64
                {
                    Ok(())
                } else {
                    Err("Carrier lock failed — verify frequency, modulation, and phase".to_string())
                }
            }
            PuzzleSolution::EmergencyPower { sequence } => {
                let arr = answer
                    .get("sequence")
                    .and_then(|v| v.as_array())
                    .ok_or_else(|| "Expected { sequence: string[] }".to_string())?;
                let parsed: Vec<String> = arr
                    .iter()
                    .map(|v| v.as_str().map(|s| s.trim().to_ascii_uppercase()))
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| "Sequence entries must be node IDs".to_string())?;
                if &parsed == sequence {
                    Ok(())
                } else {
                    Err(
                        "Reactor boot order rejected — confirm ignition order with the Captain"
                            .to_string(),
                    )
                }
            }
            PuzzleSolution::ScientificPattern { values } => {
                let arr = answer
                    .get("values")
                    .and_then(|v| v.as_array())
                    .ok_or_else(|| "Expected { values: [number, number] }".to_string())?;
                if arr.len() != 2 {
                    return Err("Expected 2 calibrated sequence numbers".to_string());
                }
                let v0 = arr[0]
                    .as_i64()
                    .ok_or_else(|| "Values must be integers".to_string())?;
                let v1 = arr[1]
                    .as_i64()
                    .ok_or_else(|| "Values must be integers".to_string())?;
                if v0 == values[0] as i64 && v1 == values[1] as i64 {
                    Ok(())
                } else {
                    Err(
                        "Quantum pattern mismatch — apply the Engineering calibration bias"
                            .to_string(),
                    )
                }
            }
            PuzzleSolution::PanelSync {
                required_syncs,
                confirm_word,
            } => {
                if self.synced_players.len() < *required_syncs {
                    return Err(format!(
                        "Requires {} crew members holding Panel Sync simultaneously (currently {})",
                        required_syncs,
                        self.synced_players.len()
                    ));
                }
                let word = answer
                    .get("confirm_word")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_ascii_uppercase())
                    .unwrap_or_default();
                if word == *confirm_word {
                    Ok(())
                } else {
                    Err(format!(
                        "Enter launch confirmation code '{confirm_word}' while crew holds sync"
                    ))
                }
            }
        }
    }
}

fn pick_role(active_roles: &[PlayerRole], preferred: &[PlayerRole]) -> PlayerRole {
    for r in preferred {
        if active_roles.contains(r) {
            return *r;
        }
    }
    active_roles[0]
}

/// Generates a deterministic, valid puzzle from a template kind and seed.
/// AI story/hints enrich flavor, while deterministic templates own the solution.
pub fn build_puzzle_from_template(
    kind: PuzzleKind,
    seed: u64,
    difficulty: u8,
    active_roles: &[PlayerRole],
    custom_title: Option<String>,
) -> PuzzleInstance {
    let mut rng = StdRng::seed_from_u64(seed ^ ((kind as u64 + 1) * 0x9E37_79B9));
    let max_attempts = (7_u32).saturating_sub(difficulty as u32).max(3);

    match kind {
        PuzzleKind::ElectricalCircuit => {
            let amps = [8_i32, 6, 10, 4];
            let patterns: [([bool; 4], usize); 4] = [
                ([true, false, true, true], 1), // 8+10+4=22, B shorted
                ([false, true, true, true], 0), // 6+10+4=20, A shorted
                ([true, true, false, true], 2), // 8+6+4=18, C shorted
                ([true, true, true, false], 3), // 8+6+10=24, D shorted
            ];
            let (switches, shorted_idx) = patterns[rng.gen_range(0..patterns.len())];
            let labels = ["A", "B", "C", "D"];
            let target_amps: i32 = amps
                .iter()
                .zip(switches.iter())
                .filter(|(_, on)| **on)
                .map(|(a, _)| *a)
                .sum();
            let clue_role = pick_role(
                active_roles,
                &[
                    PlayerRole::Captain,
                    PlayerRole::Scientist,
                    PlayerRole::Engineer,
                ],
            );
            let id = format!("puz-elec-{}", seed % 10000);
            PuzzleInstance {
                id: id.clone(),
                kind,
                title: custom_title.unwrap_or_else(|| "Main Bus Circuit Repair".to_string()),
                description: format!(
                    "Engage breakers in Engineering to supply exactly {target_amps}A without tripping the damaged coil."
                ),
                ship_room: ShipRoomId::Engineering,
                allowed_roles: vec![PlayerRole::Engineer, PlayerRole::Captain],
                requires_sync: false,
                status: PuzzleStatus::Active,
                attempts: 0,
                max_attempts,
                public_config: json!({
                    "target_amps": target_amps,
                    "breakers": [
                        { "id": "A", "amps": amps[0] },
                        { "id": "B", "amps": amps[1] },
                        { "id": "C", "amps": amps[2] },
                        { "id": "D", "amps": amps[3] }
                    ]
                }),
                solution: PuzzleSolution::ElectricalCircuit {
                    switches: switches.to_vec(),
                },
                clues: vec![PrivateClue {
                    id: format!("clue-{id}"),
                    puzzle_id: id,
                    target_role: clue_role,
                    title: "Shorted Coil Diagnostic".to_string(),
                    content: format!(
                        "Thermal scan shows Breaker {} has a melted plasma coil. Tell Engineering to leave Breaker {} OFF and sum {}A.",
                        labels[shorted_idx], labels[shorted_idx], target_amps
                    ),
                    hint_code: format!("LEAVE_{}_OFF", labels[shorted_idx]),
                }],
                synced_players: Vec::new(),
                solved_by: None,
            }
        }
        PuzzleKind::PasswordDecoding => {
            let p1 = rng.gen_range(12..98);
            let p2 = rng.gen_range(12..98);
            let code = format!("{p1:02}{p2:02}");
            let role_a = pick_role(active_roles, &[PlayerRole::Scientist, PlayerRole::Captain]);
            let role_b = pick_role(
                active_roles,
                &[
                    PlayerRole::CommsSpecialist,
                    PlayerRole::Captain,
                    PlayerRole::Engineer,
                ],
            );
            let id = format!("puz-pass-{}", seed % 10000);
            PuzzleInstance {
                id: id.clone(),
                kind,
                title: custom_title.unwrap_or_else(|| "Quarantine Cipher Override".to_string()),
                description: "Enter the 4-digit command authorization cipher in the Laboratory."
                    .to_string(),
                ship_room: ShipRoomId::Laboratory,
                allowed_roles: vec![
                    PlayerRole::Scientist,
                    PlayerRole::Captain,
                    PlayerRole::CommsSpecialist,
                ],
                requires_sync: false,
                status: PuzzleStatus::Active,
                attempts: 0,
                max_attempts,
                public_config: json!({
                    "code_length": 4,
                    "format": "4-digit numeric authorization PIN"
                }),
                solution: PuzzleSolution::PasswordDecoding { code: code.clone() },
                clues: vec![
                    PrivateClue {
                        id: format!("clue-{id}-a"),
                        puzzle_id: id.clone(),
                        target_role: role_a,
                        title: "Encrypted Key Fragment [ALPHA]".to_string(),
                        content: format!("First two digits of the Quarantine Override: {p1:02}XX"),
                        hint_code: format!("PREFIX_{p1:02}"),
                    },
                    PrivateClue {
                        id: format!("clue-{id}-b"),
                        puzzle_id: id,
                        target_role: role_b,
                        title: "Encrypted Key Fragment [BETA]".to_string(),
                        content: format!("Last two digits of the Quarantine Override: XX{p2:02}"),
                        hint_code: format!("SUFFIX_{p2:02}"),
                    },
                ],
                synced_players: Vec::new(),
                solved_by: None,
            }
        }
        PuzzleKind::OxygenDistribution => {
            let presets = [[45_i32, 35, 20], [40, 30, 30], [50, 25, 25], [35, 40, 25]];
            let valves = presets[rng.gen_range(0..presets.len())];
            let clue_role = pick_role(
                active_roles,
                &[
                    PlayerRole::Medic,
                    PlayerRole::Captain,
                    PlayerRole::Scientist,
                ],
            );
            let id = format!("puz-oxy-{}", seed % 10000);
            PuzzleInstance {
                id: id.clone(),
                kind,
                title: custom_title.unwrap_or_else(|| "Life Support Valve Balancing".to_string()),
                description:
                    "Distribute 100% O2 pressure across Command, Engineering, and Laboratory."
                        .to_string(),
                ship_room: ShipRoomId::OxygenControl,
                allowed_roles: vec![
                    PlayerRole::Engineer,
                    PlayerRole::Medic,
                    PlayerRole::Captain,
                    PlayerRole::Scientist,
                ],
                requires_sync: false,
                status: PuzzleStatus::Active,
                attempts: 0,
                max_attempts,
                public_config: json!({
                    "sectors": ["Command Center", "Engineering", "Laboratory"],
                    "total_percent": 100
                }),
                solution: PuzzleSolution::OxygenDistribution { valves },
                clues: vec![PrivateClue {
                    id: format!("clue-{id}"),
                    puzzle_id: id,
                    target_role: clue_role,
                    title: "Crew Biometric O2 Demand".to_string(),
                    content: format!(
                        "Set O2 valves exactly to Command {}%, Engineering {}%, Laboratory {}%.",
                        valves[0], valves[1], valves[2]
                    ),
                    hint_code: format!("O2_{}_{}_{}", valves[0], valves[1], valves[2]),
                }],
                synced_players: Vec::new(),
                solved_by: None,
            }
        }
        PuzzleKind::SignalFrequency => {
            let frequency = rng.gen_range(210..890);
            let mods = ["AM", "FM", "QAM"];
            let modulation = mods[rng.gen_range(0..mods.len())].to_string();
            let phases = [0, 90, 180, 270];
            let phase = phases[rng.gen_range(0..phases.len())];

            let role_freq = pick_role(
                active_roles,
                &[PlayerRole::CommsSpecialist, PlayerRole::Captain],
            );
            let role_mod = pick_role(active_roles, &[PlayerRole::Scientist, PlayerRole::Engineer]);
            let id = format!("puz-sig-{}", seed % 10000);
            PuzzleInstance {
                id: id.clone(),
                kind,
                title: custom_title.unwrap_or_else(|| "Deep-Space Beacon Alignment".to_string()),
                description:
                    "Align the Communications dish frequency, modulation, and phase angle."
                        .to_string(),
                ship_room: ShipRoomId::Communications,
                allowed_roles: vec![
                    PlayerRole::CommsSpecialist,
                    PlayerRole::Scientist,
                    PlayerRole::Captain,
                ],
                requires_sync: false,
                status: PuzzleStatus::Active,
                attempts: 0,
                max_attempts,
                public_config: json!({
                    "frequency_range": [100, 999],
                    "modulations": ["AM", "FM", "QAM"],
                    "phases": [0, 90, 180, 270]
                }),
                solution: PuzzleSolution::SignalFrequency {
                    frequency,
                    modulation: modulation.clone(),
                    phase,
                },
                clues: vec![
                    PrivateClue {
                        id: format!("clue-{id}-f"),
                        puzzle_id: id.clone(),
                        target_role: role_freq,
                        title: "Subspace Carrier Lock".to_string(),
                        content: format!("Rescue beacon carrier frequency is {frequency} MHz."),
                        hint_code: format!("FREQ_{frequency}"),
                    },
                    PrivateClue {
                        id: format!("clue-{id}-m"),
                        puzzle_id: id,
                        target_role: role_mod,
                        title: "Telemetry Waveform Spec".to_string(),
                        content: format!(
                            "Beacon requires {modulation} modulation at {phase} degree phase."
                        ),
                        hint_code: format!("{modulation}_{phase}"),
                    },
                ],
                synced_players: Vec::new(),
                solved_by: None,
            }
        }
        PuzzleKind::EmergencyPower => {
            let orders = [
                ["N3", "N1", "N4", "N2"],
                ["N2", "N4", "N1", "N3"],
                ["N4", "N2", "N3", "N1"],
            ];
            let chosen = orders[rng.gen_range(0..orders.len())];
            let sequence: Vec<String> = chosen.iter().map(|s| (*s).to_string()).collect();
            let clue_role = pick_role(active_roles, &[PlayerRole::Captain, PlayerRole::Medic]);
            let id = format!("puz-pwr-{}", seed % 10000);
            PuzzleInstance {
                id: id.clone(),
                kind,
                title: custom_title.unwrap_or_else(|| "Auxiliary Reactor Cold-Boot".to_string()),
                description:
                    "Ignite the four auxiliary reactor nodes in exact sequence in Engineering."
                        .to_string(),
                ship_room: ShipRoomId::Engineering,
                allowed_roles: vec![PlayerRole::Engineer, PlayerRole::Captain],
                requires_sync: false,
                status: PuzzleStatus::Active,
                attempts: 0,
                max_attempts,
                public_config: json!({
                    "nodes": ["N1", "N2", "N3", "N4"]
                }),
                solution: PuzzleSolution::EmergencyPower {
                    sequence: sequence.clone(),
                },
                clues: vec![PrivateClue {
                    id: format!("clue-{id}"),
                    puzzle_id: id,
                    target_role: clue_role,
                    title: "Reactor Cold-Boot Sequence".to_string(),
                    content: format!("Ignite reactor nodes in order: {}", sequence.join(" -> ")),
                    hint_code: sequence.join("-"),
                }],
                synced_players: Vec::new(),
                solved_by: None,
            }
        }
        PuzzleKind::ScientificPattern => {
            let start = rng.gen_range(2..6);
            let s = [start, start * 2, start * 4, start * 8];
            let bias = rng.gen_range(2..7);
            let next_vals = [start * 16 + bias, start * 32 + bias];
            let clue_role = pick_role(active_roles, &[PlayerRole::Engineer, PlayerRole::Captain]);
            let id = format!("puz-sci-{}", seed % 10000);
            PuzzleInstance {
                id: id.clone(),
                kind,
                title: custom_title
                    .unwrap_or_else(|| "Quantum Anomaly Pattern Calibration".to_string()),
                description:
                    "Predict the next two telemetry values, adjusted by Engineering's sensor bias."
                        .to_string(),
                ship_room: ShipRoomId::Laboratory,
                allowed_roles: vec![PlayerRole::Scientist, PlayerRole::Engineer],
                requires_sync: false,
                status: PuzzleStatus::Active,
                attempts: 0,
                max_attempts,
                public_config: json!({
                    "sequence": s,
                    "note": "Apply +bias from Engineering sensor log to both next terms"
                }),
                solution: PuzzleSolution::ScientificPattern { values: next_vals },
                clues: vec![PrivateClue {
                    id: format!("clue-{id}"),
                    puzzle_id: id,
                    target_role: clue_role,
                    title: "Sensor Calibration Bias".to_string(),
                    content: format!(
                        "Quantum sensor drift offset is +{bias}. Tell the Scientist to add +{bias} to both predicted values."
                    ),
                    hint_code: format!("BIAS_+{bias}"),
                }],
                synced_players: Vec::new(),
                solved_by: None,
            }
        }
        PuzzleKind::PanelSync => {
            let required_syncs = active_roles.len().clamp(1, 2);
            let words = ["IGNITE", "BEACON", "ESCAPE", "LAUNCH"];
            let confirm_word = words[rng.gen_range(0..words.len())].to_string();
            let clue_role = pick_role(
                active_roles,
                &[PlayerRole::Captain, PlayerRole::CommsSpecialist],
            );
            let id = format!("puz-sync-{}", seed % 10000);
            PuzzleInstance {
                id: id.clone(),
                kind,
                title: custom_title.unwrap_or_else(|| "Dual-Key Bridge Override".to_string()),
                description: format!(
                    "Have {required_syncs} crew members hold Panel Sync simultaneously while submitting the launch code."
                ),
                ship_room: ShipRoomId::CommandCenter,
                allowed_roles: active_roles.to_vec(),
                requires_sync: true,
                status: PuzzleStatus::Active,
                attempts: 0,
                max_attempts,
                public_config: json!({
                    "required_syncs": required_syncs,
                    "instruction": "Hold Sync Lock button, then submit Captain's launch code"
                }),
                solution: PuzzleSolution::PanelSync {
                    required_syncs,
                    confirm_word: confirm_word.clone(),
                },
                clues: vec![PrivateClue {
                    id: format!("clue-{id}"),
                    puzzle_id: id,
                    target_role: clue_role,
                    title: "Bridge Launch Confirmation".to_string(),
                    content: format!(
                        "While {required_syncs} crew hold Panel Sync, enter confirmation word: {confirm_word}"
                    ),
                    hint_code: confirm_word,
                }],
                synced_players: Vec::new(),
                solved_by: None,
            }
        }
    }
}
