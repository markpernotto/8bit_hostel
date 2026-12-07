use bracket_lib::prelude::*;
use hecs::World;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::components::{
    EncounterSite, EventTemporary, Hostile, LootDrop, MapPresence, MonsterName, Npc,
    NpcInteraction, Position,
    Huge, Renderable, Repopulates,
    Stats,
};
use crate::items::{Item, Recipe};
use crate::map::MapId;
use crate::render;

/// In-memory monster spawn template, with all item references already resolved to Items.
#[derive(Clone)]
pub struct MonsterDef {
    pub key: String,
    pub glyph: char,
    pub sprite: Option<String>,
    pub color: (u8, u8, u8),
    pub hp: i32,
    pub atk: i32,
    pub def: i32,
    pub respawns: bool,
    pub huge: bool,
    pub loot: LootDrop,
}

/// In-memory NPC spawn template, with all item references resolved.
#[derive(Clone)]
pub struct NpcDef {
    pub map: MapId,
    pub pos: (i32, i32),
    pub glyph: char,
    pub sprite: Option<String>,
    pub color: (u8, u8, u8),
    pub name: String,
    pub dialogue: String,
    pub interaction: NpcInteraction,
}

// --- Raw on-disk schemas (item references are still keys here) ---

#[derive(Deserialize)]
struct LootDropRaw {
    gold_min: i32,
    gold_max: i32,
    equipment_chance: u32,
    equipment_level: i32,
    equipment_pool: Vec<String>,
    component_chance: u32,
    component_pool: Vec<String>,
    guaranteed_drops: Vec<String>,
}

#[derive(Deserialize)]
struct MonsterDefRaw {
    key: String,
    glyph: char,
    #[serde(default)]
    sprite: Option<String>,
    color: (u8, u8, u8),
    hp: i32,
    atk: i32,
    def: i32,
    /// Whether the world puts something like this back after it's killed.
    ///
    /// True for rank and file — clearing a corridor buys you a quiet trip, not
    /// a permanently empty dungeon. False for anything named or boss-tier: what
    /// you kill at the end of a dungeon stays killed, because that is the
    /// progress the dungeon exists to give you.
    #[serde(default = "yes")]
    respawns: bool,
    /// Drawn twice the size of everything else, as a 2x2 block. Requires the
    /// sprite key to be packed with a `huge_` prefix — see tools/atlas-pack.
    #[serde(default)]
    huge: bool,
    loot: LootDropRaw,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize, Serialize)]
enum NpcInteractionRaw {
    Talk,
    InnKeeper { cost: i32 },
    Shop { wares: Vec<String> },
    Forge { recipes: Vec<Recipe> },
    Rumgagger { drink_cost: i32 },
    Pawnbroker { rate_pct: u32 },
    Temple { donation: i32 },
}

#[derive(Deserialize)]
struct NpcDefRaw {
    map: MapId,
    pos: (i32, i32),
    glyph: char,
    #[serde(default)]
    sprite: Option<String>,
    color: (u8, u8, u8),
    name: String,
    dialogue: String,
    interaction: NpcInteractionRaw,
}

/// What happens once the player comes upon a roadside fire.
#[derive(Clone, Deserialize)]
pub enum EncounterOutcome {
    /// Flavor and news. Nothing mechanical — the value is that the road has
    /// people on it who are going somewhere for their own reasons.
    Talk,
    /// It was a trap. Hostiles spawn around the fire.
    Ambush { monsters: Vec<String> },
    /// A proposition. The reveal ends with a y/n prompt; accepting applies
    /// `alignment` (negative = further into secrecy) and
    /// whatever `effect` is, and declining costs nothing but the opportunity.
    ///
    /// This is where the Righteous/Sinister axis actually gets moved by play
    /// rather than by bookkeeping — someone offers you something real, and
    /// taking it puts you a little further outside the sanctioned order.
    Offer {
        accept: String,
        alignment: i32,
        effect: OfferEffect,
    },
    /// Somebody else already lost this fight. Gold and components, once.
    Loot {
        gold_min: i32,
        gold_max: i32,
        #[serde(default)]
        components: Vec<String>,
    },
}

/// What accepting an `Offer` actually gets you. Kept small and concrete —
/// a proposition the player can't evaluate isn't a choice.
#[derive(Clone, Deserialize)]
pub enum OfferEffect {
    /// Teach the Shadow sphere — or hand over a keepsake if the taker isn't
    /// the sort these women teach. Resolved in State::accept_offer.
    TeachShadow,
    /// A permanent constitution gain. The god's favour, or the herb's.
    MaxHp(i32),
    /// A named item handed over.
    Item(String),
    Gold(i32),
}

#[derive(Clone, Deserialize)]
pub struct EncounterDef {
    pub key: String,
    pub reveal: String,
    pub outcome: EncounterOutcome,
    pub weight: i32,
}

pub fn load_encounters() -> Vec<EncounterDef> {
    let s = include_str!("../data/encounters.ron");
    let defs: Vec<EncounterDef> =
        ron::from_str(s).expect("failed to parse data/encounters.ron");
    assert!(!defs.is_empty(), "data/encounters.ron defines no encounters");
    assert!(
        defs.iter().all(|d| d.weight > 0),
        "encounter weights must be positive or seeding can never pick them"
    );
    defs
}

