use bracket_lib::prelude::{FontCharType, RGB};
use serde::{Deserialize, Serialize};

use crate::items::{EquipSlot, Item, Recipe};
use crate::map::MapId;
use crate::spells::Spell;

pub struct Position {
    pub x: i32,
    pub y: i32,
}

pub struct Renderable {
    pub glyph: FontCharType,
    pub fg: RGB,
    pub bg: RGB,
}

pub struct Player;

pub struct Hostile;

/// Marker component on entities spawned by a seasonal event. Cleared when the season turns.
pub struct EventTemporary;

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct LootDrop {
    pub gold_min: i32,
    pub gold_max: i32,
    pub equipment_chance: u32,
    pub equipment_level: i32,
    pub equipment_pool: Vec<Item>,
    pub component_chance: u32,
    pub component_pool: Vec<Item>,
    pub guaranteed_drops: Vec<Item>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Npc {
    pub name: String,
    pub dialogue: String,
    pub interaction: NpcInteraction,
}

#[derive(Clone, Serialize, Deserialize)]
pub enum NpcInteraction {
    Talk,
    InnKeeper { cost: i32 },
    Shop { wares: Vec<Item> },
    Forge { recipes: Vec<Recipe> },
    Rumgagger { drink_cost: i32 },
    Pawnbroker { rate_pct: u32 },
    /// A shrine that restores body and mind for a donation. Unlike an inn
    /// rest this does *not* advance the calendar or respawn dungeon hostiles
    /// — it's a same-day rite, not a night's sleep.
    Temple { donation: i32 },
}

/// An item lying on the ground. Walk onto it to take it.
///
/// Deliberately unmarked in the world — no quest arrow, no NPC pointing at it.
/// Something left in a wood should be found by someone who went looking.
pub struct GroundItem(pub String);

/// A hostile that is present but not currently hunting.
///
/// Only the great bear uses this. She stops following a player who has backed
/// all the way out of her wood, but she does not vanish and she does not
/// forgive — she is still standing where she stopped, and walking back in
/// wakes her. Skipped by `run_monster_turn` while she has it.
pub struct Dormant;

/// Rank and file: the world puts something like this back after you kill it.
///
/// Attached at spawn from `MonsterDef::respawns`. Bosses and mid-bosses don't
/// carry it, so what you kill at the end of a dungeon stays killed — see
/// `State::repopulate_dungeons`.
pub struct Repopulates;

/// Drawn as a 2x2 block rather than one tile.
///
/// Its sprite key is packed as four quadrants by tools/atlas-pack (any
/// curation key beginning `huge_`), and the render pass looks up
/// `<key>_tl/_tr/_bl/_br`. Mechanically it still stands on one tile — the
/// bulk is visual — so a huge thing belongs in a chamber with room around it.
pub struct Huge(pub String);

/// Display name for a hostile, derived from its def key at spawn.
///
/// Monsters previously carried no identity at all past their stats, which is
/// why the death screen could only offer a hardcoded line about wolves however
/// you actually died.
pub struct MonsterName(pub String);

#[derive(Clone, Copy)]
pub struct MapPresence(pub MapId);

/// A fire burning somewhere off the road, and whatever is sitting around it.
///
/// Sites render as an anonymous fire until the player comes upon them — the
/// `key` naming which encounter this actually is stays hidden until then. That
/// gap between "there is a fire out there" and "it is brigands" is the entire
/// mechanic: it makes leaving the road a decision with stakes rather than a
/// free detour.
pub struct EncounterSite {
    /// Key into the table loaded from data/encounters.ron.
    pub key: String,
    /// The "you smell smoke" alert has fired. Once only — the wind tells you
    /// once and then you're on your own.
    pub smelled: bool,
    /// The player has left the road and got close enough to actually see the
    /// fire. Only sighted sites render; before that the site exists but is
    /// invisible, which is what makes the search a search.
    pub sighted: bool,
}

fn default_attack() -> i32 {
    2
}

fn default_defense() -> i32 {
    1
}

fn default_max_mp() -> i32 {
    20
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Stats {
    pub hp: i32,
    pub max_hp: i32,
    pub gold: i32,
    #[serde(default = "default_attack")]
    pub attack: i32,
    #[serde(default = "default_defense")]
    pub defense: i32,
    #[serde(default = "default_max_mp")]
    pub mp: i32,
    #[serde(default = "default_max_mp")]
    pub max_mp: i32,
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct SpellBook {
    pub spells: Vec<Spell>,
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Inventory {
    pub items: Vec<Item>,
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Equipment {
    pub head: Option<Item>,
    pub l_hand: Option<Item>,
    pub r_hand: Option<Item>,
    pub body: Option<Item>,
    pub back: Option<Item>,
    pub wrists: Option<Item>,
}

impl Equipment {
    pub fn slot_mut(&mut self, slot: EquipSlot) -> &mut Option<Item> {
        match slot {
            EquipSlot::Head => &mut self.head,
            EquipSlot::LHand => &mut self.l_hand,
            EquipSlot::RHand => &mut self.r_hand,
            EquipSlot::Body => &mut self.body,
            EquipSlot::Back => &mut self.back,
            EquipSlot::Wrists => &mut self.wrists,
        }
    }

    pub fn slots(&self) -> [(EquipSlot, &Option<Item>); 6] {
        [
            (EquipSlot::Head, &self.head),
            (EquipSlot::LHand, &self.l_hand),
            (EquipSlot::RHand, &self.r_hand),
            (EquipSlot::Body, &self.body),
            (EquipSlot::Back, &self.back),
            (EquipSlot::Wrists, &self.wrists),
        ]
    }

    pub fn total_attack(&self) -> i32 {
        self.slots()
            .iter()
            .filter_map(|(_, item)| item.as_ref().map(|i| i.attack))
            .sum()
    }

    pub fn total_defense(&self) -> i32 {
        self.slots()
            .iter()
            .filter_map(|(_, item)| item.as_ref().map(|i| i.defense))
            .sum()
    }
}
