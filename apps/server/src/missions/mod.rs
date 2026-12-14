use chrono::{Datelike, Utc};
use uuid::Uuid;

use crate::{
    models::{
        DoorState, GameMode, MissionPublicView, NarrativeSource, PlayerRole, PuzzleKind,
        RoleBriefing, ShipResources, ShipRoomId,
    },
    procedural::MissionNarrative,
    puzzles::{build_puzzle_from_template, PuzzleInstance},
};

#[derive(Debug, Clone)]
pub struct MissionState {
    pub mission_id: Uuid,
    pub title: String,
    pub story: String,
    pub npc_dialogue: String,
    pub mode: GameMode,
    pub difficulty: u8,
    pub wave: u32,
    pub ai_source: NarrativeSource,
    pub ai_model: Option<String>,
    pub daily_challenge_id: Option<Uuid>,
    pub objectives: Vec<String>,
    pub time_remaining_secs: u64,
    pub total_duration_secs: u64,
    pub resources: ShipResources,
    pub doors: Vec<DoorState>,
    pub puzzles: Vec<PuzzleInstance>,
    pub hints_remaining: u32,
    pub score: i32,
    pub dynamic_event_title: String,
    pub dynamic_event_message: String,
    pub dynamic_event_triggered: bool,
}

impl MissionState {
    pub fn to_public_view(&self) -> MissionPublicView {
        MissionPublicView {
            mission_id: self.mission_id,
            title: self.title.clone(),
            story: self.story.clone(),
            npc_dialogue: self.npc_dialogue.clone(),
            mode: self.mode,
            difficulty: self.difficulty,
            wave: self.wave,
            ai_source: self.ai_source,
            ai_model: self.ai_model.clone(),
            objectives: self.objectives.clone(),
            time_remaining_secs: self.time_remaining_secs,
            total_duration_secs: self.total_duration_secs,
            resources: self.resources.clone(),
            doors: self.doors.clone(),
            puzzles: self.puzzles.iter().map(|p| p.to_public_view()).collect(),
            hints_remaining: self.hints_remaining,
            score: self.score,
        }
    }
}

pub fn puzzle_kinds_for_mode(mode: GameMode, wave: u32) -> Vec<PuzzleKind> {
    match mode {
        GameMode::Cooperative => vec![
            PuzzleKind::ElectricalCircuit,
            PuzzleKind::OxygenDistribution,
            PuzzleKind::PasswordDecoding,
            PuzzleKind::SignalFrequency,
            PuzzleKind::PanelSync,
        ],
        GameMode::Survival => {
            if wave % 2 == 1 {
                vec![
                    PuzzleKind::EmergencyPower,
                    PuzzleKind::OxygenDistribution,
                    PuzzleKind::ScientificPattern,
                    PuzzleKind::SignalFrequency,
                ]
            } else {
                vec![
                    PuzzleKind::ElectricalCircuit,
                    PuzzleKind::PasswordDecoding,
                    PuzzleKind::OxygenDistribution,
                    PuzzleKind::PanelSync,
                ]
            }
        }
        GameMode::Daily => vec![
            PuzzleKind::ElectricalCircuit,
            PuzzleKind::OxygenDistribution,
            PuzzleKind::ScientificPattern,
            PuzzleKind::SignalFrequency,
            PuzzleKind::PanelSync,
        ],
    }
}

pub fn default_ship_doors() -> Vec<DoorState> {
    vec![
        DoorState {
            id: "door-cmd-eng".to_string(),
            from_room: ShipRoomId::CommandCenter,
            to_room: ShipRoomId::Engineering,
            is_locked: false,
            is_damaged: false,
        },
        DoorState {
            id: "door-cmd-oxy".to_string(),
            from_room: ShipRoomId::CommandCenter,
            to_room: ShipRoomId::OxygenControl,
            is_locked: false,
            is_damaged: false,
        },
        DoorState {
            id: "door-cmd-lab".to_string(),
            from_room: ShipRoomId::CommandCenter,
            to_room: ShipRoomId::Laboratory,
            is_locked: false,
            is_damaged: false,
        },
        DoorState {
            id: "door-cmd-med".to_string(),
            from_room: ShipRoomId::CommandCenter,
            to_room: ShipRoomId::MedicalBay,
            is_locked: false,
            is_damaged: false,
        },
        DoorState {
            id: "door-cmd-com".to_string(),
            from_room: ShipRoomId::CommandCenter,
            to_room: ShipRoomId::Communications,
            is_locked: false,
            is_damaged: false,
        },
    ]
}