/// Weighted pick from the encounter table.
pub fn pick_encounter<'a>(
    rng: &mut RandomNumberGenerator,
    defs: &'a [EncounterDef],
) -> &'a EncounterDef {
    let total: i32 = defs.iter().map(|d| d.weight).sum();
    let mut roll = rng.range(0, total);
    for d in defs {
        roll -= d.weight;
        if roll < 0 {
            return d;
        }
    }
    // Unreachable while every weight is positive, which load_encounters asserts.
    &defs[defs.len() - 1]
}

/// One ship's manifest, as authored in data/cargo.ron.
#[derive(Clone, Deserialize)]
pub struct PortDef {
    pub name: String,
    pub region: String,
    pub goods: Vec<String>,
    pub news: String,
    pub weight: i32,
}

#[derive(Clone, Deserialize)]
pub struct CargoTable {
    pub ports: Vec<PortDef>,
    pub contraband: Vec<String>,
    pub contraband_chance: i32,
}

/// What is currently sitting in Ostia's harbour. Rolled on each season turn and
/// persisted, so the shelves a player walked away from are the shelves they
/// come back to until the season actually turns.
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Cargo {
    pub port: String,
    pub region: String,
    pub news: String,
    pub goods: Vec<String>,
    /// Non-empty when this run came in dirty — a fence works the dock.
    pub contraband: Vec<String>,
}

/// A standing want in Vicus: somebody inland needs a thing that only comes in
/// through Ostia, and will pay over the odds for it.
///
/// This is the demand half of the trade loop. Without it cargo flows into the
/// port and stops — you can buy imports but only to use yourself, and the road
/// between the towns is still a corridor rather than a trade route.
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Commission {
    pub item_key: String,
    /// Display name cached so the ask can be shown without a table lookup.
    pub item_name: String,
    pub reward: i32,
}

/// Every good that arrives by ship, across all ports. The pool commissions are
/// drawn from — asking for something Vicus could buy locally wouldn't be a
/// trade route, it'd be an errand.
pub fn importable_goods(table: &CargoTable) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for port in &table.ports {
        for g in &port.goods {
            if !out.contains(g) {
                out.push(g.clone());
            }
        }
    }
    out
}

/// Roll the next thing Vicus wants.
///
/// Deliberately drawn from *all* ports rather than the ship currently in
/// harbour: if the ask always matched the manifest there'd be no timing to it,
/// and timing is what makes a supply chain feel like one. Sometimes the right
/// hull is already alongside; sometimes you wait a season or buy ahead.
pub fn roll_commission(
    rng: &mut RandomNumberGenerator,
    table: &CargoTable,
    items: &HashMap<String, Item>,
) -> Commission {
    let pool = importable_goods(table);
    let key = pool[rng.range(0, pool.len() as i32) as usize].clone();
    let item = items.get(&key);
    let base = item.map(|i| i.price).unwrap_or(50);
    Commission {
        // Well over the shelf price, because the value being paid for is the
        // walk, the season's wait, and the bear.
        reward: (base as f32 * 1.7) as i32 + 15,
        item_name: item.map(|i| i.name.clone()).unwrap_or_else(|| key.clone()),
        item_key: key,
    }
}

pub fn load_cargo() -> CargoTable {
    let s = include_str!("../data/cargo.ron");
    let table: CargoTable = ron::from_str(s).expect("failed to parse data/cargo.ron");
    assert!(!table.ports.is_empty(), "data/cargo.ron defines no ports");
    assert!(
        table.ports.iter().all(|p| p.weight > 0),
        "port weights must be positive or the roll can never pick them"
    );
    table
}

/// Roll the season's ship: which port, and whether it came in dirty.
pub fn roll_cargo(rng: &mut RandomNumberGenerator, table: &CargoTable) -> Cargo {
    let total: i32 = table.ports.iter().map(|p| p.weight).sum();
    let mut roll = rng.range(0, total);
    let port = table
        .ports
        .iter()
        .find(|p| {
            roll -= p.weight;
            roll < 0
        })
        .unwrap_or_else(|| &table.ports[table.ports.len() - 1]);

    // Contraband is rolled per-voyage rather than baked into a port, so any
    // route can come in dirty and the player can't learn "Alexandria is the
    // shady one" and stop paying attention.
    let dirty = !table.contraband.is_empty() && rng.range(0, 100) < table.contraband_chance;
    let contraband = if dirty {
        let n = rng.range(1, 3.min(table.contraband.len() as i32 + 1));
        let mut pool = table.contraband.clone();
        let mut picked = vec![];
        for _ in 0..n {
            if pool.is_empty() {
                break;
            }
            let i = rng.range(0, pool.len() as i32) as usize;
            picked.push(pool.remove(i));
        }
        picked
    } else {
        vec![]
    };

    Cargo {
        port: port.name.clone(),
        region: port.region.clone(),
        news: port.news.clone(),
        goods: port.goods.clone(),
        contraband,
    }
}

// --- Resolution helpers ---

fn resolve_keys(keys: Vec<String>, items: &HashMap<String, Item>) -> Vec<Item> {
    keys.into_iter()
        .map(|k| {
            items
                .get(&k)
                .cloned()
                .unwrap_or_else(|| panic!("unknown item key: {}", k))
        })
        .collect()
}

