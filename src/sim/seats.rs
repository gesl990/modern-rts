//! Match seat configuration for the planned 2–6 participant runtime.
//!
//! This module deliberately contains only lobby/configuration data. The current
//! deterministic simulation still has a two-player runtime; do not treat this
//! registry as evidence that six-seat matches are already playable. Keeping the
//! seat model independent lets lobby, persistence, and provider setup migrate
//! before the simulation and lockstep arrays are replaced.

use serde::{Deserialize, Serialize};

use crate::rules::defs::Faction;

pub const MIN_SEATS: usize = 2;
pub const MAX_SEATS: usize = 6;
pub const MAX_TEAMS: u8 = crate::core::fog::MAX_FOG_TEAMS as u8;

/// A local computer opponent. Network seats are configured separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalOpponent {
    pub faction: Faction,
    pub difficulty: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeatController {
    Human,
    BuiltinAi { difficulty: u8 },
    ExternalAi { provider: String, model: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatSpec {
    /// Stable lobby slot, numbered from zero without gaps.
    pub id: u8,
    /// Alliance identifier. Seats with the same team are allies.
    pub team: u8,
    pub faction: Faction,
    pub controller: SeatController,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeatConfigError {
    SeatCount(usize),
    NonContiguousIds,
    InvalidTeam { seat: u8, team: u8 },
    OnlyOneTeam,
    InvalidDifficulty { seat: u8, difficulty: u8 },
    EmptyProvider { seat: u8 },
    EmptyModel { seat: u8 },
}

impl std::fmt::Display for SeatConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SeatCount(n) => write!(f, "seat count {n} is outside {MIN_SEATS}..={MAX_SEATS}"),
            Self::NonContiguousIds => write!(f, "seat ids must be unique and contiguous from zero"),
            Self::InvalidTeam { seat, team } => write!(f, "seat {seat} has invalid team {team}"),
            Self::OnlyOneTeam => write!(f, "a match must contain at least two opposing teams"),
            Self::InvalidDifficulty { seat, difficulty } => write!(f, "seat {seat} has unsupported AI difficulty {difficulty}"),
            Self::EmptyProvider { seat } => write!(f, "seat {seat} has an empty external AI provider"),
            Self::EmptyModel { seat } => write!(f, "seat {seat} has an empty external AI model"),
        }
    }
}

impl std::error::Error for SeatConfigError {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatRegistry {
    seats: Vec<SeatSpec>,
}

impl SeatRegistry {
    pub fn new(seats: Vec<SeatSpec>) -> Result<Self, SeatConfigError> {
        if !(MIN_SEATS..=MAX_SEATS).contains(&seats.len()) {
            return Err(SeatConfigError::SeatCount(seats.len()));
        }

        let mut seen = [false; MAX_SEATS];
        let mut teams = [false; MAX_TEAMS as usize];
        for seat in &seats {
            let id = seat.id as usize;
            if id >= seats.len() || seen[id] {
                return Err(SeatConfigError::NonContiguousIds);
            }
            seen[id] = true;

            if seat.team >= MAX_TEAMS {
                return Err(SeatConfigError::InvalidTeam { seat: seat.id, team: seat.team });
            }
            teams[seat.team as usize] = true;

            match &seat.controller {
                SeatController::Human => {}
                SeatController::BuiltinAi { difficulty } if *difficulty <= 2 => {}
                SeatController::BuiltinAi { difficulty } => {
                    return Err(SeatConfigError::InvalidDifficulty { seat: seat.id, difficulty: *difficulty });
                }
                SeatController::ExternalAi { provider, model } => {
                    if provider.trim().is_empty() {
                        return Err(SeatConfigError::EmptyProvider { seat: seat.id });
                    }
                    if model.trim().is_empty() {
                        return Err(SeatConfigError::EmptyModel { seat: seat.id });
                    }
                }
            }
        }

        if seen[..seats.len()].iter().any(|present| !present) {
            return Err(SeatConfigError::NonContiguousIds);
        }
        if teams.iter().filter(|present| **present).count() < 2 {
            return Err(SeatConfigError::OnlyOneTeam);
        }

        Ok(Self { seats })
    }

    pub fn seats(&self) -> &[SeatSpec] {
        &self.seats
    }

    pub fn get(&self, id: u8) -> Option<&SeatSpec> {
        self.seats.get(id as usize).filter(|seat| seat.id == id)
    }

    pub fn team_seats(&self, team: u8) -> impl Iterator<Item = &SeatSpec> {
        self.seats.iter().filter(move |seat| seat.team == team)
    }

    pub fn len(&self) -> usize {
        self.seats.len()
    }

    pub fn is_empty(&self) -> bool {
        self.seats.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seat(id: u8, team: u8, controller: SeatController) -> SeatSpec {
        SeatSpec { id, team, faction: if id % 2 == 0 { Faction::HeavyBrigade } else { Faction::Swarm }, controller }
    }

    #[test]
    fn accepts_two_through_six_seats_and_mixed_controllers() {
        for count in MIN_SEATS..=MAX_SEATS {
            let mut seats = Vec::new();
            for id in 0..count as u8 {
                let controller = match id {
                    0 => SeatController::Human,
                    1 => SeatController::BuiltinAi { difficulty: 1 },
                    2 => SeatController::ExternalAi { provider: "deepseek".into(), model: "reasoner".into() },
                    _ => SeatController::BuiltinAi { difficulty: 2 },
                };
                seats.push(seat(id, id % 2, controller));
            }
            let registry = SeatRegistry::new(seats).expect("valid seat layout");
            assert_eq!(registry.len(), count);
        }
    }

    #[test]
    fn rejects_one_team_only() {
        let result = SeatRegistry::new(vec![
            seat(0, 0, SeatController::Human),
            seat(1, 0, SeatController::BuiltinAi { difficulty: 1 }),
        ]);
        assert_eq!(result, Err(SeatConfigError::OnlyOneTeam));
    }

    #[test]
    fn rejects_gapped_or_duplicate_seat_ids() {
        let result = SeatRegistry::new(vec![
            seat(0, 0, SeatController::Human),
            seat(2, 1, SeatController::BuiltinAi { difficulty: 1 }),
        ]);
        assert_eq!(result, Err(SeatConfigError::NonContiguousIds));
    }

    #[test]
    fn rejects_invalid_external_provider_configuration() {
        let result = SeatRegistry::new(vec![
            seat(0, 0, SeatController::Human),
            seat(1, 1, SeatController::ExternalAi { provider: " ".into(), model: "model".into() }),
        ]);
        assert_eq!(result, Err(SeatConfigError::EmptyProvider { seat: 1 }));
    }

    #[test]
    fn team_lookup_returns_only_allies() {
        let registry = SeatRegistry::new(vec![
            seat(0, 0, SeatController::Human),
            seat(1, 1, SeatController::BuiltinAi { difficulty: 1 }),
            seat(2, 0, SeatController::ExternalAi { provider: "qwen".into(), model: "qwen-plus".into() }),
        ]).expect("valid layout");
        let allies: Vec<u8> = registry.team_seats(0).map(|seat| seat.id).collect();
        assert_eq!(allies, vec![0, 2]);
    }
}