#[allow(clippy::too_many_arguments)]
pub fn build_mission_state(
    mode: GameMode,
    difficulty: u8,
    wave: u32,
    duration_secs: u64,
    active_roles: &[PlayerRole],
    narrative: MissionNarrative,
    seed: u64,
    daily_challenge_id: Option<Uuid>,
) -> MissionState {
    let kinds = puzzle_kinds_for_mode(mode, wave);
    let puzzles = kinds
        .iter()
        .enumerate()
        .map(|(idx, kind)| {
            let custom_title = narrative.puzzle_titles.get(idx).cloned();
            build_puzzle_from_template(
                *kind,
                seed.wrapping_add((idx as u64) * 7919 + (wave as u64) * 104729),
                difficulty,
                active_roles,
                custom_title,
            )
        })
        .collect();

    let effective_duration = match mode {
        GameMode::Survival => duration_secs
            .saturating_sub((wave.saturating_sub(1) as u64) * 25)
            .max(120),
        _ => duration_secs,
    };

    MissionState {
        mission_id: Uuid::new_v4(),
        title: narrative.title,
        story: narrative.story,
        npc_dialogue: narrative.npc_dialogue,
        mode,
        difficulty,
        wave,
        ai_source: narrative.source,
        ai_model: narrative.model_name,
        daily_challenge_id,
        objectives: narrative.objectives,
        time_remaining_secs: effective_duration,
        total_duration_secs: effective_duration,
        resources: ShipResources::default_for_difficulty(difficulty),
        doors: default_ship_doors(),
        puzzles,
        hints_remaining: 3,
        score: 0,
        dynamic_event_title: narrative.dynamic_event_title,
        dynamic_event_message: narrative.dynamic_event_message,
        dynamic_event_triggered: false,
    }
}

pub fn daily_seed_for_today() -> u64 {
    let date = Utc::now().date_naive();
    let days = date.num_days_from_ce() as u64;
    days.wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407)
}

pub fn build_role_briefing(role: PlayerRole) -> RoleBriefing {
    match role {
        PlayerRole::Captain => RoleBriefing {
            role,
            title: "Ship Captain".to_string(),
            capabilities: vec![
                "Full deck tactical map & bulkhead telemetry".to_string(),
                "Mission authorization & Dual-Key Bridge Override".to_string(),
                "Receives reactor ignition & shorted coil logs".to_string(),
            ],
            special_intel: "Command codes and hazard alerts route directly to your private terminal. Coordinate the crew across rooms.".to_string(),
            map_overview: Some("Bridge hub connects directly to Engineering (NW), Oxygen Control (SW), Laboratory (NE), Medical Bay (E), and Communications (SE).".to_string()),
        },
        PlayerRole::Engineer => RoleBriefing {
            role,
            title: "Chief Engineer".to_string(),
            capabilities: vec![
                "Circuit breaker & reactor cold-boot repair".to_string(),
                "Damaged bulkhead door repair".to_string(),
                "Receives sensor calibration bias logs".to_string(),
            ],
            special_intel: "You can repair damaged doors faster and operate high-voltage Engineering consoles safely.".to_string(),
            map_overview: None,
        },
        PlayerRole::Scientist => RoleBriefing {
            role,
            title: "Lead Scientist".to_string(),
            capabilities: vec![
                "Quarantine cipher & pattern analysis".to_string(),
                "Laboratory console clearance".to_string(),
                "Receives signal modulation & cipher prefix".to_string(),
            ],
            special_intel: "Combine your Laboratory readings with Engineering and Comms data to break locks.".to_string(),
            map_overview: None,
        },
        PlayerRole::Medic => RoleBriefing {
            role,
            title: "Chief Medical Officer".to_string(),
            capabilities: vec![
                "Crew vitals monitoring & O2 demand telemetry".to_string(),
                "Emergency resuscitation & Medical Bay stabilization".to_string(),
                "Receives life-support pressure targets".to_string(),
            ],
            special_intel: "Keep crew oxygen & health balanced by relaying exact Life Support percentages.".to_string(),
            map_overview: None,
        },
        PlayerRole::CommsSpecialist => RoleBriefing {
            role,
            title: "Communications Specialist".to_string(),
            capabilities: vec![
                "Subspace carrier frequency decoding".to_string(),
                "Ship AI relay & transmission log access".to_string(),
                "Receives beacon frequency & cipher suffix".to_string(),
            ],
            special_intel: "Deep-space transmissions contain the carrier lock and second half of override codes.".to_string(),
            map_overview: None,
        },
    }
}