impl LootDropRaw {
    fn resolve(self, items: &HashMap<String, Item>) -> LootDrop {
        LootDrop {
            gold_min: self.gold_min,
            gold_max: self.gold_max,
            equipment_chance: self.equipment_chance,
            equipment_level: self.equipment_level,
            equipment_pool: resolve_keys(self.equipment_pool, items),
            component_chance: self.component_chance,
            component_pool: resolve_keys(self.component_pool, items),
            guaranteed_drops: resolve_keys(self.guaranteed_drops, items),
        }
    }
}

impl MonsterDefRaw {
    fn resolve(self, items: &HashMap<String, Item>) -> MonsterDef {
        MonsterDef {
            key: self.key,
            glyph: self.glyph,
            sprite: self.sprite,
            color: self.color,
            hp: self.hp,
            atk: self.atk,
            def: self.def,
            respawns: self.respawns,
            huge: self.huge,
            loot: self.loot.resolve(items),
        }
    }
}

impl NpcInteractionRaw {
    fn resolve(self, items: &HashMap<String, Item>) -> NpcInteraction {
        match self {
            NpcInteractionRaw::Talk => NpcInteraction::Talk,
            NpcInteractionRaw::InnKeeper { cost } => NpcInteraction::InnKeeper { cost },
            NpcInteractionRaw::Shop { wares } => NpcInteraction::Shop {
                wares: resolve_keys(wares, items),
            },
            NpcInteractionRaw::Forge { recipes } => NpcInteraction::Forge { recipes },
            NpcInteractionRaw::Rumgagger { drink_cost } => {
                NpcInteraction::Rumgagger { drink_cost }
            }
            NpcInteractionRaw::Pawnbroker { rate_pct } => {
                NpcInteraction::Pawnbroker { rate_pct }
            }
            NpcInteractionRaw::Temple { donation } => NpcInteraction::Temple { donation },
        }
    }
}

impl NpcDefRaw {
    fn resolve(self, items: &HashMap<String, Item>) -> NpcDef {
        NpcDef {
            map: self.map,
            pos: self.pos,
            glyph: self.glyph,
            sprite: self.sprite,
            color: self.color,
            name: self.name,
            dialogue: self.dialogue,
            interaction: self.interaction.resolve(items),
        }
    }
}

// --- Loaders ---
//
// Data files are embedded at compile time via include_str!. Same source code
// works on native and wasm targets, and content is always in sync with the
// build that ships it. Edit the RON files and rebuild to update.

pub fn load_items() -> HashMap<String, Item> {
    let s = include_str!("../data/items.ron");
    ron::from_str(s).expect("failed to parse data/items.ron")
}

pub fn load_monsters(items: &HashMap<String, Item>) -> HashMap<String, MonsterDef> {
    let s = include_str!("../data/monsters.ron");
    let raw: Vec<MonsterDefRaw> =
        ron::from_str(s).expect("failed to parse data/monsters.ron");
    raw.into_iter()
        .map(|r| {
            let resolved = r.resolve(items);
            (resolved.key.clone(), resolved)
        })
        .collect()
}

pub fn load_npcs(items: &HashMap<String, Item>) -> Vec<NpcDef> {
    let s = include_str!("../data/npcs.ron");
    let raw: Vec<NpcDefRaw> = ron::from_str(s).expect("failed to parse data/npcs.ron");
    raw.into_iter().map(|r| r.resolve(items)).collect()
}

// --- Spawners ---

fn resolve_glyph(sprite: Option<&str>, _fallback: char) -> FontCharType {
    // Entities render on the world (tile) console. Always use a valid in-atlas
    // index; CP437 codes (the `_fallback`) would overflow the atlas and panic.
    match sprite {
        Some(key) => render::lookup_world(key),
        None => 0,
    }
}

pub fn spawn_monster(
    world: &mut World,
    def: &MonsterDef,
    x: i32,
    y: i32,
    map: MapId,
) -> hecs::Entity {
    let e = world.spawn((
        Position { x, y },
        Renderable {
            glyph: resolve_glyph(def.sprite.as_deref(), def.glyph),
            fg: RGB::from_u8(def.color.0, def.color.1, def.color.2),
            bg: RGB::named(BLACK),
        },
        Hostile,
        // "great_bear" -> "great bear". Keys are already written as readable
        // words, so this is all the prettifying they need.
        MonsterName(def.key.replace('_', " ")),
        MapPresence(map),
        Stats {
            hp: def.hp,
            max_hp: def.hp,
            gold: 0,
            attack: def.atk,
            defense: def.def,
            mp: 0,
            max_mp: 0,
        },
        def.loot.clone(),
    ));
    if def.respawns {
        let _ = world.insert_one(e, Repopulates);
    }
    if def.huge {
        if let Some(key) = def.sprite.as_deref() {
            let _ = world.insert_one(e, Huge(key.to_string()));
        }
    }
    e
}

