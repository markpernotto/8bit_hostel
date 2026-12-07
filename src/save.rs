use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::entities::{Cargo, Commission};
use crate::components::{Equipment, Inventory, SpellBook, Stats};
use crate::items::Item;
use crate::map::MapId;

#[derive(Clone, Serialize, Deserialize)]
pub enum RumgaggerReward {
    Gold(i32),
    Component(Item),
}

impl RumgaggerReward {
    pub fn describe(&self) -> String {
        match self {
            RumgaggerReward::Gold(g) => format!("{} sesterces", g),
            RumgaggerReward::Component(item) => item.name.clone(),
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum UniqueKind {
    RaxTheHollowEyed,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub enum NecromancerState {
    #[default]
    Hidden,
    Revealed,
    Defeated,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub enum SeasonalEvent {
    #[default]
    None,
    Theft,
    Plague,
    BountifulHarvest,
    TravellingMerchant,
    WolvesMigrate,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct OutstandingTale {
    pub pitch: String,
    pub cache_pos: (i32, i32),
    pub truth_text: String,
    pub lie_text: String,
    pub reward: Option<RumgaggerReward>,
    #[serde(default)]
    pub ambush_unique: Option<UniqueKind>,
}

#[derive(Serialize, Deserialize)]
pub struct SaveData {
    pub current_map: MapId,
    pub player_x: i32,
    pub player_y: i32,
    pub stats: Stats,
    #[serde(default)]
    pub inventory: Inventory,
    #[serde(default)]
    pub equipment: Equipment,
    #[serde(default)]
    pub spells: SpellBook,
    #[serde(default)]
    pub outstanding_tale: Option<OutstandingTale>,
    #[serde(default)]
    pub days_elapsed: i32,
    #[serde(default)]
    pub necromancer_state: NecromancerState,
    #[serde(default)]
    pub current_event: SeasonalEvent,
    #[serde(default)]
    pub last_event_season: i32,
    #[serde(default)]
    pub ostia_gate_open: bool,
    /// Night the first season task fires (3-5, rolled at new game). Persisted
    /// so a reload doesn't re-roll and shift the deadline under the player.
    #[serde(default)]
    pub first_task_day: i32,
    /// Righteous (+) / Sinister (-). Not morality — open vs. secret.
    #[serde(default)]
    pub alignment: i32,
    /// What's in Ostia's harbour. Persisted so the shelves the player walked
    /// away from are the shelves they come back to.
    #[serde(default)]
    pub cargo: Cargo,
    /// What Vicus currently wants hauled in from the port.
    #[serde(default)]
    pub commission: Commission,
    /// How many hauls the player has completed for Vicus. Drives town growth.
    #[serde(default)]
    pub commissions_filled: i32,
    /// The granary has been raised. Replayed on load the same way the Ostia
    /// gate is — a flag here, the tiles re-cut in State::restore.
    #[serde(default)]
    pub horreum_built: bool,
    #[serde(default)]
    pub tunnel_depth: i32,
    #[serde(default)]
    pub contraband_sales: i32,
    #[serde(default = "minus_one")]
    pub last_dig_day: i32,
    #[serde(default)]
    pub spoil_hauled: i32,
    /// Permanent max-HP and max-MP from sphere ranks and offers, held apart
    /// from Stats so the ageing curve can rewrite those each season.
    #[serde(default)]
    pub hp_bonus: i32,
    #[serde(default)]
    pub mp_bonus: i32,
    /// The fissure has given its one warning.
    #[serde(default)]
    pub seen_fissure: bool,
    /// The player has stood on the cliff and seen the capital below.
    #[serde(default)]
    pub seen_augusta: bool,
    /// Which of State::SHOVEL_SITES this run rolled.
    #[serde(default)]
    pub shovel_site: i32,
    /// Saves predating this default to false; State::restore promotes that to
    /// true if the shovel is already in the player's pack, so an old save
    /// doesn't sprout a second one.
    #[serde(default)]
    pub shovel_taken: bool,
    #[serde(default)]
    pub sphere: Option<crate::spells::Sphere>,
    #[serde(default)]
    pub sphere_rank: i32,
    #[serde(default)]
    pub devotion: i32,
    #[serde(default)]
    pub sneak: i32,
    #[serde(default)]
    pub influence: i32,
    #[serde(default)]
    pub disguise: bool,
}

/// Saves written before digging existed shouldn't count as "already dug today".
fn minus_one() -> i32 {
    -1
}

fn save_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".hostel-save.json")
}

pub fn save_game(data: &SaveData) -> Result<(), Box<dyn std::error::Error>> {
    // Unit tests must never touch the player's save.
    //
    // This is not hypothetical. Several State methods autosave as part of doing
    // their job — picking up a ground item, standing at the cliff, paying Titus
    // for a cartload — and the tests that cover those methods call them
    // directly. Every `cargo test` run was therefore writing a throwaway test
    // character over ~/.hostel-save.json, and it destroyed a real playthrough
    // before anyone noticed. The tests are right to call those methods; writing
    // to the real path from a test binary is what was wrong.
    if cfg!(test) {
        return Ok(());
    }
    let json = serde_json::to_string_pretty(data)?;
    std::fs::write(save_path(), json)?;
    Ok(())
}

/// Delete the save, so the next run starts from nothing. Backs `--new`.
pub fn delete_save() -> bool {
    if cfg!(test) {
        return false;
    }
    std::fs::remove_file(save_path()).is_ok()
}

pub fn load_game() -> Option<SaveData> {
    // Same reasoning as save_game: a test run must not pick up whatever
    // character happens to be on this machine and behave differently for it.
    if cfg!(test) {
        return None;
    }
    let json = std::fs::read_to_string(save_path()).ok()?;
    serde_json::from_str(&json).ok()
}