pub fn spawn_npc_def(world: &mut World, def: &NpcDef) {
    world.spawn((
        Position {
            x: def.pos.0,
            y: def.pos.1,
        },
        Renderable {
            glyph: resolve_glyph(def.sprite.as_deref(), def.glyph),
            fg: RGB::from_u8(def.color.0, def.color.1, def.color.2),
            bg: RGB::named(BLACK),
        },
        Npc {
            name: def.name.clone(),
            dialogue: def.dialogue.clone(),
            interaction: def.interaction.clone(),
        },
        MapPresence(def.map),
    ));
}

pub fn spawn_travelling_merchant(world: &mut World, items: &HashMap<String, Item>) {
    let entity = world.spawn((
        Position { x: 50, y: 22 },
        Renderable {
            glyph: render::lookup_world("npc_marcellus"),
            fg: RGB::from_u8(220, 180, 220),
            bg: RGB::named(BLACK),
        },
        Npc {
            name: "Marcellus, a travelling merchant".to_string(),
            dialogue: "Marcellus from Ostia, friend. I come once a season. Rare wares.".to_string(),
            interaction: NpcInteraction::Shop {
                wares: vec![
                    items["eagles_talon"].clone(),
                    items["dragonscale_cloak"].clone(),
                    items["pearl_of_the_deep"].clone(),
                ],
            },
        },
        MapPresence(MapId::Town),
    ));
    let _ = world.insert_one(entity, EventTemporary);
}

/// The season's wolves, come down out of the western forest.
///
/// Placed at the eastern lip of the treeline (see `build_town`'s western wilds
/// band, which occupies x=1..3) rather than dropped in mid-street, so their
/// origin reads on screen: they came from somewhere, and that somewhere is the
/// dark edge of the map. Spread north and south of the road so the player meets
/// them on the way in rather than all at once.
///
/// Distinct from the Wolf Den pack out east — that's a local den you clear,
/// these are migrants that return every season until the gate task is done.
/// Scatter roadside fires along the overworld.
///
/// Placement rules, in priority order:
///   * near enough to the road to be seen from it (the camera window is the
///     real constraint — a fire twenty tiles north is a fire nobody finds)
///   * never *on* the road, so the player chooses to detour rather than
///     tripping over the encounter while travelling
///   * never on a blocked tile, a map exit, or the frontier gate
///   * spaced along the road's length so a single journey meets a few
///
/// Called at new game and again on every season turn, so the road is different
/// each time you walk it. That's the thing that makes travel repeatable.
/// How far a tile is from the nearest road, in tiles.
///
/// Both roads count. Before the south road existed this was just "distance from
/// the Ostia road" and it was inlined in two places; with a second road, a fire
/// eight rows off the east-west road can still be sitting in plain view of
/// someone walking south, which defeats the whole search mechanic.
pub fn road_clearance(x: i32, y: i32) -> i32 {
    use crate::map::{
        OVERWORLD_CLIFF_Y, OVERWORLD_ROAD_Y, OVERWORLD_SOUTH_ROAD_X,
    };
    let east_west = (y - OVERWORLD_ROAD_Y).abs();
    let south = if (OVERWORLD_ROAD_Y..OVERWORLD_CLIFF_Y).contains(&y) {
        (x - OVERWORLD_SOUTH_ROAD_X).abs()
    } else {
        i32::MAX
    };
    east_west.min(south)
}

pub fn seed_road_encounters(
    world: &mut World,
    rng: &mut RandomNumberGenerator,
    defs: &[EncounterDef],
    overworld: &crate::map::GameMap,
) {
    use crate::map::{
        OVERWORLD_CLIFF_Y, OVERWORLD_GATE_X, OVERWORLD_ROAD_Y, OVERWORLD_SOUTH_ROAD_X,
        OVERWORLD_W,
    };

    // Six bands across the road's length. Each band gets a roll for a *near*
    // fire and a separate roll for a *deep* one, so the map fills out north
    // and south instead of everything hugging the verge.
    const BANDS: i32 = 6;
    const BAND_MARGIN: i32 = 8;
    let usable_w = OVERWORLD_W - 12;
    let band_w = usable_w / BANDS;

    // Two tiers, and the difference is how you find them:
    //
    //   Near  (8..13 off the road) — inside smelling range of the road itself,
    //         so these are what a traveller stumbles into on the way to Ostia.
    //         Still further out than sighting range, so finding one always
    //         means leaving the track.
    //   Deep  (18..42 off the road) — too far to smell from the road at all.
    //         These only exist for a player who goes wandering, and they're
    //         the reward for doing it.
    //
    // The north/south halves of the overworld are roughly a screen each; before
    // the deep tier they held nothing at all.
    let tiers: [(i32, i32, i32); 2] = [
        // (min_offset, max_offset_exclusive, percent chance to skip)
        (8, 14, 35),
        (18, 43, 45),
    ];

    for band in 0..BANDS {
        let x0 = 6 + band * band_w + BAND_MARGIN / 2;
        let x1 = (x0 + band_w - BAND_MARGIN).max(x0 + 1);

        for (min_off, max_off, skip_pct) in tiers {
            if rng.range(0, 100) < skip_pct {
                continue;
            }

            // Up to a dozen tries to find a legal tile, then give up on this
            // slot rather than forcing a bad placement.
            for _ in 0..12 {
                let x = rng.range(x0, x1);
                let offset = rng.range(min_off, max_off);
                let y = if rng.range(0, 2) == 0 {
                    OVERWORLD_ROAD_Y - offset
                } else {
                    OVERWORLD_ROAD_Y + offset
                };

                if overworld.map.is_blocked(x, y) {
                    continue;
                }
                if overworld.exits.contains_key(&(x, y)) {
                    continue;
                }
                // Keep clear of the frontier wall so a fire is never stranded
                // behind the gate where the player can't reach it yet.
                if (x - OVERWORLD_GATE_X).abs() < 4 {
                    continue;
                }
                // The chosen offset is from the east-west road; this also keeps
                // it out of sight of the south road.
                if road_clearance(x, y) < min_off {
                    continue;
                }

                let def = pick_encounter(rng, defs);
                world.spawn((
                    Position { x, y },
                    Renderable {
                        // Rendered as an anonymous fire — what it *is* stays
                        // hidden in the EncounterSite key until the player comes
                        // upon it, and it isn't drawn at all until sighted.
                        //
                        glyph: crate::render::lookup_world("campfire"),
                        fg: RGB::named(WHITE),
                        bg: RGB::named(BLACK),
                    },
                    MapPresence(MapId::Overworld),
                    EncounterSite {
                        key: def.key.clone(),
                        smelled: false,
                        sighted: false,
                    },
                    EventTemporary,
                ));
                break;
            }
        }
    }

    // The south road, from the crossroads down to the cliff. Same two tiers,
    // but oriented east/west off a north/south road — and the bands run the
    // full ninety-odd rows, so this is where most of the game's roadside
    // encounters now live. Before it existed the fields south of the Ostia
    // road were a screen of grass with nothing in them.
    const SOUTH_BANDS: i32 = 5;
    let south_len = OVERWORLD_CLIFF_Y - OVERWORLD_ROAD_Y;
    let south_band_h = south_len / SOUTH_BANDS;

    for band in 0..SOUTH_BANDS {
        // Start a band below the crossroads itself: a fire at the junction
        // would be found by everyone on their first walk south, which is the
        // opposite of the point.
        let y0 = OVERWORLD_ROAD_Y + 10 + band * south_band_h;
        let y1 = (y0 + south_band_h - 4).max(y0 + 1).min(OVERWORLD_CLIFF_Y - 2);
        if y0 >= y1 {
            continue;
        }

        for (min_off, max_off, skip_pct) in tiers {
            // Skipped harder than the Ostia road. The south road is twice as
            // long, so matching the east-west density made it read as a
            // continuous line of camps rather than a road with people on it —
            // and if every mile has a fire on it, none of them are a find.
            if rng.range(0, 100) < skip_pct + 20 {
                continue;
            }
            for _ in 0..12 {
                let y = rng.range(y0, y1);
                let offset = rng.range(min_off, max_off);
                let x = if rng.range(0, 2) == 0 {
                    OVERWORLD_SOUTH_ROAD_X - offset
                } else {
                    OVERWORLD_SOUTH_ROAD_X + offset
                };

                if x < 3 || x >= OVERWORLD_W - 7 {
                    continue;
                }
                if overworld.map.is_blocked(x, y) {
                    continue;
                }
                if overworld.exits.contains_key(&(x, y)) {
                    continue;
                }
                if (x - OVERWORLD_GATE_X).abs() < 4 {
                    continue;
                }
                // Keep clear of the east-west road as well — a camp pitched
                // beside the Ostia road isn't hiding from anyone.
                if road_clearance(x, y) < min_off {
                    continue;
                }

                let def = pick_encounter(rng, defs);
                world.spawn((
                    Position { x, y },
                    Renderable {
                        glyph: crate::render::lookup_world("campfire"),
                        fg: RGB::from_u8(230, 140, 60),
                        bg: RGB::named(BLACK),
                    },
                    MapPresence(crate::map::MapId::Overworld),
                    EncounterSite {
                        key: def.key.clone(),
                        smelled: false,
                        sighted: false,
                    },
                ));
                break;
            }
        }
    }
}

pub fn spawn_migrating_wolves(world: &mut World, wolf_def: &MonsterDef) {
    for (x, y) in [(5, 12), (4, 31), (7, 24)] {
        let entity = spawn_monster(world, wolf_def, x, y, MapId::Town);
        let _ = world.insert_one(entity, EventTemporary);
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    // The loaders `include_str!` their data and parse at runtime, so a
    // malformed .ron file or a dangling item key compiles fine and then panics
    // on boot. These catch that at `cargo test` instead of in front of a player.

    #[test]
    fn encounters_parse_and_reference_real_content() {
        let items = load_items();
        let monsters = load_monsters(&items);
        let encounters = load_encounters();
        assert!(!encounters.is_empty());

        for def in &encounters {
            assert!(!def.reveal.is_empty(), "{}: empty reveal text", def.key);
            match &def.outcome {
                EncounterOutcome::Talk => {}
                EncounterOutcome::Ambush { monsters: keys } => {
                    assert!(!keys.is_empty(), "{}: ambush with no monsters", def.key);
                    for k in keys {
                        assert!(monsters.contains_key(k), "{}: unknown monster {k}", def.key);
                    }
                }
                EncounterOutcome::Offer { accept, effect, .. } => {
                    assert!(!accept.is_empty(), "{}: offer with no accept text", def.key);
                    if let OfferEffect::Item(k) = effect {
                        assert!(items.contains_key(k), "{}: offer grants unknown item {k}", def.key);
                    }
                }
                EncounterOutcome::Loot { gold_min, gold_max, components } => {
                    assert!(gold_min <= gold_max, "{}: inverted gold range", def.key);
                    for c in components {
                        assert!(items.contains_key(c), "{}: unknown item {c}", def.key);
                    }
                }
            }
        }
    }

    /// Seeding has to respect the road, the map edges, the frontier gate and
    /// the exits. Getting any of those wrong strands a fire somewhere the
    /// player can't reach or drops one on top of a map transition.
    #[test]
    fn seeded_encounters_land_somewhere_legal() {
        use crate::map::{build_overworld, OVERWORLD_GATE_X, OVERWORLD_ROAD_Y};

        let overworld = build_overworld();
        let defs = load_encounters();

        // Many runs, because placement is randomised — one pass proves nothing.
        for _ in 0..200 {
            let mut world = World::new();
            let mut rng = RandomNumberGenerator::new();
            seed_road_encounters(&mut world, &mut rng, &defs, &overworld);

            for entity_ref in world.iter() {
                let Some(pos) = entity_ref.get::<&Position>() else { continue };
                assert!(
                    !overworld.map.is_blocked(pos.x, pos.y),
                    "fire at ({},{}) is on a blocked tile",
                    pos.x, pos.y
                );
                assert!(
                    pos.y != OVERWORLD_ROAD_Y,
                    "fire at ({},{}) is sitting on the road itself",
                    pos.x, pos.y
                );
                assert!(
                    !overworld.exits.contains_key(&(pos.x, pos.y)),
                    "fire at ({},{}) is on a map exit",
                    pos.x, pos.y
                );
                assert!(
                    (pos.x - OVERWORLD_GATE_X).abs() >= 4,
                    "fire at ({},{}) is too close to the frontier gate",
                    pos.x, pos.y
                );
            }
        }
    }

    /// Forged uniques must top their slot.
    ///
    /// They are the deepest investment in the game — rare components, plus
    /// finding Sextus, plus the crafting system existing at all. When the
    /// imported cargo goods first landed they quietly beat every one of them
    /// for gold alone, which made the entire crafting branch pointless. Nothing
    /// caught it, because nothing was looking.
    #[test]
    fn forged_uniques_beat_anything_purchasable_in_their_slot() {
        let items = load_items();
        let npcs = load_npcs(&items);

        let mut best_bought: std::collections::HashMap<String, (String, i32)> =
            std::collections::HashMap::new();
        for item in items.values() {
            if let Some(slot) = item.slot {
                let power = item.attack + item.defense;
                let e = best_bought
                    .entry(format!("{slot:?}"))
                    .or_insert((item.name.clone(), power));
                if power > e.1 {
                    *e = (item.name.clone(), power);
                }
            }
        }

        // Best *forged* item per slot, across every forge in the game.
        //
        // This used to require every recipe to beat every shop item in its
        // slot, which was right while Vicus's Sextus was the only forge. With a
        // port tier on the shelves at Ostia, that rule would force the village
        // magicsmith to out-craft goods off a ship — so the invariant is now
        // per-slot rather than per-recipe: for any slot you can forge in, the
        // ceiling has to be a forged item, not a purchased one. Sextus stays a
        // village smith; Nikias at the port is what beats the port.
        let mut best_forged: std::collections::HashMap<String, (String, i32)> =
            std::collections::HashMap::new();
        for npc in &npcs {
            let NpcInteraction::Forge { recipes } = &npc.interaction else { continue };
            for r in recipes {
                let slot = format!("{:?}", r.output_slot);
                let power = r.output_atk + r.output_def;
                let e = best_forged.entry(slot).or_insert((r.name.clone(), power));
                if power > e.1 {
                    *e = (r.name.clone(), power);
                }
            }
        }

        let mut checked = 0;
        for (slot, (forged_name, forged)) in &best_forged {
            if let Some((rival, power)) = best_bought.get(slot) {
                assert!(
                    forged > power,
                    "the best thing you can forge for {slot} is {forged_name} at {forged}, \
                     but {rival} can be bought at {power} — so why craft?"
                );
                checked += 1;
            }
        }
        assert!(checked >= 4, "expected to check most forge slots, only saw {checked}");
    }

    /// Nothing may be both legitimately stocked and contraband.
    ///
    /// The distinction the game makes is "these goods never cleared inspection"
    /// — so a good sold openly over a counter can't also be one of them. The
    /// pearl was in both lists, which meant buying one from Galenus and
    /// reselling it inland cost the player standing for a transaction nobody
    /// could possibly object to.
    #[test]
    fn contraband_is_never_also_stocked_legitimately() {
        let items = load_items();
        let table = load_cargo();
        let npcs = load_npcs(&items);

        let mut open_market: std::collections::HashSet<String> = std::collections::HashSet::new();
        for npc in &npcs {
            if let NpcInteraction::Shop { wares } = &npc.interaction {
                for w in wares {
                    open_market.insert(w.name.clone());
                }
            }
        }
        // Seasonal cargo goes onto Galenus's shelves too.
        for port in &table.ports {
            for g in &port.goods {
                if let Some(i) = items.get(g) {
                    open_market.insert(i.name.clone());
                }
            }
        }

        for key in &table.contraband {
            let name = &items[key].name;
            assert!(
                !open_market.contains(name),
                "'{name}' is contraband and also sold over a counter — buying it \
                 honestly and reselling it would cost the player standing"
            );
        }
    }

    /// Commissions must always ask for something that actually arrives by ship.
    /// An ask the player can't fill is a dead quest hook, and one for something
    /// sold locally isn't a trade route.
    #[test]
    fn commissions_ask_for_things_that_arrive_by_ship() {
        let items = load_items();
        let table = load_cargo();
        let importable = importable_goods(&table);
        assert!(!importable.is_empty());

        let mut rng = RandomNumberGenerator::new();
        let mut asked = std::collections::HashSet::new();
        for _ in 0..400 {
            let c = roll_commission(&mut rng, &table, &items);
            assert!(
                importable.contains(&c.item_key),
                "commission asked for {}, which no ship carries",
                c.item_key
            );
            let base = items[&c.item_key].price;
            assert!(
                c.reward > base,
                "{} pays {} against a shelf price of {base} — hauling it loses money",
                c.item_key, c.reward
            );
            asked.insert(c.item_key.clone());
        }
        assert!(
            asked.len() > 1,
            "every commission asked for the same thing; the rotation is broken"
        );
    }

    #[test]
    fn cargo_table_parses_and_references_real_items() {
        let items = load_items();
        let table = load_cargo();
        assert!(table.ports.len() >= 3, "too few ports for the rotation to feel alive");
        for port in &table.ports {
            assert!(!port.goods.is_empty(), "{}: manifest with no goods", port.name);
            assert!(!port.news.is_empty(), "{}: nothing for Cassia to say", port.name);
            for k in &port.goods {
                assert!(items.contains_key(k), "{}: unknown cargo item {k}", port.name);
            }
        }
        for k in &table.contraband {
            assert!(items.contains_key(k), "unknown contraband item {k}");
        }
        assert!(
            (1..100).contains(&table.contraband_chance),
            "contraband_chance of {} makes dirty runs either impossible or certain",
            table.contraband_chance
        );
    }

    /// Every port must be reachable by the roll, and dirty runs must actually
    /// happen — a contraband system that never triggers is dead content, and
    /// the fence is where the whole Sinister axis pays off.
    #[test]
    fn cargo_rolls_cover_every_port_and_produce_dirty_runs() {
        let table = load_cargo();
        let mut rng = RandomNumberGenerator::new();

        let mut seen_ports = std::collections::HashSet::new();
        let (mut dirty, mut clean) = (0, 0);
        for _ in 0..600 {
            let c = roll_cargo(&mut rng, &table);
            seen_ports.insert(c.port.clone());
            if c.contraband.is_empty() { clean += 1 } else { dirty += 1 }
        }

        let names: std::collections::HashSet<_> =
            table.ports.iter().map(|p| p.name.clone()).collect();
        assert_eq!(seen_ports, names, "some ports never come up in the rotation");
        assert!(dirty > 0, "no run ever came in dirty — the fence never appears");
        assert!(clean > 0, "every run is dirty — contraband stops being special");
    }

    /// The Righteous/Sinister axis has to be reachable in both directions from
    /// roadside play. If every offer on the road pushed the same way the axis
    /// would be a one-way counter, not a choice.
    #[test]
    fn road_offers_pull_in_both_directions() {
        let encounters = load_encounters();
        let mut toward_sinister = 0;
        let mut toward_righteous = 0;
        for def in &encounters {
            if let EncounterOutcome::Offer { alignment, .. } = &def.outcome {
                if *alignment < 0 {
                    toward_sinister += 1;
                } else if *alignment > 0 {
                    toward_righteous += 1;
                }
            }
        }
        assert!(toward_sinister > 0, "nothing on the road pulls toward secrecy");
        assert!(toward_righteous > 0, "nothing on the road pulls toward the open order");
    }

    /// No fire may ever be visible from the road itself — spotting one without
    /// leaving the track skips the search, which is the entire mechanic.
    ///
    /// SIGHT_R lives in State::check_encounter_reveal and the offset bands live
    /// in seed_road_encounters. Nothing but this test stops the two drifting.
    #[test]
    fn no_fire_is_visible_from_the_road() {
        use crate::map::build_overworld;
        const SIGHT_R: i32 = 6;

        let overworld = build_overworld();
        let defs = load_encounters();

        for _ in 0..200 {
            let mut world = World::new();
            let mut rng = RandomNumberGenerator::new();
            seed_road_encounters(&mut world, &mut rng, &defs, &overworld);

            for entity_ref in world.iter() {
                let Some(pos) = entity_ref.get::<&Position>() else { continue };
                let offset = road_clearance(pos.x, pos.y);
                assert!(
                    offset > SIGHT_R,
                    "fire at ({},{}) is {offset} off the nearest road — close enough \
                     to spot from it, so the player never has to search",
                    pos.x, pos.y
                );
            }
        }
    }

    /// Both tiers have to actually appear. Near fires are what a traveller
    /// meets on the way to Ostia; deep ones are the reward for going wandering.
    /// If either tier stops seeding, half the design is silently gone.
    #[test]
    fn both_near_and_deep_fires_get_seeded() {
        use crate::map::build_overworld;
        const SMELL_R: i32 = 14;

        let overworld = build_overworld();
        let defs = load_encounters();
        let mut rng = RandomNumberGenerator::new();

        let (mut near, mut deep) = (0, 0);
        for _ in 0..200 {
            let mut world = World::new();
            seed_road_encounters(&mut world, &mut rng, &defs, &overworld);
            for entity_ref in world.iter() {
                let Some(pos) = entity_ref.get::<&Position>() else { continue };
                if road_clearance(pos.x, pos.y) <= SMELL_R {
                    near += 1;
                } else {
                    deep += 1;
                }
            }
        }
        assert!(near > 0, "no fires within smelling range of the road");
        assert!(deep > 0, "no fires out in the deep north/south — nothing rewards wandering");
    }

    /// A road with no fires on it is the failure mode this whole system exists
    /// to prevent, so assert seeding actually produces some.
    #[test]
    fn seeding_usually_produces_several_fires() {
        use crate::map::build_overworld;
        let overworld = build_overworld();
        let defs = load_encounters();
        let mut rng = RandomNumberGenerator::new();

        let mut total = 0;
        const RUNS: i32 = 100;
        for _ in 0..RUNS {
            let mut world = World::new();
            seed_road_encounters(&mut world, &mut rng, &defs, &overworld);
            total += world.iter().count() as i32;
        }
        let avg = total as f32 / RUNS as f32;
        // Twelve band/tier slots on the east-west road at 35%/45% skip, plus
        // ten on the south road at 55%/65%, so ~10. The band was 4..10 when the
        // Ostia road was the only road on the map, and briefly 12..22 when the
        // south road was seeded at the same density as the east-west one.
        assert!(
            (7.0..=14.0).contains(&avg),
            "expected ~10 fires across both roads and tiers, got {avg} — seeding rules drifted"
        );
    }

    #[test]
    fn all_content_files_parse() {
        let items = load_items();
        assert!(!items.is_empty(), "items.ron produced no items");
        assert!(!load_monsters(&items).is_empty(), "monsters.ron produced none");
        assert!(!load_npcs(&items).is_empty(), "npcs.ron produced none");
    }

    #[test]
    fn great_bear_is_defined() {
        let items = load_items();
        let monsters = load_monsters(&items);
        let bear = monsters
            .get("great_bear")
            .expect("great_bear missing — the Western Wood's boundary has no teeth");
        assert!(bear.hp > 30, "bear should be a genuine threat, got hp {}", bear.hp);
    }

    /// Two monsters drawn with the same sprite must differ in **brightness**,
    /// not just hue.
    ///
    /// Several enemies share a silhouette because Mike drew fewer creatures
    /// than this game now has, and telling them apart by colour is fine — right
    /// up until the player is colourblind, at which point a brown wolf and a
    /// brown rat are the same animal. Luminance survives every kind of colour
    /// blindness; hue does not.
    ///
    /// Mike's own palette-swap trick for uniques (Rax off the dire wolf) passes
    /// this comfortably, because he picked a pale tint rather than a different
    /// hue at the same value. That instinct is what this test enforces.
    #[test]
    fn monsters_sharing_a_sprite_differ_in_brightness() {
        const MIN_DELTA: f32 = 40.0;
        let items = load_items();
        let monsters = load_monsters(&items);

        let lum = |c: (u8, u8, u8)| {
            0.2126 * c.0 as f32 + 0.7152 * c.1 as f32 + 0.0722 * c.2 as f32
        };

        let mut by_sprite: HashMap<String, Vec<(&String, (u8, u8, u8))>> = HashMap::new();
        for (key, def) in &monsters {
            if let Some(sprite) = &def.sprite {
                by_sprite.entry(sprite.clone()).or_default().push((key, def.color));
            }
        }

        for (sprite, group) in &by_sprite {
            for i in 0..group.len() {
                for j in (i + 1)..group.len() {
                    let (a, ca) = group[i];
                    let (b, cb) = group[j];
                    let delta = (lum(ca) - lum(cb)).abs();
                    assert!(
                        delta >= MIN_DELTA,
                        "{a} and {b} both draw as '{sprite}' and differ by only {delta:.0} in \
                         brightness — a colourblind player cannot tell them apart. Change one \
                         tint's lightness, not its hue, or give one its own sprite."
                    );
                }
            }
        }
    }

    #[test]
    fn cloaca_monsters_are_defined() {
        let items = load_items();
        let monsters = load_monsters(&items);
        for key in ["sewer_rat", "smuggler", "harbor_brute"] {
            assert!(monsters.contains_key(key), "missing monster def: {key}");
        }
    }

    #[test]
    fn ostia_is_populated() {
        let items = load_items();
        let npcs = load_npcs(&items);
        for name in [
            "Father Tiberius",
            "Galenus the Portmaster",
            "Helvia the herbalist",
            "Cassia the dockhand",
        ] {
            assert!(npcs.iter().any(|n| n.name == name), "missing NPC: {name}");
        }
    }
}
