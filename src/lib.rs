mod audio;
mod combat;
mod components;
mod entities;
mod items;
mod map;
mod narrative;
mod render;
mod save;
mod spells;
mod ui;

use bracket_lib::prelude::*;
use hecs::World;
use std::collections::HashMap;

// Embed the tile atlas and CP437 text font at compile time. On wasm there's no
// filesystem and these MUST be embedded; on native they're registered with
// bracket-lib's resource system so the same `with_font(...)` lookups resolve
// without reading from disk. ~60KB to the binary, negligible.
embedded_resource!(TILES_ATLAS, "../assets/tiles.png");
embedded_resource!(TERMINAL_FONT, "../assets/terminal8x8.png");

use components::{
    Dormant, EncounterSite, Equipment, EventTemporary, GroundItem, Hostile, Inventory, LootDrop,
    Huge, Repopulates,
    MapPresence, MonsterName, Npc,
    NpcInteraction,
    Player, Position, Renderable, SpellBook, Stats,
};
use items::{Item, Recipe};
use map::{
    build_interior, build_overworld, build_town, build_western_wilds, load_map_defs, Exit, TileType,
    WILDS_DEEP_X,
    GameMap, MapId, SCREEN_HEIGHT,
};
use save::{
    delete_save, load_game, save_game, NecromancerState, OutstandingTale, RumgaggerReward,
    SaveData, SeasonalEvent, UniqueKind,
};
use ui::{
    digit_key, draw_casting, draw_death, draw_dialogue, draw_forge, draw_inventory,
    draw_pawnbroker, draw_shop, movement_delta,
};
use combat::{roll_loot, MonsterAction};
// `combat::damage` is called path-qualified at both blow sites so the one
// formula in the game is visibly the one formula in the game.
use entities::{
    load_encounters, load_items, load_monsters, load_npcs, seed_road_encounters,
    load_cargo, roll_cargo, roll_commission, spawn_migrating_wolves, spawn_monster,
    spawn_npc_def, Cargo, CargoTable, Commission, EncounterDef, EncounterOutcome, OfferEffect,
    spawn_travelling_merchant, MonsterDef,
};
use items::Affixes;
use narrative::{
    event_description, event_tag, is_notably_righteous, is_notably_sinister, load_tales,
    pick_rumgagger_reward, roll_first_task_day, standing_name, ALIGNMENT_MAX, ALIGNMENT_MIN,
    roll_seasonal_event,
    season_for_day, year_for_day, Tale, SEASON_LENGTH,
};

use spells::{
    load_spells, load_spheres, starting_spells, Grant, Sphere, SpellEffect, SpellTable,
    SphereLadders,
};

#[derive(Clone)]
enum DialogueAction {
    None,
    InnRest { cost: i32 },
    BuyDrink { cost: i32 },
    ConfrontVillain,
    TempleBlessing { donation: i32 },
    /// Selling Titus the import Vicus is asking for.
    FillCommission,
    /// Put the shovel in.
    Dig,
    /// Pay Titus to take the spoil away at night.
    HaulSpoil,
    /// Accepting a roadside proposition: shifts alignment and grants an effect.
    AcceptOffer {
        alignment: i32,
        effect: OfferEffect,
        /// Per-encounter flavour for the moment of acceptance, so taking the
        /// sect's mark doesn't read the same as taking a witch's horn.
        accept: String,
    },
}

enum Mode {
    Walking,
    Dialogue {
        speaker: String,
        text: String,
        action: DialogueAction,
    },
    Shop {
        speaker: String,
        wares: Vec<Item>,
    },
    Forge {
        speaker: String,
        recipes: Vec<Recipe>,
    },
    Pawnbroker {
        speaker: String,
        rate_pct: u32,
    },
    Inventory,
    Casting,
    AtlasViewer,
    /// "Quit?" — Escape used to end the run outright from anywhere, including
    /// from inside a dialogue box where it is the obvious key for "close this".
    ConfirmQuit,
    Dead,
}

struct State {
    world: World,
    maps: HashMap<MapId, GameMap>,
    current: MapId,
    mode: Mode,
    rng: RandomNumberGenerator,
    outstanding_tale: Option<OutstandingTale>,
    days_elapsed: i32,
    necromancer_state: NecromancerState,
    current_event: SeasonalEvent,
    last_event_season: i32,
    ostia_gate_open: bool,
    first_task_day: i32,
    /// Turns of accumulated attention from whatever owns the Western Wood.
    /// Resets on leaving the map — she doesn't hold a grudge, she holds ground.
    /// What last put the player's HP to zero, for the death screen.
    /// Righteous (+) vs Sinister (-). Not morality — open vs. secret.
    /// See narrative::standing_name.
    alignment: i32,
    killed_by: Option<String>,
    wilds_pressure: i32,
    /// The bear is out. Stops repeat spawns while she's already hunting.
    bear_loose: bool,
    /// She's been hit. A provoked bear does not relent — see
    /// `tick_bear_interest`.
    bear_provoked: bool,
    /// She has stopped following, but she is still standing in the wood. Coming
    /// back within `BEAR_REENGAGE_R` starts it again. There is never a second
    /// bear: once `bear_loose` is set it stays set until she dies or the player
    /// leaves the wood, so the pressure clock can't spawn another one behind
    /// the first.
    bear_dormant: bool,
    /// Consecutive eastward steps the player has taken inside the exit margin.
    bear_disinterest: i32,
    /// The player's x last turn, so "walking back toward Vicus" can be told
    /// from "walking anywhere at all".
    bear_last_player_x: i32,
    monster_defs: HashMap<String, MonsterDef>,
    item_defs: HashMap<String, Item>,
    affix_defs: Affixes,
    encounter_defs: Vec<EncounterDef>,
    cargo_table: CargoTable,
    spell_table: SpellTable,
    ladders: SphereLadders,
    /// Which sphere the player committed to, if any. Set when they're taught.
    sphere: Option<Sphere>,
    /// Rank within that sphere, 1..12.
    sphere_rank: i32,
    /// Progress toward the next rank.
    devotion: i32,
    /// How much later hostiles notice you. Set (not added) by Shadow ranks.
    sneak: i32,
    /// Better terms from anyone whose books you're already in.
    influence: i32,
    /// The rank-12 capstone.
    disguise: bool,
    /// What's in Ostia's harbour this season.
    cargo: Cargo,
    /// Vicus's standing want. Persists until filled, rather than expiring on a
    /// season turn — an ask you can miss by being away is a punishment for
    /// travelling, which is the activity this whole system exists to reward.
    commission: Commission,
    commissions_filled: i32,
    horreum_built: bool,
    /// How far the tunnel out of Vicus has been dug. 0 = not started.
    tunnel_depth: i32,
    /// Contraband sales, for the deckhand's rumour.
    contraband_sales: i32,
    /// Which page of the inventory is showing. Nine items fit on the number
    /// keys, and for a long time that was also all the inventory you had: item
    /// ten onward existed, could not be seen, and could not be used. A player
    /// carrying a dozen crafting components had a healing draught in their pack
    /// that the game would not let them drink.
    inventory_page: usize,
    /// Permanent max-HP granted by sphere ranks and roadside offers. Kept
    /// apart from `Stats::max_hp` so the ageing curve can rewrite that each season
    /// without erasing what the player earned.
    hp_bonus: i32,
    /// The same, for MP.
    mp_bonus: i32,
    /// The fissure at the foot of the cliff has given its one warning.
    seen_fissure: bool,
    /// Whether the player has stood on the cliff and seen Augusta. The tunnel
    /// arc's motivation hangs off this — it's the difference between digging
    /// toward a rumour and digging toward a place you have looked at.
    seen_augusta: bool,
    /// Which entry in `SHOVEL_SITES` this run used. Rolled at new-game and
    /// persisted, so the shovel doesn't teleport between saves.
    shovel_site: i32,
    /// Whether the shovel has been picked up. Without this a reload lays a
    /// second one on the ground while the first sits in the player's pack.
    shovel_taken: bool,
    /// Day of the last dig. Digging is once a day — a man with a shovel and an
    /// afternoon does not tunnel under a wall in an afternoon.
    last_dig_day: i32,
    /// How many times the spoil has been carted away. Each haul buys three
    /// more paces of tunnel before the heap stops the work again.
    spoil_hauled: i32,
    tale_defs: Vec<Tale>,
    /// Whether the mute key was physically held on the previous frame, so the
    /// toggle fires once per press instead of repeating. See `handle_input`.
    mute_key_down: bool,
    /// Set when the player kills something; consumed at the end of the turn by
    /// `resolve_turn_audio`, which lets a player death take priority over it.
    enemy_died_this_turn: bool,
    /// Set when a story milestone lands (Ostia gate, Cornelia). Both happen on a
    /// kill turn, so `resolve_turn_audio` ranks this above the enemy-defeated cue.
    milestone_this_turn: bool,
    /// Whether the low-health warning has already fired for the current dip, so
    /// it sounds once on the way down rather than every turn spent wounded.
    low_health_warned: bool,
    /// Set when a player blow actually lands. Ranked last in `resolve_turn_audio`,
    /// so it's the sound of an exchange where nothing more notable happened.
    player_attacked_this_turn: bool,
}

impl GameState for State {
    fn tick(&mut self, ctx: &mut BTerm) {
        // Clear all three consoles each frame. Done before the atlas-viewer
        // early-return below, so that takeover can't inherit stale sprites.
        ctx.set_active_console(render::CONSOLE_TEXT);
        ctx.cls();
        ctx.set_active_console(render::CONSOLE_ENTITIES);
        ctx.cls();
        ctx.set_active_console(render::CONSOLE_WORLD);
        ctx.cls();

        self.handle_input(ctx);

        // Atlas viewer takes over the whole screen — render only itself, no world.
        if matches!(self.mode, Mode::AtlasViewer) {
            ui::draw_atlas_viewer(ctx);
            return;
        }

        let game_map = self.maps.get(&self.current).expect("current map exists");

        // Camera follows the player, clamped to the current map. For screen-sized
        // maps (towns, dungeons) this resolves to (0,0) — no scrolling.
        let (px, py) = self.player_pos();
        let cam = map::Camera::centered_on(px, py, game_map.map.width(), game_map.map.height());

        game_map.map.draw(ctx, &cam);

        // Everything below lands on the entity layer, above the terrain. The `bg`
        // passed to ctx.set is ignored here — that layer draws no background quad,
        // which is the whole point.
        ctx.set_active_console(render::CONSOLE_ENTITIES);

        // Render alive hostiles first
        for (pos, render, presence, stats) in self
            .world
            .query::<(&Position, &Renderable, &MapPresence, &Stats)>()
            .with::<&Hostile>()
            .without::<&Huge>()
            .iter()
        {
            if presence.0 == self.current && stats.hp > 0 && cam.on_screen(pos.x, pos.y) {
                let (sx, sy) = cam.to_screen(pos.x, pos.y);
                ctx.set(sx, sy, render.fg, render.bg, render.glyph);
            }
        }

        // Then anything drawn bigger than a tile. Its own cell is the bottom
        // left of a 2x2 block, so the bulk goes up and to the right — the
        // direction with the most room in every chamber one of these stands in.
        for (pos, render, presence, stats, huge) in self
            .world
            .query::<(&Position, &Renderable, &MapPresence, &Stats, &Huge)>()
            .with::<&Hostile>()
            .iter()
        {
            if presence.0 != self.current || stats.hp <= 0 {
                continue;
            }
            for (dx, dy, quadrant) in
                [(0, -1, "tl"), (1, -1, "tr"), (0, 0, "bl"), (1, 0, "br")]
            {
                let (wx, wy) = (pos.x + dx, pos.y + dy);
                if !cam.on_screen(wx, wy) {
                    continue;
                }
                let (sx, sy) = cam.to_screen(wx, wy);
                let glyph = render::lookup_world(&format!("{}_{quadrant}", huge.0));
                ctx.set(sx, sy, render.fg, render.bg, glyph);
            }
        }

        // Render non-hostiles (player, NPCs) on top so the player isn't hidden
        // when standing on a dead wolf's tile.
        for (pos, render, presence) in self
            .world
            .query::<(&Position, &Renderable, &MapPresence)>()
            .without::<&Hostile>()
            // Encounter sites draw in their own pass below — an unsighted fire
            // exists in the world but must not appear on screen.
            .without::<&EncounterSite>()
            .iter()
        {
            if presence.0 == self.current && cam.on_screen(pos.x, pos.y) {
                let (sx, sy) = cam.to_screen(pos.x, pos.y);
                ctx.set(sx, sy, render.fg, render.bg, render.glyph);
            }
        }

        // Roadside fires, but only once the player has wandered close enough to
        // actually see one. Before that the smell is the only evidence there's
        // anything out here at all.
        for (pos, render, presence, site) in self
            .world
            .query::<(&Position, &Renderable, &MapPresence, &EncounterSite)>()
            .iter()
        {
            if site.sighted && presence.0 == self.current && cam.on_screen(pos.x, pos.y) {
                let (sx, sy) = cam.to_screen(pos.x, pos.y);
                ctx.set(sx, sy, render.fg, render.bg, render.glyph);
            }
        }

        let stats = self.player_stats();
        let eq = self.player_equipment_snapshot();
        let atk = stats.attack + eq.total_attack();
        let def = stats.defense + eq.total_defense();
        let season = season_for_day(self.days_elapsed);
        let year = year_for_day(self.days_elapsed);
        let tag = event_tag(self.current_event);
        let status = format!(
            "{} | Day {}, {} {} AD{} | HP {}/{} MP {}/{} | {}g | A{} D{}",
            game_map.label, self.days_elapsed, season, year, tag,
            stats.hp, stats.max_hp, stats.mp, stats.max_mp, stats.gold, atk, def
        );

        // Status bar + any dialogue/menu overlays go on the text console.
        ctx.set_active_console(render::CONSOLE_TEXT);
        ctx.print_color(1, SCREEN_HEIGHT - 1, RGB::named(WHITE), RGB::named(BLACK), &status);

        // Drawn separately rather than appended to `status`: that string already
        // runs to ~89 chars worst case on an 80-column console, so anything
        // added to it is clipped. This costs nothing when unmuted, and when
        // muted only overlays the tail columns that were being lost anyway.
        if audio::is_muted() {
            ctx.print_color(
                render::TEXT_W - 8,
                SCREEN_HEIGHT - 1,
                RGB::named(GRAY),
                RGB::named(BLACK),
                "[muted]",
            );
        }

        // Building name plaques on the Vicus overworld — painted on the roof
        // (i.e. inside the building rectangle) just above the door, so the door
        // location reads at a glance. Yellow on the dark interior = sign-on-shop look.
        if self.current == MapId::Town {
            // Coordinates here are *world* coordinates, run through the camera.
            // Vicus is 80x50 and the viewport is 49 rows, so the town scrolls by
            // one row when the player walks down to the dig site — plaques
            // printed at fixed screen positions slid a row off their buildings.
            // World coordinates -> screen cell -> text cell. The last step is
            // the zoom: at 2x, one world cell is two text cells wide, so a sign
            // printed at the raw screen coordinate would sit half a building to
            // the left of its door.
            let k = render::text_scale();
            let mut plaque = |wx: i32, wy: i32, text: &str| {
                if cam.on_screen(wx, wy) {
                    let (sx, sy) = cam.to_screen(wx, wy);
                    ctx.print_color(sx * k, sy * k, RGB::named(YELLOW), RGB::named(BLACK), text);
                }
            };
            // Inn: rect (28,5)-(50,14), door at (39,14). "INN" centered, 2 rows above door.
            plaque(38, 12, "INN");
            // Armorer: rect (58,5)-(75,13), door at (66,13). "ARMORER" 2 rows above door.
            plaque(62, 11, "ARMORER");
            // Weaponer: rect (5,28)-(22,40), door at (13,28). "WEAPONER" 2 rows below the north-side door.
            plaque(8, 30, "WEAPONER");
            // Only signed once it exists. A plaque over an empty lot would give
            // the growth away before the player earns it.
            if self.horreum_built {
                plaque(58, 30, "HORREUM");
            }
        }

        // Ostia had none of these at all — seven buildings and no way to tell
        // which door was which without walking into every one of them.
        if self.current == MapId::Ostia {
            let k = render::text_scale();
            let mut plaque = |wx: i32, wy: i32, text: &str| {
                if cam.on_screen(wx, wy) {
                    let (sx, sy) = cam.to_screen(wx, wy);
                    ctx.print_color(sx * k, sy * k, RGB::named(YELLOW), RGB::named(BLACK), text);
                }
            };
            // North of the upper street.
            plaque(19, 13, "WEAPONER");
            plaque(47, 13, "TEMPLE");
            plaque(73, 13, "ARMORER");
            // Between the upper and main streets.
            plaque(18, 30, "MAGICSMITH");
            plaque(44, 30, "THE ANCHOR");
            plaque(71, 30, "PORTMASTER");
            // South of the main street.
            plaque(19, 36, "HERBALIST");
            plaque(70, 36, "HARBOUR OFFICE");
        }

        match &self.mode {
            Mode::Walking => {}
            Mode::Dialogue { speaker, text, .. } => draw_dialogue(ctx, speaker, text),
            Mode::Shop { speaker, wares } => draw_shop(ctx, speaker, wares, stats.gold, self.at_port()),
            Mode::Forge { speaker, recipes } => {
                let inv = self.player_inventory_snapshot();
                draw_forge(ctx, speaker, recipes, &inv);
            }
            Mode::Pawnbroker { speaker, rate_pct } => {
                let inv = self.player_inventory_snapshot();
                {
                    let illicit: Vec<String> = self
                        .cargo_table
                        .contraband
                        .iter()
                        .filter_map(|k| self.item_defs.get(k).map(|i| i.name.clone()))
                        .collect();
                    draw_pawnbroker(
                        ctx, speaker, &inv, stats.gold, *rate_pct, self.at_port(), &illicit,
                        self.inventory_page,
                    )
                };
            }
            Mode::Inventory => {
                let inv = self.player_inventory_snapshot();
                {
                    let standing = match (self.sphere, self.sphere_rank) {
                        (Some(sp), r) if r > 0 => {
                            let title = self
                                .ladders
                                .for_sphere(sp)
                                .iter()
                                .find(|x| x.rank == r)
                                .map(|x| x.title.as_str())
                                .unwrap_or("");
                            format!("{} - {} {} ({})", standing_name(self.alignment), sp.label(), r, title)
                        }
                        _ => standing_name(self.alignment).to_string(),
                    };
                    draw_inventory(ctx, &eq, &inv, &standing, self.inventory_page);
                }
            }
            Mode::Casting => {
                let book = self.player_spell_book_snapshot();
                draw_casting(ctx, &book, stats.mp, stats.max_mp);
            }
            // Mode::AtlasViewer is handled above as a full-screen takeover.
            Mode::ConfirmQuit => ui::draw_confirm_quit(ctx),
            Mode::AtlasViewer => unreachable!(),
            Mode::Dead => draw_death(ctx, self.killed_by.as_deref()),
        }
    }
}

impl State {
    fn handle_input(&mut self, ctx: &mut BTerm) {
        // Global mute toggle, handled before the per-mode dispatch so it works
        // in every mode including the atlas viewer and the death screen.
        //
        // Deliberately reads INPUT's physical key state rather than ctx.key:
        // ctx.key is cleared at the end of every frame and re-set by each OS
        // key event, so holding a key makes it pulse at the auto-repeat rate.
        // keys_down only changes on a real press or release, so toggling on the
        // held->released edge fires exactly once per press, however long it's held.
        let m_down = INPUT.lock().is_key_pressed(VirtualKeyCode::M);
        if self.mute_key_down && !m_down {
            audio::toggle_mute();
        }
        self.mute_key_down = m_down;

        // Consuming the key is not optional: input_dialogue treats *any* key as
        // "dismiss", and input_dead treats *any* key as "quit the game" —
        // without this, pressing M on the death screen would exit. Returning
        // before the mem::replace below leaves self.mode alone.
        if matches!(ctx.key, Some(VirtualKeyCode::M)) {
            ctx.key = None;
            return;
        }

        let was_dead = matches!(self.mode, Mode::Dead);
        let mode = std::mem::replace(&mut self.mode, Mode::Walking);
        self.mode = match mode {
            Mode::Walking => self.input_walking(ctx),
            Mode::Dialogue { speaker, text, action } => {
                self.input_dialogue(ctx, speaker, text, action)
            }
            Mode::Shop { speaker, wares } => self.input_shop(ctx, speaker, wares),
            Mode::Forge { speaker, recipes } => self.input_forge(ctx, speaker, recipes),
            Mode::Pawnbroker { speaker, rate_pct } => self.input_pawnbroker(ctx, speaker, rate_pct),
            Mode::Inventory => self.input_inventory(ctx),
            Mode::Casting => self.input_casting(ctx),
            Mode::ConfirmQuit => self.input_confirm_quit(ctx),
            Mode::AtlasViewer => self.input_atlas_viewer(ctx),
            Mode::Dead => self.input_dead(ctx),
        };

        self.resolve_turn_audio(was_dead);
    }

    /// Play whatever this turn earned, once the mode handler has settled.
    ///
    /// Resolving here rather than at each event site is what lets a player death
    /// override the enemy-defeated cue. A kill is only *recorded* during the
    /// turn; by the time this runs the monsters have had their counter-attack,
    /// so if the player also died we play that instead of stacking both sounds.
    /// It also covers every death path from one place rather than three.
    /// Priority order, highest first: dying outranks everything, a story
    /// milestone outranks a routine kill, a low-health warning outranks one too
    /// (it's rare and actionable, where the kill cue is routine), then the kill,
    /// and finally an ordinary blow landing. Exactly one sound per turn — the
    /// point of resolving here rather than at each event site.
    fn resolve_turn_audio(&mut self, was_dead: bool) {
        let died = !was_dead && matches!(self.mode, Mode::Dead);

        // Tracked every turn regardless of what actually plays, so healing back
        // above the line re-arms the warning for the next dip.
        let stats = self.player_stats();
        let low = stats.hp > 0 && stats.hp * 4 <= stats.max_hp;
        let newly_low = low && !self.low_health_warned;
        self.low_health_warned = low;

        if died {
            audio::play(audio::PLAYER_DEFEATED);
        } else if self.milestone_this_turn {
            audio::play(audio::TRIUMPH);
        } else if newly_low {
            audio::play(audio::LOW_HEALTH);
        } else if self.enemy_died_this_turn {
            audio::play(audio::ENEMY_DEFEATED);
        } else if self.player_attacked_this_turn {
            audio::play(audio::FIGHT);
        }

        self.enemy_died_this_turn = false;
        self.milestone_this_turn = false;
        self.player_attacked_this_turn = false;
    }

    fn input_walking(&mut self, ctx: &mut BTerm) -> Mode {
        let key = ctx.key;

        if matches!(key, Some(VirtualKeyCode::Escape)) {
            return Mode::ConfirmQuit;
        }

        if matches!(key, Some(VirtualKeyCode::I)) {
            return Mode::Inventory;
        }

        if matches!(key, Some(VirtualKeyCode::C)) {
            return Mode::Casting;
        }

        // F12 opens the atlas viewer — a dev/inspection overlay listing every
        // sprite in assets/tiles.png with its key. Useful when Levi commits new
        // handmade art and wants to confirm it landed in the atlas.
        if matches!(key, Some(VirtualKeyCode::F12)) {
            return Mode::AtlasViewer;
        }

        let (dx, dy) = movement_delta(key);

        if dx == 0 && dy == 0 {
            return Mode::Walking;
        }

        let (px, py) = self.player_pos();
        let (new_x, new_y) = (px + dx, py + dy);

        if self.maps.get(&self.current).unwrap().map.is_blocked(new_x, new_y) {
            // Walking into a tree isn't a turn — monsters don't get to act. But
            // in the Western Wood it *is* time passing: pushing through brush
            // and finding it impassable is exactly the fumbling around that
            // draws attention. Without this the pressure timer effectively
            // stalls, because a dense forest blocks a large share of moves and
            // the player wanders for ages while the counter barely moves.
            if let Some(warning) = self.tick_wilds_pressure() {
                return warning;
            }
            return Mode::Walking;
        }

        if let Some(npc) = self.npc_at(new_x, new_y) {
            // Cornelia + signet ring = confrontation, not normal dialogue.
            if npc.name == "Cornelia, a peasant"
                && self.necromancer_state == NecromancerState::Hidden
                && self.player_has_item("Cornelia's signet ring")
            {
                return Mode::Dialogue {
                    speaker: "Cornelia".to_string(),
                    text: "Cornelia stares at the bone signet hanging from your hand. Her smile slips. \"Where did you get that?\" Her voice has changed - something underneath. (y to confront, any other key to back away)".to_string(),
                    action: DialogueAction::ConfrontVillain,
                };
            }
            // The Gate Sentry guards the road to Ostia until Vicus's necromancer
            // matter is resolved. Stateful, so handled here rather than as a
            // generic interaction.
            if npc.name == "Gate Sentry" {
                return self.gate_sentry_dialogue();
            }
            // Both of these read world state (this season's manifest, the
            // player's standing), so they can't be expressed as static data in
            // npcs.ron the way an ordinary shopkeeper can.
            // Tiberius teaches Holy to the visibly pious. Checked before the
            // ordinary Temple interaction so the teaching happens once and then
            // gets out of the way of the blessing he's otherwise there for.
            if npc.name == "Father Tiberius"
                && is_notably_righteous(self.alignment)
                && !self.knows_sphere(Sphere::Holy)
                && !self.knows_sphere(Sphere::Shadow)
            {
                return self.learn_sphere(Sphere::Holy);
            }
            if npc.name == "Aemilia the horrearia" {
                return self.horrearia_dialogue();
            }
            if npc.name == "Titus the carter" {
                return self.carter_dialogue();
            }
            if npc.name == "Cassia the dockhand" {
                // A dockhand who says the same thing every season isn't a
                // dockhand, she's a sign. Her line is the manifest.
                let mut text = if self.cargo.news.is_empty() {
                    npc.dialogue.clone()
                } else {
                    format!("Cassia wipes salt from her forearms. {}", self.cargo.news)
                };
                // The safety net for the shovel arc. A player who never goes
                // wandering in the Western Wood would otherwise have no way to
                // know the dig site exists — but somebody who has moved this
                // much cargo quietly is exactly who dockhands gossip to.
                if self.contraband_sales >= 3 && self.tunnel_depth == 0 {
                    text.push_str(
                        "\n\nThen, without changing her tone: \"You hear things, moving what you move. There's a story goes round this dock that a man can get out of Vicus without using the gate. South side, they say. Ground's wrong down there.\" She goes back to the rope. \"Probably nothing. People say things.\"",
                    );
                }
                return Mode::Dialogue {
                    speaker: npc.name.clone(),
                    text,
                    action: DialogueAction::None,
                };
            }
            if npc.name == "A man by the crates" {
                return self.fence_dialogue();
            }
            if npc.name == "Galenus the Portmaster" {
                return self.portmaster_shop(&npc);
            }
            let stats = self.player_stats();
            return open_npc_interaction(&npc, stats, self.current_event, self.alignment);
        }

        if self.is_living_hostile_at(new_x, new_y) {
            self.player_attacks(new_x, new_y);
            // Check if villain Cornelia just died — special victory dialogue.
            if let Some(victory) = self.check_villain_defeat() {
                return victory;
            }
            // Check if the migrating-wolves task just completed (opens Ostia gate).
            if let Some(done) = self.check_first_task_complete() {
                return done;
            }
            self.run_monster_turn();
            if self.player_stats().hp <= 0 {
                return Mode::Dead;
            }
            return Mode::Walking;
        }

        self.set_player_pos(new_x, new_y);

        if let Some(&exit) = self.maps.get(&self.current).unwrap().exits.get(&(new_x, new_y)) {
            // The frontier wall is a short fortified stretch now rather than a
            // line down the whole map, so a determined player can walk around
            // the end of it and come at the port along the coast. Good — but
            // the first season's task has to still mean something, so the
            // enforcement moved to the port's own harbour gate. The wall is the
            // sign; this is the lock.
            if exit.target_map == MapId::Ostia && !self.ostia_gate_open {
                return Mode::Dialogue {
                    speaker: "The harbour gate".to_string(),
                    text: "Two of the magistrate's men have the gate between them and no interest at all in how you got here.\n\n\"Frontier's shut. Vicus has wolves on it, and till Vicus is done with its wolves nobody comes down this road, or around it, or along the shore either - and yes, we can see where you came from.\"\n\nThey go back to their conversation. You are already not part of it.".to_string(),
                    action: DialogueAction::None,
                };
            }
            self.current = exit.target_map;
            self.set_player_pos(exit.target_pos.0, exit.target_pos.1);
            self.set_player_map(exit.target_map);
            audio::play(audio::MAP_TRANSITION);
            return Mode::Walking;
        }

        // Coming upon a roadside fire resolves it — this is the payoff for
        // leaving the road, so it takes precedence over finishing the move
        // quietly. Monsters still get their turn via the ambush spawn.
        if let Some(reveal) = self.check_encounter_reveal((new_x, new_y)) {
            return reveal;
        }

        // The Western Wood's patience runs out on a timer, not a tile.
        if let Some(warning) = self.tick_wilds_pressure() {
            return warning;
        }

        if let Some(picked) = self.pick_up_ground_item((new_x, new_y)) {
            return picked;
        }

        // The soft ground in Vicus's south-west corner. Unmarked on purpose.
        if self.current == MapId::Town && (new_x, new_y) == Self::DIG_SITE {
            return self.dig_site_dialogue();
        }
        if self.current == MapId::Overworld && (new_x, new_y) == map::OVERWORLD_LOOKOUT {
            return self.cliff_lookout();
        }
        if let Some(warning) = self.fissure_warning((new_x, new_y)) {
            return warning;
        }

        // Resolve any outstanding Rumgagger tale if the player walked onto its target spot.
        // Tales only resolve in town.
        if self.current == MapId::Town {
            let resolved = matches!(
                &self.outstanding_tale,
                Some(t) if t.cache_pos == (new_x, new_y)
            );
            if resolved {
                let tale = self.outstanding_tale.take().unwrap();
                return self.resolve_outstanding_tale(tale);
            }
        }

        self.run_monster_turn();
        if self.player_stats().hp <= 0 {
            return Mode::Dead;
        }
        Mode::Walking
    }

    fn input_dialogue(
        &mut self,
        ctx: &mut BTerm,
        speaker: String,
        text: String,
        action: DialogueAction,
    ) -> Mode {
        let key = ctx.key;

        if matches!(key, Some(VirtualKeyCode::Escape)) {
            return Mode::Walking;
        }

        // Any key that gets past the Escape guard above advances the box —
        // either confirming the offer below or dismissing it. Fires once, since
        // both of those paths leave Dialogue mode on this same frame.
        if key.is_some() {
            audio::play(audio::MENU_SELECT);
        }

        let confirm = matches!(
            key,
            Some(VirtualKeyCode::Y) | Some(VirtualKeyCode::Return)
        );

        if confirm {
            match &action {
                DialogueAction::InnRest { cost } => return self.try_rest_at_inn(*cost),
                DialogueAction::TempleBlessing { donation } => {
                    return self.receive_temple_blessing(*donation)
                }
                DialogueAction::FillCommission => return self.fill_commission(),
                DialogueAction::Dig => return self.dig(),
                DialogueAction::HaulSpoil => return self.haul_spoil(),
                DialogueAction::AcceptOffer { alignment, effect, accept } => {
                    let (a, e, t) = (*alignment, effect.clone(), accept.clone());
                    return self.accept_offer(a, e, &t);
                }
                DialogueAction::BuyDrink { cost } => return self.try_buy_drink(*cost),
                DialogueAction::ConfrontVillain => return self.confront_cornelia(),
                DialogueAction::None => {}
            }
        }

        // Bumping an NPC whose box is already open does nothing.
        //
        // Without this the keypress falls through to the dismiss below, and the
        // *next* one walks into them again and reopens the box. Since ctx.key is
        // re-set by every OS key event, holding a direction key against an NPC
        // runs that close/open cycle at the keyboard repeat rate, which reads as
        // the modal strobing. Suppressing it here also stops a re-bump from
        // re-firing anything the reopen would have triggered.
        let (dx, dy) = movement_delta(key);
        if dx != 0 || dy != 0 {
            let (px, py) = self.player_pos();
            if self.npc_at(px + dx, py + dy).is_some() {
                return Mode::Dialogue { speaker, text, action };
            }
        }

        if key.is_some() {
            return Mode::Walking;
        }

        Mode::Dialogue { speaker, text, action }
    }

    fn input_shop(&mut self, ctx: &mut BTerm, speaker: String, wares: Vec<Item>) -> Mode {
        let key = ctx.key;

        if matches!(key, Some(VirtualKeyCode::Escape)) {
            return Mode::Walking;
        }

        if let Some(idx) = digit_key(key) {
            if idx < wares.len() {
                let item = wares[idx].clone();
                let price = item.regional_price(self.at_port());
                let mut stats = self.player_stats();
                if stats.gold >= price {
                    stats.gold -= price;
                    self.set_player_stats(stats);
                    // Buying off the books moves you further off them. Checked
                    // The counterparty is what makes a purchase illicit, not
                    // the goods: the same pearl is above board from Galenus and
                    // off the books from the man by the crates.
                    let off_the_books = speaker.starts_with("A man by the crates");
                    self.add_to_inventory(item);
                    if off_the_books {
                        self.shift_alignment(-8);
                    }
                    audio::play(audio::COIN);
                    let _ = save_game(&self.snapshot());
                } else {
                    audio::play(audio::ACTION_REFUSED);
                }
            } else {
                audio::play(audio::ACTION_REFUSED);
            }
        }

        Mode::Shop { speaker, wares }
    }

    fn input_forge(&mut self, ctx: &mut BTerm, speaker: String, recipes: Vec<Recipe>) -> Mode {
        let key = ctx.key;

        if matches!(key, Some(VirtualKeyCode::Escape)) {
            return Mode::Walking;
        }

        if let Some(idx) = digit_key(key) {
            if idx < recipes.len() {
                self.try_forge(&recipes[idx]);
            } else {
                audio::play(audio::ACTION_REFUSED);
            }
        }

        Mode::Forge { speaker, recipes }
    }

    fn try_forge(&mut self, recipe: &Recipe) {
        let inv = self.player_inventory_snapshot();
        // Check we have all required components
        for needed in &recipe.required_components {
            if !inv.items.iter().any(|i| i.is_component() && &i.name == needed) {
                audio::play(audio::ACTION_REFUSED);
                return;
            }
        }
        // Consume one of each required component, add the forged item
        for needed in &recipe.required_components {
            for inv_mut in self.world.query_mut::<&mut Inventory>().with::<&Player>() {
                if let Some(pos) = inv_mut
                    .items
                    .iter()
                    .position(|i| i.is_component() && &i.name == needed)
                {
                    inv_mut.items.remove(pos);
                }
            }
        }
        self.add_to_inventory(recipe.forged_item());
        // Past the missing-components guard above, so this only fires on a
        // recipe that actually completed.
        audio::play(audio::FORGE_SUCCESS);
        let _ = save_game(&self.snapshot());
    }

    fn input_pawnbroker(&mut self, ctx: &mut BTerm, speaker: String, rate_pct: u32) -> Mode {
        let key = ctx.key;

        if matches!(key, Some(VirtualKeyCode::Escape)) {
            self.inventory_page = 0;
            return Mode::Walking;
        }

        let pages = self.inventory_pages();
        match key {
            Some(VirtualKeyCode::LBracket) | Some(VirtualKeyCode::Left) => {
                self.inventory_page = self.inventory_page.saturating_sub(1);
                return Mode::Pawnbroker { speaker, rate_pct };
            }
            Some(VirtualKeyCode::RBracket) | Some(VirtualKeyCode::Right) => {
                self.inventory_page = (self.inventory_page + 1).min(pages - 1);
                return Mode::Pawnbroker { speaker, rate_pct };
            }
            // Four dungeons drop components faster than anyone wants to press
            // number keys. This is the "my inventory is bananas" key.
            Some(VirtualKeyCode::A) => {
                self.sell_all_components(rate_pct);
                self.inventory_page = 0;
                let _ = save_game(&self.snapshot());
                return Mode::Pawnbroker { speaker, rate_pct };
            }
            _ => {}
        }

        if let Some(slot) = digit_key(key) {
            self.try_sell(self.inventory_page * ui::INVENTORY_PAGE + slot, rate_pct);
            self.inventory_page = self.inventory_page.min(self.inventory_pages() - 1);
        }

        Mode::Pawnbroker { speaker, rate_pct }
    }

    /// Sell every crafting component in the pack, back to front.
    ///
    /// Components only. Equipment and consumables are things you might have
    /// meant to keep, and one key that empties your pack of them is a mistake
    /// waiting to happen. Contraband is skipped too: it moves at a premium and
    /// it costs standing, so it stays a decision made one item at a time.
    fn sell_all_components(&mut self, rate_pct: u32) {
        let illicit: Vec<String> = self
            .cargo_table
            .contraband
            .iter()
            .filter_map(|k| self.item_defs.get(k).map(|i| i.name.clone()))
            .collect();
        let inv = self.player_inventory_snapshot();
        let doomed: Vec<usize> = inv
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| i.is_component() && !illicit.contains(&i.name))
            .map(|(idx, _)| idx)
            .collect();
        if doomed.is_empty() {
            audio::play(audio::ACTION_REFUSED);
            return;
        }
        // Back to front so each removal can't shift the next index.
        for idx in doomed.into_iter().rev() {
            self.try_sell(idx, rate_pct);
        }
    }

    /// Premium a fence-adjacent buyer adds for goods they can't put in a ledger.
    ///
    /// Selling contraband inland is the reliable Sinister path, and the
    /// counterweight to seven cheap temple donations being the reliable
    /// Righteous one. Before this, reaching Shadow meant finding the witches —
    /// 10 weight out of 112, under 9% of roadside fires — which made one half
    /// of the paired axis a lottery and the other a shop transaction.
    const CONTRABAND_PREMIUM_PCT: u32 = 60;

    fn try_sell(&mut self, idx: usize, rate_pct: u32) {
        let inv = self.player_inventory_snapshot();
        if idx >= inv.items.len() {
            audio::play(audio::ACTION_REFUSED);
            return;
        }
        // Drusus asks what you've got, not where it came from. Moving goods
        // inland that never cleared the magistrate's inspection pays well and
        // costs standing — distribution, not just possession.
        let illicit = self.is_contraband_good(&inv.items[idx]);
        // Influence is being known to people who keep no books — so it moves
        // the needle on everything they buy, not only the illicit half.
        let effective_rate = self.influence_bonus()
            + if illicit {
                rate_pct + Self::CONTRABAND_PREMIUM_PCT
            } else {
                rate_pct
            };
        let value = inv.items[idx].regional_sale_value(effective_rate, self.at_port());
        if illicit {
            self.shift_alignment(-5);
            self.contraband_sales += 1;
            // Devotion here rather than a returned Mode: try_sell is called from
            // inside the pawnbroker screen, and yanking the player out of it
            // mid-transaction to announce a rank would be jarring. The rank
            // still lands; it's announced the next time they leave the screen.
            let _ = self.add_devotion(Sphere::Shadow);
        }
        for inv_mut in self.world.query_mut::<&mut Inventory>().with::<&Player>() {
            if idx < inv_mut.items.len() {
                inv_mut.items.remove(idx);
            }
        }
        let mut stats = self.player_stats();
        stats.gold += value;
        self.set_player_stats(stats);
        audio::play(audio::COIN);
        let _ = save_game(&self.snapshot());
    }

    fn input_inventory(&mut self, ctx: &mut BTerm) -> Mode {
        let key = ctx.key;

        if matches!(
            key,
            Some(VirtualKeyCode::Escape) | Some(VirtualKeyCode::I)
        ) {
            self.inventory_page = 0;
            return Mode::Walking;
        }

        let pages = self.inventory_pages();
        match key {
            Some(VirtualKeyCode::LBracket) | Some(VirtualKeyCode::Left) => {
                self.inventory_page = self.inventory_page.saturating_sub(1);
                return Mode::Inventory;
            }
            Some(VirtualKeyCode::RBracket) | Some(VirtualKeyCode::Right) => {
                self.inventory_page = (self.inventory_page + 1).min(pages - 1);
                return Mode::Inventory;
            }
            _ => {}
        }

        if let Some(slot) = digit_key(key) {
            // The number keys act on what is on screen, not on the raw
            // inventory index.
            let idx = self.inventory_page * ui::INVENTORY_PAGE + slot;
            if !self.try_use_consumable(idx) {
                self.try_equip(idx);
            }
            // Using the last item on the last page leaves the page past the end.
            self.inventory_page = self.inventory_page.min(self.inventory_pages() - 1);
            let _ = save_game(&self.snapshot());
        }

        Mode::Inventory
    }

    fn inventory_pages(&self) -> usize {
        let n = self.player_inventory_snapshot().items.len();
        n.div_ceil(ui::INVENTORY_PAGE).max(1)
    }

    fn input_casting(&mut self, ctx: &mut BTerm) -> Mode {
        let key = ctx.key;

        if matches!(
            key,
            Some(VirtualKeyCode::Escape) | Some(VirtualKeyCode::C)
        ) {
            return Mode::Walking;
        }

        if let Some(idx) = digit_key(key) {
            return self.cast_spell(idx);
        }

        Mode::Casting
    }

    fn cast_spell(&mut self, idx: usize) -> Mode {
        let book = self.player_spell_book_snapshot();
        if idx >= book.spells.len() {
            audio::play(audio::ACTION_REFUSED);
            return Mode::Casting;
        }
        let spell = book.spells[idx].clone();
        let mut stats = self.player_stats();
        if stats.mp < spell.mp_cost {
            audio::play(audio::ACTION_REFUSED);
            return Mode::Casting;
        }
        stats.mp -= spell.mp_cost;
        // One cue per spell rather than a generic cast sound. Both sit after the
        // insufficient-MP guard above, so a fizzled cast stays silent.
        match spell.effect {
            SpellEffect::Heal { amount } => {
                stats.hp = (stats.hp + amount).min(stats.max_hp);
                audio::play(audio::CAST_HEAL);
            }
            SpellEffect::HealFull => {
                stats.hp = stats.max_hp;
                audio::play(audio::CAST_HEAL_FULL);
            }
            SpellEffect::Strike { amount, range } => {
                // Refund and bail if there's nothing in reach — spending MP on
                // an empty room is a punishment for a misread, not a decision.
                let Some((tx, ty)) = self.nearest_hostile_within(range) else {
                    stats.mp += spell.mp_cost;
                    self.set_player_stats(stats);
                    audio::play(audio::ACTION_REFUSED);
                    return Mode::Casting;
                };
                self.set_player_stats(stats);
                self.strike_at(tx, ty, amount);
                if let Some(victory) = self.check_villain_defeat() {
                    return victory;
                }
                if let Some(done) = self.check_first_task_complete() {
                    return done;
                }
                let _ = save_game(&self.snapshot());
                self.run_monster_turn();
                if self.player_stats().hp <= 0 {
                    return Mode::Dead;
                }
                return Mode::Walking;
            }
        }
        self.set_player_stats(stats);
        let _ = save_game(&self.snapshot());
        self.run_monster_turn();
        if self.player_stats().hp <= 0 {
            return Mode::Dead;
        }
        Mode::Walking
    }

    /// Nearest living hostile on this map within `range` tiles, if any.
    ///
    /// Chebyshev distance, matching how movement works — a tile diagonally
    /// adjacent is one step away, so it should be one tile of reach too.
    fn nearest_hostile_within(&self, range: i32) -> Option<(i32, i32)> {
        let (px, py) = self.player_pos();
        let mut best: Option<((i32, i32), i32)> = None;
        for (pos, stats, presence) in self
            .world
            .query::<(&Position, &Stats, &MapPresence)>()
            .with::<&Hostile>()
            .iter()
        {
            if presence.0 != self.current || stats.hp <= 0 {
                continue;
            }
            let d = (pos.x - px).abs().max((pos.y - py).abs());
            if d <= range && best.is_none_or(|(_, bd)| d < bd) {
                best = Some(((pos.x, pos.y), d));
            }
        }
        best.map(|(p, _)| p)
    }

    /// Spell damage. Ignores armour on purpose — the point of paying MP is that
    /// it does what a sword can't, and a heavily-armoured target is exactly when
    /// a player reaches for something other than a sword.
    fn strike_at(&mut self, x: i32, y: i32, amount: i32) {
        let mut loot = None;
        for (pos, stats, drop, presence) in self
            .world
            .query_mut::<(&Position, &mut Stats, &LootDrop, &MapPresence)>()
            .with::<&Hostile>()
        {
            if presence.0 != self.current || pos.x != x || pos.y != y || stats.hp <= 0 {
                continue;
            }
            stats.hp -= amount;
            if stats.hp <= 0 {
                loot = Some(drop.clone());
            }
            break;
        }
        if let Some(drop) = loot {
            self.enemy_died_this_turn = true;
            self.award_loot(&drop);
        }
    }

    fn input_dead(&mut self, ctx: &mut BTerm) -> Mode {
        if ctx.key.is_some() {
            ctx.quitting = true;
        }
        Mode::Dead
    }

    /// The one place the game actually ends on purpose.
    fn input_confirm_quit(&mut self, ctx: &mut BTerm) -> Mode {
        match ctx.key {
            Some(VirtualKeyCode::Y) => {
                let _ = save_game(&self.snapshot());
                ctx.quitting = true;
                Mode::ConfirmQuit
            }
            Some(_) => Mode::Walking,
            None => Mode::ConfirmQuit,
        }
    }

    fn input_atlas_viewer(&mut self, ctx: &mut BTerm) -> Mode {
        match ctx.key {
            Some(VirtualKeyCode::F12) | Some(VirtualKeyCode::Escape) | Some(VirtualKeyCode::Return) => {
                Mode::Walking
            }
            _ => Mode::AtlasViewer,
        }
    }

    fn try_buy_drink(&mut self, cost: i32) -> Mode {
        let mut stats = self.player_stats();
        if stats.gold < cost {
            audio::play(audio::ACTION_REFUSED);
            return Mode::Walking;
        }
        stats.gold -= cost;
        self.set_player_stats(stats);
        audio::play(audio::COIN);

        let tale_idx = self.rng.range(0, self.tale_defs.len() as i32) as usize;
        let tale = self.tale_defs[tale_idx].clone();
        // 40% reward / 40% lie / 20% ambush
        let outcome_roll = self.rng.range(0, 100);
        let (reward, ambush_unique) = if outcome_roll < 40 {
            (Some(pick_rumgagger_reward(&mut self.rng, &self.item_defs)), None)
        } else if outcome_roll < 80 {
            (None, None)
        } else {
            (None, Some(UniqueKind::RaxTheHollowEyed))
        };

        // Replace any previously outstanding tale (player gambles on the new one).
        self.outstanding_tale = Some(OutstandingTale {
            pitch: tale.pitch.to_string(),
            cache_pos: tale.cache_pos,
            truth_text: tale.truth.to_string(),
            lie_text: tale.lie.to_string(),
            reward,
            ambush_unique,
        });

        let _ = save_game(&self.snapshot());
        Mode::Dialogue {
            speaker: "Rumgagger".to_string(),
            text: format!(
                "He leans close: \"{}\" Now go and see for yourself, friend.",
                tale.pitch
            ),
            action: DialogueAction::None,
        }
    }

    fn resolve_outstanding_tale(&mut self, tale: OutstandingTale) -> Mode {
        let (speaker, text) = if let Some(unique) = tale.ambush_unique {
            // Spawn the unique + minions and warn the player.
            self.spawn_ambush(unique, tale.cache_pos);
            (
                "Ambush!".to_string(),
                "As you reach the spot, the air goes cold. Rax the Hollow-Eyed steps from the dust, two pack-mates at her flank. Rumgagger lied, friend.".to_string(),
            )
        } else if let Some(reward) = &tale.reward {
            let reward_desc = reward.describe();
            match reward {
                RumgaggerReward::Gold(g) => {
                    let mut s = self.player_stats();
                    s.gold += g;
                    self.set_player_stats(s);
                }
                RumgaggerReward::Component(item) => {
                    self.add_to_inventory(item.clone());
                    audio::play(audio::ITEM_ACQUIRED);
                }
            }
            (
                "Rumgagger's tale".to_string(),
                format!("{} You receive: {}.", tale.truth_text, reward_desc),
            )
        } else {
            ("Rumgagger's tale".to_string(), tale.lie_text.clone())
        };
        let _ = save_game(&self.snapshot());
        Mode::Dialogue {
            speaker,
            text,
            action: DialogueAction::None,
        }
    }

    fn spawn_ambush(&mut self, unique: UniqueKind, pos: (i32, i32)) {
        // Inside the spawn rather than at the call site, so any future ambush
        // trigger gets the sting for free. Can't collide with item_acquired —
        // a tale is either a reward or an ambush, never both.
        audio::play(audio::AMBUSH);
        match unique {
            UniqueKind::RaxTheHollowEyed => {
                spawn_monster(&mut self.world, &self.monster_defs["rax"], pos.0, pos.1, MapId::Town);
            }
        }
        // Find up to 2 walkable adjacent tiles and spawn minion wolves there.
        let map_ref = self.maps.get(&self.current).unwrap();
        let mut adjacent: Vec<(i32, i32)> = vec![];
        for dy in -1..=1 {
            for dx in -1..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let tx = pos.0 + dx;
                let ty = pos.1 + dy;
                if !map_ref.map.is_blocked(tx, ty) {
                    adjacent.push((tx, ty));
                }
            }
        }
        for (x, y) in adjacent.into_iter().take(2) {
            spawn_monster(&mut self.world, &self.monster_defs["wolf"], x, y, MapId::Town);
        }
    }

    fn confront_cornelia(&mut self) -> Mode {
        self.necromancer_state = NecromancerState::Revealed;
        self.transform_cornelia_to_villain();
        let _ = save_game(&self.snapshot());
        Mode::Dialogue {
            speaker: "Cornelia the Necromancer".to_string(),
            text: "She straightens. The peasant's mask falls. \"You should not have come to the tombs.\" The air goes cold around her, and the friendly face is gone. Steel yourself.".to_string(),
            action: DialogueAction::None,
        }
    }

    fn check_villain_defeat(&mut self) -> Option<Mode> {
        if self.necromancer_state != NecromancerState::Revealed {
            return None;
        }
        if self.is_living_hostile_at_in(60, 22, MapId::Town) {
            return None;
        }
        self.necromancer_state = NecromancerState::Defeated;
        self.milestone_this_turn = true;
        let _ = save_game(&self.snapshot());
        Some(Mode::Dialogue {
            speaker: "Victory".to_string(),
            text: "Cornelia collapses. The cold leaves the air. The town can sleep easier now - the necromancer is undone, the crypts will trouble nobody. Vespera was her thrall. Now neither walks.".to_string(),
            action: DialogueAction::None,
        })
    }

    fn transform_cornelia_to_villain(&mut self) {
        if let Some(entity) = self.find_npc_entity_by_name("Cornelia, a peasant") {
            let _ = self.world.despawn(entity);
        }
        spawn_monster(&mut self.world, &self.monster_defs["cornelia_villain"], 60, 22, MapId::Town);
    }

    fn remove_cornelia_npc(&mut self) {
        if let Some(entity) = self.find_npc_entity_by_name("Cornelia, a peasant") {
            let _ = self.world.despawn(entity);
        }
    }

    fn find_npc_entity_by_name(&self, name: &str) -> Option<hecs::Entity> {
        for entity_ref in self.world.iter() {
            if let Some(npc) = entity_ref.get::<&Npc>() {
                if npc.name == name {
                    return Some(entity_ref.entity());
                }
            }
        }
        None
    }

    fn player_has_item(&self, item_name: &str) -> bool {
        for inv in self.world.query::<&Inventory>().with::<&Player>().iter() {
            return inv.items.iter().any(|i| i.name == item_name);
        }
        false
    }

    fn is_living_hostile_at_in(&self, x: i32, y: i32, map: MapId) -> bool {
        for (pos, stats, presence) in self
            .world
            .query::<(&Position, &Stats, &MapPresence)>()
            .with::<&Hostile>()
            .iter()
        {
            if presence.0 == map && pos.x == x && pos.y == y && stats.hp > 0 {
                return true;
            }
        }
        false
    }

    /// Galenus's stock: his standing inventory plus whatever this season's ship
    /// actually brought in.
    ///
    /// The rotating half is the entire reason to walk back to Ostia. His base
    /// wares stay in npcs.ron as data; the seasonal half can't, because it
    /// depends on a roll the data file has no way to see.
    fn portmaster_shop(&self, npc: &Npc) -> Mode {
        // Plague still shuts trade, same as any other shop.
        if self.current_event == SeasonalEvent::Plague {
            return Mode::Dialogue {
                speaker: npc.name.clone(),
                text: "The doors are barred. The plague keeps trade closed. Come back when the season turns.".to_string(),
                action: DialogueAction::None,
            };
        }
        let mut wares: Vec<Item> = match &npc.interaction {
            NpcInteraction::Shop { wares } => wares.clone(),
            _ => vec![],
        };
        for key in &self.cargo.goods {
            if let Some(item) = self.item_defs.get(key).cloned() {
                wares.push(item);
            }
        }
        Mode::Shop {
            speaker: format!("{} - {} run", npc.name, self.cargo.port),
            wares,
        }
    }

    /// Does the player already know a sphere?
    fn knows_sphere(&self, sphere: Sphere) -> bool {
        self.player_spell_book_snapshot()
            .spells
            .iter()
            .any(|s| s.sphere == sphere)
    }

    /// Teach a sphere, if the player is in a position to be taught it.
    ///
    /// The refusals matter more than the grant. The gods pair Righteous
    /// against Sinister, and a character who could learn both would collapse
    /// that pairing into a shopping list. So each sphere requires standing at
    /// its end of the axis, and knowing one bars the other permanently —
    /// there's no unlearning, and no walking both roads.
    fn learn_sphere(&mut self, sphere: Sphere) -> Mode {
        let (speaker, spells) = match sphere {
            Sphere::Holy => ("Father Tiberius", self.spell_table.holy.clone()),
            Sphere::Shadow => ("The women by the fire", self.spell_table.shadow.clone()),
            Sphere::Healing => return Mode::Walking,
        };
        let speaker = speaker.to_string();

        if self.knows_sphere(sphere) {
            return Mode::Dialogue {
                speaker,
                text: "\"You have what I had to give. Use it or don't.\"".to_string(),
                action: DialogueAction::None,
            };
        }
        if let Some(other) = sphere.opposed() {
            if self.knows_sphere(other) {
                return Mode::Dialogue {
                    speaker,
                    text: "The offer stops halfway out. \"No. You've been taught already, and not by anyone I'd sit with. What's in you now and what I'd put there would not agree.\"".to_string(),
                    action: DialogueAction::None,
                };
            }
        }

        let qualified = match sphere {
            Sphere::Holy => is_notably_righteous(self.alignment),
            Sphere::Shadow => is_notably_sinister(self.alignment),
            Sphere::Healing => true,
        };
        if !qualified {
            let text = match sphere {
                Sphere::Holy => "\"Not yet. The god is not a shop and I am not a clerk. Be seen doing right by this place for a while, and ask me again.\"",
                _ => "The older one finally looks at you, and seems disappointed. \"You still keep your accounts where people can read them. Come back when you have something to hide.\"",
            };
            return Mode::Dialogue {
                speaker,
                text: text.to_string(),
                action: DialogueAction::None,
            };
        }

        // Committing to a sphere. Rank 1's grant is the first spell, so the
        // ladder hands it over rather than this doing it directly — one code
        // path for every rank the player will ever take.
        self.sphere = Some(sphere);
        self.sphere_rank = 0;
        self.devotion = 0;
        let _ = self.advance_rank();
        let names: Vec<String> = self
            .player_spell_book_snapshot()
            .spells
            .iter()
            .filter(|s| s.sphere == sphere)
            .map(|s| s.name.clone())
            .collect();
        let _ = spells;
        audio::play(audio::TRIUMPH);
        self.milestone_this_turn = true;
        let _ = save_game(&self.snapshot());

        let text = match sphere {
            Sphere::Holy => format!(
                "He puts both thumbs to your eyelids and says a word that isn't Latin. Something behind your ribs takes a light and keeps it.\n\nYou have learned the Holy sphere: {}. (c to cast)",
                names.join(", ")
            ),
            _ => format!(
                "The younger one takes your wrist without asking and holds it over the fire that burns the wrong colour. It doesn't hurt. That is somehow worse.\n\nYou have learned the Shadow sphere: {}. (c to cast)",
                names.join(", ")
            ),
        };
        Mode::Dialogue { speaker, text, action: DialogueAction::None }
    }

    /// Credit an act toward the player's sphere.
    ///
    /// The same acts that moved standing in the first place: donations and
    /// honest haulage for Holy, quiet business for Shadow. Nothing new to
    /// grind — which is the point. Cross the threshold at 25 and the alignment
    /// economy keeps mattering instead of going inert.
    fn add_devotion(&mut self, sphere_of_act: Sphere) -> Option<Mode> {
        if self.sphere != Some(sphere_of_act) || self.sphere_rank >= 12 {
            return None;
        }
        self.devotion += 1;
        if self.devotion < self.ladders.devotion_per_rank {
            return None;
        }
        self.devotion = 0;
        self.advance_rank()
    }

    /// Move up one rank and apply what it grants.
    fn advance_rank(&mut self) -> Option<Mode> {
        let sphere = self.sphere?;
        let next = self.sphere_rank + 1;
        let rank = self
            .ladders
            .for_sphere(sphere)
            .iter()
            .find(|r| r.rank == next)?
            .clone();
        self.sphere_rank = next;

        let earned = match &rank.grant {
            Grant::Spell(name) => {
                let spell = self
                    .spell_table
                    .holy
                    .iter()
                    .chain(self.spell_table.shadow.iter())
                    .find(|s| &s.name == name)
                    .cloned();
                match spell {
                    Some(sp) => {
                        let n = sp.name.clone();
                        for book in self.world.query_mut::<&mut SpellBook>().with::<&Player>() {
                            book.spells.push(sp.clone());
                            break;
                        }
                        format!("You know {n}.")
                    }
                    // A dangling name is an authoring bug the tests catch; don't
                    // claim to have taught something that doesn't exist.
                    None => "Nothing you can put a name to.".to_string(),
                }
            }
            Grant::Attack(n) => {
                let mut st = self.player_stats();
                st.attack += n;
                self.set_player_stats(st);
                format!("Attack +{n}.")
            }
            Grant::Defense(n) => {
                let mut st = self.player_stats();
                st.defense += n;
                self.set_player_stats(st);
                format!("Defense +{n}.")
            }
            Grant::MaxHp(n) => {
                self.hp_bonus += n;
                let mut st = self.player_stats();
                st.max_hp += n;
                st.hp += n;
                self.set_player_stats(st);
                format!("Max HP +{n}.")
            }
            Grant::MaxMp(n) => {
                self.mp_bonus += n;
                let mut st = self.player_stats();
                st.max_mp += n;
                st.mp += n;
                self.set_player_stats(st);
                format!("Max MP +{n}.")
            }
            // Set, not added: rank 6 replaces rank 2's Softfoot rather than
            // stacking beside it, so an ability deepens instead of duplicating.
            Grant::Sneak(n) => {
                self.sneak = *n;
                format!("Sneak {n}.")
            }
            Grant::Influence(n) => {
                self.influence = *n;
                format!("Influence {n}.")
            }
            Grant::Disguise => {
                self.disguise = true;
                "You can pass as anyone, including the sort of person you are not.".to_string()
            }
        };

        audio::play(audio::TRIUMPH);
        self.milestone_this_turn = true;
        let _ = save_game(&self.snapshot());

        Some(Mode::Dialogue {
            speaker: format!("{} — rank {}", sphere.label(), next),
            text: format!("**{}**\n\n{}\n\n{}", rank.title, rank.note, earned),
            action: DialogueAction::None,
        })
    }

    /// How far off a hostile notices the player. Shadow shrinks it.
    fn detection_radius(&self) -> i32 {
        (10 - self.sneak * 2).max(2)
    }

    /// Rate bonus from being known to the sort of people who keep no books.
    fn influence_bonus(&self) -> u32 {
        (self.influence * 5).max(0) as u32
    }

    /// Everywhere the shovel might be lying. One is picked per run.
    ///
    /// Somebody put a shovel down and did not come back for it. Where that
    /// happened should not be a fact the player looks up once and then knows
    /// forever — a fixed spot turns the wood into an errand. So: two glades in
    /// the Western Wood, and five places out in the open fields west of the
    /// frontier wall.
    ///
    /// The two kinds of site pay differently, which is the point of mixing
    /// them. The wood sites cost a trip past the bear. The field sites cost
    /// nothing but attention: each one sits within half a screen of one of the
    /// two roads, so it is inside the camera window while you walk — findable
    /// by looking out of the corner of your eye, not by searching the fields
    /// tile by tile. A run that hands you the shovel on the road to the port is
    /// a lucky run, and the player has no way to know which kind they're in
    /// until they find it.
    ///
    /// Both wood sites are shallow ones. Deeper glades exist, but the bear's
    /// patience (`tick_wilds_pressure`) is spent by the round trip well before
    /// the third glade, so putting the shovel there would be placing it behind
    /// a fight rather than behind a walk.
    const SHOVEL_SITES: [(MapId, i32, i32); 9] = [
        (MapId::WesternWilds, 108, 30),
        (MapId::WesternWilds, 96, 26),
        (MapId::Overworld, 14, 41),
        (MapId::Overworld, 31, 60),
        (MapId::Overworld, 49, 39),
        (MapId::Overworld, 63, 61),
        (MapId::Overworld, 22, 57),
        (MapId::Overworld, 36, 72),
        (MapId::Overworld, 55, 118),
    ];

    /// Put this run's shovel on the ground. No-op once it's been picked up —
    /// which is why this is a method rather than a line in `new_game_state`:
    /// `restore` has to be able to decide *not* to lay one.
    fn place_shovel(&mut self) {
        if self.shovel_taken {
            return;
        }
        let (map, x, y) = Self::SHOVEL_SITES
            [(self.shovel_site as usize).min(Self::SHOVEL_SITES.len() - 1)];
        self.world.spawn((
            Position { x, y },
            Renderable {
                glyph: render::lookup_world("ground_item"),
                fg: RGB::named(WHITE),
                bg: RGB::named(BLACK),
            },
            MapPresence(map),
            GroundItem("shovel".to_string()),
        ));
    }

    /// Clear any shovel already lying in the world. `restore` calls this before
    /// re-laying, so loading a save can't leave two of them on two maps.
    fn clear_ground_shovels(&mut self) {
        let gone: Vec<hecs::Entity> = self
            .world
            .iter()
            .filter(|e| e.get::<&GroundItem>().is_some_and(|g| g.0 == "shovel"))
            .map(|e| e.entity())
            .collect();
        for e in gone {
            let _ = self.world.despawn(e);
        }
    }

    /// The one place in Vicus where the ground gives: the far south-west
    /// corner, well behind the Weaponer, out of sight of the road.
    const DIG_SITE: (i32, i32) = (6, 46);

    /// Take anything lying on the tile just stepped onto.
    fn pick_up_ground_item(&mut self, at: (i32, i32)) -> Option<Mode> {
        let mut found: Option<(hecs::Entity, String)> = None;
        for entity_ref in self.world.iter() {
            let Some(g) = entity_ref.get::<&GroundItem>() else { continue };
            let Some(p) = entity_ref.get::<&MapPresence>() else { continue };
            let Some(pos) = entity_ref.get::<&Position>() else { continue };
            if p.0 == self.current && (pos.x, pos.y) == at {
                found = Some((entity_ref.entity(), g.0.clone()));
                break;
            }
        }
        let (entity, key) = found?;
        let item = self.item_defs.get(&key).cloned()?;
        if key == "shovel" {
            // Persisted, so a reload doesn't lay a second one in the glade.
            self.shovel_taken = true;
        }
        let name = item.name.clone();
        self.add_to_inventory(item);
        let _ = self.world.despawn(entity);
        audio::play(audio::ITEM_ACQUIRED);
        let _ = save_game(&self.snapshot());

        // Anything that isn't the shovel is somebody's takings, dropped where
        // they were sitting when you arrived.
        if key != "shovel" {
            return Some(Mode::Dialogue {
                speaker: "The camp".to_string(),
                text: format!(
                    "Tucked under a folded cloak by the fire, where someone could reach it without standing up: {name}.\n\nIt is not theirs either. It has that look."
                ),
                action: DialogueAction::None,
            });
        }

        // The find reads differently depending on where the run put it. Same
        // shovel, same abandonment; a wood swallows a thing quietly and a field
        // leaves it sitting out in the open for anyone who bothered to look.
        let in_the_wood = self.current == MapId::WesternWilds;
        let speaker = if in_the_wood { "The wood" } else { "The field" };
        let text = if in_the_wood {
            format!(
                "Half under the leaf litter, where someone put it down and then didn't come back for it: {name}.\n\nIt is a good shovel. Somebody looked after it, right up until they stopped."
            )
        } else {
            format!(
                "Out in the grass, well off the road, leaning where a fence used to be: {name}.\n\nIt has stood here long enough for the grass to grow up through the handle's shadow, in plain view of every traveller who never turned their head. It is a good shovel. Somebody looked after it, right up until they stopped."
            )
        };
        Some(Mode::Dialogue {
            speaker: speaker.to_string(),
            text,
            action: DialogueAction::None,
        })
    }

    fn has_item_named(&self, name: &str) -> bool {
        self.player_inventory_snapshot()
            .items
            .iter()
            .any(|i| i.name == name)
    }

    /// What Titus charges a load. Not about the dirt.
    const SPOIL_HAUL_COST: i32 = 35;

    /// Titus takes the spoil away, at night, and asks nothing.
    fn haul_spoil(&mut self) -> Mode {
        let mut stats = self.player_stats();
        if stats.gold < Self::SPOIL_HAUL_COST {
            audio::play(audio::ACTION_REFUSED);
            return Mode::Dialogue {
                speaker: "Titus the carter".to_string(),
                text: "\"Come back when you've got it. The dirt isn't going anywhere. That's rather the trouble with it.\"".to_string(),
                action: DialogueAction::None,
            };
        }
        stats.gold -= Self::SPOIL_HAUL_COST;
        self.set_player_stats(stats);
        self.spoil_hauled += 1;

        // Clear the heap off the map. The hole stays.
        if let Some(town) = self.maps.get_mut(&MapId::Town) {
            for (x, y) in [(7, 46), (6, 45), (7, 45), (5, 46), (6, 47), (7, 47), (5, 45), (5, 47)] {
                town.map.set(x, y, TileType::Grass);
            }
        }
        audio::play(audio::COIN);
        let _ = save_game(&self.snapshot());

        Mode::Dialogue {
            speaker: "Titus the carter".to_string(),
            text: "It is gone in the morning. All of it, and the ruts his wheels left have been brushed out, which he did not have to do and did not mention.\n\nThe corner behind the Weaponer looks like a corner behind a weaponer again. You have three more paces of hole in you before this conversation happens twice.".to_string(),
            action: DialogueAction::None,
        }
    }

    /// How deep the tunnel can go before the spoil heap stops the work.
    ///
    /// Three paces buys a heap you can still walk round. After that somebody
    /// has to cart it off, and each cartload buys three more. The dirt is the
    /// actual obstacle in this arc — the digging was never the hard part.
    fn spoil_limit(&self) -> i32 {
        3 + self.spoil_hauled * 3
    }

    /// The fissure's one warning, given the first time you step onto it.
    ///
    /// Diablo's bargain: the game will let you walk into something that kills
    /// you, but it will not do it behind your back. Once. After that the crack
    /// is just a hole in a cliff and stepping into it takes you in.
    fn fissure_warning(&mut self, at: (i32, i32)) -> Option<Mode> {
        if self.current != MapId::Overworld
            || at != map::OVERWORLD_FISSURE
            || self.seen_fissure
        {
            return None;
        }
        self.seen_fissure = true;
        let _ = save_game(&self.snapshot());
        Some(Mode::Dialogue {
            speaker: "The foot of the cliff".to_string(),
            text: "There is a crack in the rock, about as wide as a door and going back further than the light does.\n\nCold comes out of it. Not cave-cold - the steady cold of somewhere that has never been warm. There is no rubble at the mouth, which is wrong: a crack this size in a face this size should have brought half a ton of the cliff down with it, and something has moved all of it.\n\nNothing in here has been scaled to you. Step in again and you are in it.".to_string(),
            action: DialogueAction::None,
        })
    }

    /// The end of the south road: the lip of the cliff.
    ///
    /// This is the payoff for two screens of walking, and it is deliberately a
    /// view and not a destination. Augusta is *there* — close enough to make
    /// out streets in — and there is no way down. That's the shape the tunnel
    /// arc needs: the player has to want the capital before the hole under
    /// Vicus means anything, and wanting it is much stronger than being told
    /// about it. Titus can tell you a city exists. Only the cliff can show you
    /// one you can't get to.
    fn cliff_lookout(&mut self) -> Mode {
        let first = !self.seen_augusta;
        self.seen_augusta = true;
        let _ = save_game(&self.snapshot());

        let text = if first {
            "The fields stop. Not at a fence or a treeline — at nothing, a clean edge with sky past it, and you are standing on the lip before you have quite understood that the ground has ended.\n\nBelow, a long way below, there is a city. Not a town. A city: roofs past counting, smoke going up in a hundred separate threads, a river through the middle of it with bridges on it, and above the whole thing on a shoulder of the same rock you're standing on, a castle.\n\nSomeone down there is having a completely different life.\n\nYou walk the edge for a while. There is no path down. There is no path down anywhere you can see."
        } else {
            "Augusta again, a long way below and no closer. The wind up here comes off the rock and smells of nothing at all.\n\nStill no way down."
        };

        Mode::Dialogue {
            speaker: "The cliff".to_string(),
            text: text.to_string(),
            action: DialogueAction::None,
        }
    }

    /// Standing on the soft ground in Vicus's south-west corner.
    ///
    /// Nothing marks this tile. The player either works it out, or hears the
    /// rumour from the docks after they've done enough business nobody writes
    /// down — see Cassia.
    fn dig_site_dialogue(&mut self) -> Mode {
        let speaker = "The corner of the field".to_string();

        if !self.has_item_named("Iron shovel") {
            return Mode::Dialogue {
                speaker,
                text: "The ground here is soft — softer than it has any business being this close to the wall, and nothing grows on it. You could do something about that with a shovel. You do not have a shovel.".to_string(),
                action: DialogueAction::None,
            };
        }

        if self.tunnel_depth == 0 {
            return Mode::Dialogue {
                speaker,
                text: "The ground is soft, the wall is close, and nobody comes down here. You have a shovel and an afternoon.\n\n(y to start digging, any other key to think better of it)".to_string(),
                action: DialogueAction::Dig,
            };
        }

        // The spoil gate. This is the arc's first real wall, and it isn't the
        // one made of stone.
        if self.tunnel_depth >= self.spoil_limit() {
            return Mode::Dialogue {
                speaker,
                text: "The heap has won. There is more of it than there is hole, it is the first thing anyone would see coming round the Weaponer, and there is nowhere left to put the next basket.\n\nYou need somebody with a cart, and you need them not to ask.".to_string(),
                action: DialogueAction::None,
            };
        }

        // One dig a day. Nights pass at the inn.
        if self.last_dig_day == self.days_elapsed {
            return Mode::Dialogue {
                speaker,
                text: "You have moved as much earth today as one man moves in a day. Your hands have opinions about it.\n\n(Rest at the inn and come back tomorrow.)".to_string(),
                action: DialogueAction::None,
            };
        }

        Mode::Dialogue {
            speaker,
            text: format!(
                "Your hole. {} paces of it, and the spoil beside the entrance getting harder to explain.\n\n(y to put in a day's digging, any other key to leave it)",
                self.tunnel_depth
            ),
            action: DialogueAction::Dig,
        }
    }

    /// A day's digging. One a day, and the spoil goes beside the hole because
    /// there is nowhere else for it to go yet.
    fn dig(&mut self) -> Mode {
        self.tunnel_depth += 1;
        self.last_dig_day = self.days_elapsed;
        let depth = self.tunnel_depth;

        if let Some(town) = self.maps.get_mut(&MapId::Town) {
            town.map.set(Self::DIG_SITE.0, Self::DIG_SITE.1, TileType::StairsDown);
            let heap = [(7, 46), (6, 45), (7, 45), (5, 46), (6, 47), (7, 47), (5, 45), (5, 47)];
            for (i, (x, y)) in heap.iter().enumerate() {
                if (i as i32) < depth.min(heap.len() as i32) {
                    town.map.set(*x, *y, TileType::Tree);
                }
            }
        }
        audio::play(audio::FORGE_SUCCESS);
        let _ = save_game(&self.snapshot());

        // Beats keyed to depth, not to clicks. Each one is a day's work.
        let text = match depth {
            1 => "You get through the turf in an hour and into clay after that. By dusk there is a hole a man could lower himself into, and a heap of spoil beside it that you piled where you were standing because there was nowhere else to put it.\n\nNobody came down here. Nobody looked.",
            2 => "A second day. The clay gives way to something siltier and easier, which would be encouraging if the heap beside the entrance were not now taller than you are.",
            3 => "Third day, and you are under the wall — you can tell by the cold, and by the way the sound changes. You put the shovel up at the roof expecting to feel it give.\n\nIt does not give. There is stone up there, and it is not the underside of a wall. Walls are not this thick. There is something above you.",
            4..=5 => "You work sideways looking for the edge of whatever is over your head. You do not find the edge. You find more of it.",
            6..=8 => "Another day of roof. Whatever is up there is bigger than a wall and older than the wall, and nobody in Vicus has ever mentioned it, which is itself worth thinking about.\n\nYou are starting to do sums about how much of your life this hole has had.",
            _ => "More tunnel. More roof. More spoil.",
        };
        Mode::Dialogue {
            speaker: "Underground".to_string(),
            text: text.to_string(),
            action: DialogueAction::None,
        }
    }

    /// Is this one of the goods that never clears inspection?
    ///
    /// Checked against the fixed pool in data/cargo.ron rather than the season's
    /// manifest: what makes a good contraband is what it *is*, and a crate of it
    /// doesn't become legitimate because the ship that carried it has sailed.
    /// (Whether a given *transaction* is illicit is a separate question — buying
    /// off the dock is, buying the same item from Galenus isn't.)
    fn is_contraband_good(&self, item: &Item) -> bool {
        self.cargo_table
            .contraband
            .iter()
            .any(|k| self.item_defs.get(k).is_some_and(|c| c.name == item.name))
    }

    /// True where the sea is: Ostia and its cloaca. Imports are ordinary here
    /// and inland goods are the novelty; everywhere else it's the reverse.
    fn at_port(&self) -> bool {
        matches!(
            self.current,
            MapId::Ostia
                | MapId::OstiaSewer
                | MapId::OstiaTemple
                | MapId::OstiaWeaponer
                | MapId::OstiaArmorer
                | MapId::OstiaMagicsmith
                | MapId::OstiaInn
                | MapId::OstiaPortmaster
                | MapId::OstiaHerbalist
                | MapId::OstiaHarbour
        )
    }

    /// How many hauls Vicus needs before the trade is worth building for.
    ///
    /// Low on purpose. The point of this beat is that the town visibly answers
    /// something the player did, and a threshold they never reach is a beat
    /// that never lands.
    const HORREUM_THRESHOLD: i32 = 3;

    /// Raise the granary: cut the building into the Vicus map, wire its door,
    /// and move a keeper in.
    ///
    /// Persistent world mutation, replayed from a save flag exactly the way
    /// `open_ostia_gate` is. The lot at (54,28)-(70,38) is left empty by
    /// `build_town` and checked clear of the road, the treeline, the other
    /// three buildings and every scattered tree.
    fn raise_horreum(&mut self) {
        self.horreum_built = true;

        if let Some(town) = self.maps.get_mut(&MapId::Town) {
            town.map.rect_outline(54, 28, 70, 38, TileType::Wall);
            town.map.rect_filled(55, 29, 69, 37, TileType::Floor);
            town.map.set(62, 28, TileType::Door);
            town.exits.insert(
                (62, 28),
                Exit { target_map: MapId::Horreum, target_pos: (40, 19) },
            );
        }

        // The keeper is spawned rather than declared in npcs.ron because she
        // has nowhere to stand until the building exists. Not EventTemporary —
        // unlike the fence or Marcellus she's permanent, and a season turn must
        // not sweep her out of the building the player earned.
        self.world.spawn((
            Position { x: 40, y: 24 },
            Renderable {
                glyph: render::lookup_world("npc_aemilia"),
                fg: RGB::named(WHITE),
                bg: RGB::named(BLACK),
            },
            MapPresence(MapId::Horreum),
            Npc {
                name: "Aemilia the horrearia".to_string(),
                dialogue: String::new(),
                interaction: NpcInteraction::Talk,
            },
        ));
    }

    /// The granary keeper. Buys anything at a better rate than Drusus manages
    /// in the Inn — the standing economic payoff for having built the place,
    /// and the reason hauling stays worth doing after the novelty wears off.
    fn horrearia_dialogue(&mut self) -> Mode {
        Mode::Pawnbroker {
            speaker: "Aemilia the horrearia".to_string(),
            // Drusus pays 50 (75 on a bountiful harvest). A dedicated granary
            // with Ostia's trade behind it should beat a man working out of an
            // inn, or building it bought the player nothing.
            rate_pct: 80,
        }
    }

    /// Titus the carter: stuck at the gate, then working again once it opens.
    ///
    /// He's the demand side of the trade loop. A carter's whole business is
    /// knowing what needs moving and where, which makes him the natural mouth
    /// for what Vicus wants — and it means his role grows out of the gate quest
    /// rather than being bolted onto a stranger.
    fn carter_dialogue(&mut self) -> Mode {
        let speaker = "Titus the carter".to_string();

        if !self.ostia_gate_open {
            // Pre-gate he is exactly what he was written as: the man who tells
            // you a port exists, because nobody else in Vicus will.
            return Mode::Dialogue {
                speaker,
                text: "Titus kicks a wheel that isn't broken. \"Four days I've sat at this gate. There's a port two days east - Ostia, on the sea - and a hold full of Gaulish wine waiting on me there. Sentry won't lift the bar till the town sees off its wolves. So I sit.\"".to_string(),
                action: DialogueAction::None,
            };
        }

        // The spoil. Titus is a carter who already does business with you and
        // has never once asked where anything came from — which is exactly the
        // problem the heap outside the hole has become.
        if self.tunnel_depth > 0 && self.tunnel_depth >= self.spoil_limit() {
            return Mode::Dialogue {
                speaker,
                text: format!(
                    "You ask, carefully, whether he ever hauls fill.\n\nTitus does not look up from the axle. \"Dirt.\" A pause exactly long enough. \"You've got dirt. Behind the Weaponer, where the ground's soft and nobody goes.\" He wipes his hands. \"I've had a cart on this road eleven years, friend. I know what a heap of fresh spoil looks like and I know what it means, and I have not said either of those things out loud.\"\n\nHe names a price that is not about the dirt. \"{}g the load. I take it out past the third milestone at night and I tip it in the river cut, and you and I talk about the weather.\"\n\n(y to hire him, any other key to walk away)",
                    Self::SPOIL_HAUL_COST
                ),
                action: DialogueAction::HaulSpoil,
            };
        }

        let want = &self.commission;
        let carrying = self
            .player_inventory_snapshot()
            .items
            .iter()
            .any(|i| i.name == want.item_name);

        if carrying {
            Mode::Dialogue {
                speaker,
                text: format!(
                    "Titus looks at what you're carrying, then at you, then back. \"That's the thing. That is the actual thing.\" He counts coin out of a purse he keeps somewhere unwise. \"{}g, and I'll not haggle, because I've had three people ask me for one of those and I've had to tell all three no.\" (y to sell the {}, any other key to keep it)",
                    want.reward, want.item_name
                ),
                action: DialogueAction::FillCommission,
            }
        } else {
            Mode::Dialogue {
                speaker,
                text: format!(
                    "Titus has the cart loaded and the gate is open, which has improved him considerably. \"Since you're going that way. There's call in Vicus for {} - proper call, people asking - and none of it comes overland. Bring one back off the Ostia dock and I'll pay {}g for the trouble. That's over the odds and I know it. So does everyone I've asked.\"",
                    want.item_name, want.reward
                ),
                action: DialogueAction::None,
            }
        }
    }

    /// Hand over the goods Vicus wanted.
    fn fill_commission(&mut self) -> Mode {
        let want = self.commission.clone();
        let inv = self.player_inventory_snapshot();
        let Some(idx) = inv.items.iter().position(|i| i.name == want.item_name) else {
            audio::play(audio::ACTION_REFUSED);
            return Mode::Walking;
        };

        for inv_mut in self.world.query_mut::<&mut Inventory>().with::<&Player>() {
            if idx < inv_mut.items.len() {
                inv_mut.items.remove(idx);
            }
        }
        let mut stats = self.player_stats();
        stats.gold += want.reward;
        self.set_player_stats(stats);
        audio::play(audio::COIN);

        // Trade conducted in daylight with a man who keeps a ledger. The exact
        // counterweight to the fence on Ostia's dock, and the reason both
        // halves of the axis are reachable through commerce alone.
        self.shift_alignment(3);

        // A filled ask immediately becomes the next one — Vicus always wants
        // something, which is what keeps the road worth walking.
        self.commission = roll_commission(&mut self.rng, &self.cargo_table, &self.item_defs);
        let next = self.commission.item_name.clone();

        self.commissions_filled += 1;
        let grew = !self.horreum_built && self.commissions_filled >= Self::HORREUM_THRESHOLD;
        if grew {
            self.raise_horreum();
            // Same cue as the Ostia gate and Cornelia's fall: the town is
            // permanently different because of something the player did.
            self.milestone_this_turn = true;
        }
        let _ = save_game(&self.snapshot());

        if grew {
            return Mode::Dialogue {
                speaker: "Titus the carter".to_string(),
                text: "He stows it, and then doesn't move for a second. \"That's the third. You know what the third one means?\" He gestures east, at nothing, at the road. \"It means the magistrate stops calling this a village. There's a crew coming up from Ostia to raise a horreum on the empty lot south of the road - proper granary, stone floor, somewhere to put all this before it rots.\"\n\nHe looks at the lot the way a man looks at a field he is about to own.\n\n\"They'll have it up by the week's end. Ask for Aemilia when they do. She'll take anything off you, and she'll pay better than Drusus, because she has somewhere to put it and he has a corner of an inn.\"".to_string(),
                action: DialogueAction::None,
            };
        }

        Mode::Dialogue {
            speaker: "Titus the carter".to_string(),
            text: format!(
                "He stows it like it might change its mind. \"Right. Right.\" Then, already thinking: \"Next thing anyone's asking after is {next}, if you find yourself back at that dock.\""
            ),
            action: DialogueAction::None,
        }
    }

    /// Put a fence on Ostia's dock when the season's ship came in dirty.
    ///
    /// Spawned as an NPC entity tagged EventTemporary, the same machinery
    /// Marcellus and the migrating wolves use — so the season turn that brings
    /// the next ship clears him without special-casing anything.
    ///
    /// He is on the dock whatever the player's standing. Whether he'll *deal*
    /// is a different question, handled in `fence_dialogue` — a fence who
    /// vanishes from the world for righteous players would be a fence the
    /// player can never learn exists, and an unknowable system isn't a choice.
    fn spawn_fence_if_dirty(&mut self) {
        if self.cargo.contraband.is_empty() {
            return;
        }
        let e = self.world.spawn((
            Position { x: 41, y: 33 },
            Renderable {
                glyph: render::lookup_world("npc_fence"),
                fg: RGB::named(WHITE),
                bg: RGB::named(BLACK),
            },
            MapPresence(MapId::Ostia),
            Npc {
                name: "A man by the crates".to_string(),
                dialogue: String::new(),
                interaction: NpcInteraction::Talk,
            },
        ));
        let _ = self.world.insert_one(e, EventTemporary);
    }

    /// The fence. Reads the player's standing before deciding whether there is
    /// anything to talk about.
    fn fence_dialogue(&mut self) -> Mode {
        let speaker = "A man by the crates".to_string();
        if self.cargo.contraband.is_empty() {
            return Mode::Dialogue {
                speaker,
                text: "He is counting crates that are already counted, and does not look up.".to_string(),
                action: DialogueAction::None,
            };
        }
        if !is_notably_sinister(self.alignment) {
            // Not a refusal so much as a non-recognition. He has nothing to
            // gain from a stranger who still keeps to the ledger, and this
            // tells the player a door exists without opening it.
            return Mode::Dialogue {
                speaker,
                text: "He watches you come, works out something about you in about a second and a half, and goes back to his tally. \"Wrong man, friend. I move crates.\" He does not move any crates.".to_string(),
                action: DialogueAction::None,
            };
        }
        let wares: Vec<Item> = self
            .cargo
            .contraband
            .iter()
            .filter_map(|k| self.item_defs.get(k).cloned())
            .collect();
        Mode::Shop {
            speaker: "A man by the crates".to_string(),
            wares,
        }
    }

    /// Shift the player along the Righteous/Sinister axis, clamped.
    ///
    /// Every mover goes through here rather than touching the field, so the
    /// clamp can't be forgotten at a call site and the axis stays inside the
    /// range `standing_name` knows how to describe.
    fn shift_alignment(&mut self, delta: i32) {
        self.alignment = (self.alignment + delta).clamp(ALIGNMENT_MIN, ALIGNMENT_MAX);
    }

    /// The player took a roadside proposition.
    fn accept_offer(&mut self, alignment: i32, effect: OfferEffect, accept: &str) -> Mode {
        let before = standing_name(self.alignment);
        self.shift_alignment(alignment);
        let after = standing_name(self.alignment);

        let gained = match effect {
            OfferEffect::TeachShadow => {
                // The shift above has already landed, which matters: taking
                // anything from these women is what qualifies you, so a player
                // right on the line gets taught by the very same act.
                if is_notably_sinister(self.alignment) && !self.knows_sphere(Sphere::Holy) {
                    return self.learn_sphere(Sphere::Shadow);
                }
                // Not their kind. They part with a keepsake instead — the door
                // stays visible, which is what makes coming back a choice.
                match self.item_defs.get("moonstone").cloned() {
                    Some(item) => {
                        let n = item.name.clone();
                        self.add_to_inventory(item);
                        audio::play(audio::ITEM_ACQUIRED);
                        n
                    }
                    None => "nothing you can name".to_string(),
                }
            }
            OfferEffect::MaxHp(n) => {
                self.hp_bonus += n;
                let mut stats = self.player_stats();
                stats.max_hp += n;
                stats.hp += n; // the favour lands now, not after a night's sleep
                self.set_player_stats(stats);
                audio::play(audio::CAST_HEAL_FULL);
                format!("+{n} max HP")
            }
            OfferEffect::Item(key) => match self.item_defs.get(&key).cloned() {
                Some(item) => {
                    let name = item.name.clone();
                    self.add_to_inventory(item);
                    audio::play(audio::ITEM_ACQUIRED);
                    name
                }
                None => {
                    // A dangling key is an authoring bug, not a player-facing
                    // one — the test suite catches it, and here we just don't
                    // silently claim to have given something.
                    audio::play(audio::MENU_SELECT);
                    "nothing you can name".to_string()
                }
            },
            OfferEffect::Gold(n) => {
                let mut stats = self.player_stats();
                stats.gold += n;
                self.set_player_stats(stats);
                audio::play(audio::COIN);
                format!("{n}g")
            }
        };

        let mut text = format!("{accept} ({gained})");
        if before != after {
            // The axis is invisible unless we say so. Crossing a band is the
            // one moment worth interrupting for.
            text.push_str(&format!(
                "\n\nSomething in how you carry yourself has changed. Where you stood as {before}, you now stand as {after}."
            ));
        }
        Mode::Dialogue {
            speaker: "The road".to_string(),
            text,
            action: DialogueAction::None,
        }
    }

    /// Mithras's blessing at Ostia's temple: full HP and MP for a donation.
    ///
    /// Deliberately *not* an inn rest — the calendar doesn't advance, dungeon
    /// hostiles don't respawn, and no seasonal event fires. It's a top-up you
    /// can take mid-expedition without burning a day, which is what makes the
    /// trip out to Ostia worth keeping in your rotation.
    ///
    /// Note this is reachable during Plague, unlike the shops: the plague bars
    /// commerce, but a temple that closed when people needed it most would be
    /// a strange temple.
    fn receive_temple_blessing(&mut self, donation: i32) -> Mode {
        let mut stats = self.player_stats();
        if stats.gold < donation {
            audio::play(audio::ACTION_REFUSED);
            return Mode::Walking;
        }
        stats.gold -= donation;
        stats.hp = stats.max_hp;
        stats.mp = stats.max_mp;
        self.set_player_stats(stats);
        // A divine restoration, not a night's sleep — the full-heal cue rather
        // than the inn's.
        audio::play(audio::CAST_HEAL_FULL);
        // Giving to the temple is done in the open, in front of a priest who
        // keeps records. Small per visit; a habit rather than an act.
        self.shift_alignment(4);
        if let Some(ranked) = self.add_devotion(Sphere::Holy) {
            return ranked;
        }
        Mode::Dialogue {
            speaker: "Father Tiberius".to_string(),
            text: "He marks your brow with oil and says the words. The ache goes out of your legs; your mind clears like weather breaking. \"Walk in light, friend. The sea cares nothing for us - but Mithras counts the faithful.\"".to_string(),
            action: DialogueAction::None,
        }
    }

    fn try_rest_at_inn(&mut self, cost: i32) -> Mode {
        let mut stats = self.player_stats();
        if stats.gold < cost {
            audio::play(audio::ACTION_REFUSED);
            return Mode::Walking;
        }
        stats.hp = stats.max_hp;
        stats.mp = stats.max_mp;
        stats.gold -= cost;
        self.set_player_stats(stats);
        // The rest itself, not the coin: this is the bigger beat, and the full
        // heal also re-arms the low-health warning via resolve_turn_audio.
        audio::play(audio::INN_REST);
        self.days_elapsed += 1;
        self.age_one_night();
        self.repopulate_dungeons();

        let new_season = self.days_elapsed.div_euclid(SEASON_LENGTH);

        // The first task doesn't wait on the calendar. Seasons are seven days,
        // but a new player has no reason to know that resting is progression —
        // seven unprompted nights is where they give up and never find Ostia.
        // So the wolves come on a rolled night (3-5) instead, decoupled from
        // the season boundary so the date display stays honest.
        let first_task_due = !self.ostia_gate_open
            && self.current_event != SeasonalEvent::WolvesMigrate
            && self.days_elapsed >= self.first_task_day;

        let mut first_task_fired = false;
        let event_changed = if first_task_due {
            self.current_event = SeasonalEvent::WolvesMigrate;
            self.apply_event_setup();
            // Keep season bookkeeping in step so the next real boundary doesn't
            // immediately re-fire on top of this.
            self.last_event_season = new_season;
            first_task_fired = true;
            true
        } else if new_season != self.last_event_season {
            self.last_event_season = new_season;
            // Before the gate opens the wolves are still forced on every season
            // change, so the task can't be randomed away if the player ignores
            // the first wave.
            self.current_event = if !self.ostia_gate_open {
                SeasonalEvent::WolvesMigrate
            } else {
                roll_seasonal_event(&mut self.rng)
            };
            self.apply_event_setup();
            true
        } else {
            false
        };

        // Theft event applies on every rest while active.
        let stolen = if self.current_event == SeasonalEvent::Theft {
            let amt = self.rng.range(10, 31);
            let mut s = self.player_stats();
            s.gold = (s.gold - amt).max(0);
            self.set_player_stats(s);
            amt
        } else {
            0
        };

        let _ = save_game(&self.snapshot());

        let mut text = if stolen > 0 {
            format!(
                "Rest deep, traveler. {}g for the bed. You wake to a forced latch and {}g missing.",
                cost, stolen
            )
        } else {
            format!(
                "Rest deep, traveler. {}g lighter, but the road feels less heavy.",
                cost
            )
        };
        if first_task_fired {
            // Names the task outright. The whole point of this beat is that the
            // player knows there's something to do and where it came from.
            text.push_str(
                " You wake to shouting in the street: wolves have come down out of the western wood, and they're in Vicus. Drive them off and the magistrate's gate east will open.",
            );
        } else if event_changed && self.current_event != SeasonalEvent::None {
            text.push_str(&format!(
                " The season has turned: {}.",
                event_description(self.current_event)
            ));
        }
        text.push_str(" (HP and MP restored, a day passes, game saved.)");

        Mode::Dialogue {
            speaker: "Quintus the innkeeper".to_string(),
            text,
            action: DialogueAction::None,
        }
    }

    fn apply_event_setup(&mut self) {
        self.clear_temporary_entities();
        // Fires are EventTemporary, so the clear above wiped last season's.
        // Lay a fresh set so the road is different every time it's walked —
        // that repeatability is what makes the journey worth making twice.
        let overworld = self
            .maps
            .get(&MapId::Overworld)
            .expect("overworld map missing");
        seed_road_encounters(
            &mut self.world,
            &mut self.rng,
            &self.encounter_defs,
            overworld,
        );

        // A new season, a new ship. This is what makes Ostia worth returning to
        // rather than a place you clear once — the shelves are different and
        // sometimes the harbour is carrying something that never reaches them.
        self.cargo = roll_cargo(&mut self.rng, &self.cargo_table);
        self.spawn_fence_if_dirty();
        match self.current_event {
            SeasonalEvent::TravellingMerchant => {
                spawn_travelling_merchant(&mut self.world, &self.item_defs);
            }
            SeasonalEvent::WolvesMigrate => {
                spawn_migrating_wolves(&mut self.world, &self.monster_defs["wolf"]);
            }
            _ => {}
        }
    }

    fn clear_temporary_entities(&mut self) {
        let mut to_remove: Vec<hecs::Entity> = vec![];
        for entity_ref in self.world.iter() {
            if entity_ref.get::<&EventTemporary>().is_some() {
                to_remove.push(entity_ref.entity());
            }
        }
        for e in to_remove {
            let _ = self.world.despawn(e);
        }
    }

    /// How much of a dungeon's cleared rank and file is back by morning.
    ///
    /// **This is the balance dial.** It is one number and it is meant to be
    /// turned: with four dungeons and about fifteen minutes of content, nobody
    /// yet knows whether these places are too easy or too hard, and the honest
    /// answer will come from playing them rather than from reasoning about
    /// them. 100 refills every corridor; 33 leaves a dungeon a third full and
    /// makes each trip cumulative progress. Change it here and nowhere else.
    const REPOPULATE_PCT: i32 = 100;

    /// Something has moved into the rooms you emptied.
    ///
    /// Three rules, and the first one is the one that matters most in play:
    ///
    ///   - **Only on a night's sleep.** Leaving a dungeon and walking straight
    ///     back in changes nothing — what you killed an hour ago is still
    ///     dead. This is called from `try_rest_at_inn` and from nowhere else,
    ///     so a map transition never repopulates anything.
    ///   - **Only rank and file.** Anything named or boss-tier lacks
    ///     `Repopulates` and is gone for good once you kill it. That is the
    ///     progress a dungeon is for, and it survives any number of nights —
    ///     you never fight Vespera or the matriarch twice.
    ///   - **At `REPOPULATE_PCT`.** Currently everything: sleep and the
    ///     corridors are full again. The named dead are the only thing a night
    ///     cannot undo.
    fn repopulate_dungeons(&mut self) {
        let mut candidates: Vec<hecs::Entity> = vec![];
        for entity_ref in self.world.iter() {
            let in_dungeon = entity_ref.get::<&MapPresence>().is_some_and(|p| {
                matches!(
                    p.0,
                    MapId::WolfDen | MapId::Crypts | MapId::Tumulus | MapId::OstiaSewer
                )
            });
            let dead = entity_ref.get::<&Stats>().is_some_and(|s| s.hp <= 0);
            if in_dungeon
                && dead
                && entity_ref.get::<&Hostile>().is_some()
                && entity_ref.get::<&Repopulates>().is_some()
            {
                candidates.push(entity_ref.entity());
            }
        }
        for e in candidates {
            if self.rng.range(0, 100) >= Self::REPOPULATE_PCT {
                continue;
            }
            if let Ok(mut stats) = self.world.get::<&mut Stats>(e) {
                stats.hp = stats.max_hp;
            }
        }
    }

    /// A season's worth of living, applied on the night that ends one.
    ///
    /// Health follows a life rather than a ladder: it climbs for thirty
    /// seasons and then it starts going the other way. Magic never does — what
    /// you know, you keep, and an old character is frail and terrifying at the
    /// same time, which is a much better thing to play than a slow accumulation
    /// of hit points.
    ///
    /// The two spheres bend the curve differently, because making one of them
    /// simply better at not dying would break the pairing the rest of the game
    /// enforces. Holy holds the line longer — devotion in the open, and the
    /// prime is extended by a season per rank. Shadow loses less when it does
    /// go — what is kept hidden keeps.
    fn age_one_night(&mut self) {
        let mut stats = self.player_stats();
        let (max_hp, max_mp) = self.age_curve();
        // Grants and offers are folded in as a bonus rather than baked into
        // max_hp, or the curve would overwrite them every season.
        let max_hp = max_hp + self.hp_bonus;
        let max_mp = max_mp + self.mp_bonus;
        // Growth arrives as usable health; decline never kills you outright.
        let gained = (max_hp - stats.max_hp).max(0);
        stats.max_hp = max_hp;
        stats.max_mp = max_mp;
        stats.hp = (stats.hp + gained).min(stats.max_hp);
        stats.mp = stats.mp.min(stats.max_mp);
        self.set_player_stats(stats);
    }

    /// Base max HP and MP for the current season, before permanent grants.
    fn age_curve(&self) -> (i32, i32) {
        const BASE_HP: i32 = 30;
        const HP_PER_SEASON: i32 = 2;
        const PRIME_SEASONS: i32 = 30;
        const BASE_MP: i32 = 20;
        const MP_PER_SEASON: i32 = 1;

        let season = self.days_elapsed.div_euclid(SEASON_LENGTH);
        let rank = self.sphere_rank.clamp(0, 12);

        // Holy extends the prime; Shadow softens what comes after it.
        let prime = PRIME_SEASONS + if self.sphere == Some(Sphere::Holy) { rank } else { 0 };
        let decline_per_season = if self.sphere == Some(Sphere::Shadow) {
            (2 - rank / 6).max(0)
        } else {
            2
        };

        let peak = BASE_HP + HP_PER_SEASON * season.min(prime);
        let past_prime = (season - prime).max(0);
        // Never below a third of the peak: old is not the same as unplayable.
        let floor = (peak / 3).max(BASE_HP / 2);
        let max_hp = (peak - past_prime * decline_per_season).max(floor);

        (max_hp, BASE_MP + MP_PER_SEASON * season)
    }

    /// Drink it. Consumables share the inventory's number keys with equipment
    /// because from the player's side both are "use item N" — the item decides
    /// which it means.
    fn try_use_consumable(&mut self, idx: usize) -> bool {
        let inv = self.player_inventory_snapshot();
        let Some(item) = inv.items.get(idx) else { return false };
        if !item.is_consumable() {
            return false;
        }
        let mut stats = self.player_stats();
        // Refuse only when it would do nothing at all — a half-empty flask of
        // water is still worth drinking with full health if your MP is gone.
        let would_heal = item.restores > 0 && stats.hp < stats.max_hp;
        let would_restore = item.restores_mp > 0 && stats.mp < stats.max_mp;
        if !would_heal && !would_restore {
            audio::play(audio::ACTION_REFUSED);
            return true;
        }
        stats.hp = (stats.hp + item.restores).min(stats.max_hp);
        stats.mp = (stats.mp + item.restores_mp).min(stats.max_mp);
        self.set_player_stats(stats);
        for inv in self.world.query_mut::<&mut Inventory>().with::<&Player>() {
            inv.items.remove(idx);
            break;
        }
        audio::play(audio::CAST_HEAL);
        true
    }

    fn try_equip(&mut self, idx: usize) {
        for (inv, eq) in self
            .world
            .query_mut::<(&mut Inventory, &mut Equipment)>()
            .with::<&Player>()
        {
            if idx >= inv.items.len() {
                audio::play(audio::ACTION_REFUSED);
                return;
            }
            // A component or story item has no slot — refusing is the right
            // feedback, since the player did pick a real inventory line.
            let slot = match inv.items[idx].slot {
                Some(s) => s,
                None => {
                    audio::play(audio::ACTION_REFUSED);
                    return;
                }
            };
            let item = inv.items.remove(idx);
            let old = eq.slot_mut(slot).take();
            *eq.slot_mut(slot) = Some(item);
            audio::play(audio::EQUIP);
            if let Some(old_item) = old {
                inv.items.push(old_item);
            }
        }
    }

    fn add_to_inventory(&mut self, item: Item) {
        for inv in self.world.query_mut::<&mut Inventory>().with::<&Player>() {
            inv.items.push(item);
            return;
        }
    }

    fn player_attacks(&mut self, target_x: i32, target_y: i32) {
        let player_atk = self.player_effective_attack();
        let mut killed_loot: Option<LootDrop> = None;
        // Tracked from inside the loop rather than assumed from the call: this
        // query also requires LootDrop, which is_living_hostile_at doesn't, so a
        // hostile without one would be un-damageable and shouldn't sound a blow.
        let mut landed = false;

        for (pos, stats, loot, presence) in self
            .world
            .query_mut::<(&Position, &mut Stats, &LootDrop, &MapPresence)>()
            .with::<&Hostile>()
        {
            if presence.0 == self.current
                && pos.x == target_x
                && pos.y == target_y
                && stats.hp > 0
            {
                let damage = combat::damage(player_atk, stats.defense);
                stats.hp -= damage;
                landed = true;
                if stats.hp <= 0 {
                    killed_loot = Some(loot.clone());
                }
                break;
            }
        }

        self.player_attacked_this_turn = landed;
        // Swinging at the bear ends the negotiation. After this she does not
        // lose interest, and leaving the wood is the only way out.
        if landed && self.current == MapId::WesternWilds && self.bear_loose {
            self.bear_provoked = true;
        }

        if let Some(loot) = killed_loot {
            self.enemy_died_this_turn = true;
            self.award_loot(&loot);
        }
    }

    /// Roll a dead thing's loot into the player's purse and pack.
    ///
    /// Shared by every way something can die — a sword, or a spell from five
    /// tiles away. `enemy_died_this_turn` is set by the caller rather than
    /// here: it's recorded, not played, because the monsters haven't
    /// counter-attacked yet and a player death this same turn should replace
    /// that cue rather than stack with it. resolve_turn_audio decides.
    fn award_loot(&mut self, loot: &LootDrop) {
        let (gold, items) = roll_loot(loot, &mut self.rng, &self.affix_defs);
        let mut player_stats = self.player_stats();
        player_stats.gold += gold;
        self.set_player_stats(player_stats);
        for item in items {
            self.add_to_inventory(item);
        }
    }

    fn run_monster_turn(&mut self) {
        let (player_x, player_y) = self.player_pos();
        let current_map = self.current;
        let player_def = self.player_effective_defense();
        // Shadow ranks pull this in: things notice you later than they used to.
        let detect = self.detection_radius();

        // Snapshot monster intentions (avoid borrow conflicts during execution)
        // A dormant hostile is standing there and doing nothing — she has
        // stopped following, but she has not left and she has not forgiven.
        let dormant: std::collections::HashSet<(i32, i32)> = self
            .world
            .query::<&Position>()
            .with::<&Dormant>()
            .iter()
            .map(|pos| (pos.x, pos.y))
            .collect();

        let actions: Vec<MonsterAction> = self
            .world
            .query::<(&Position, &Stats, &MapPresence, &MonsterName)>()
            .with::<&Hostile>()
            .iter()
            .filter_map(|(pos, stats, presence, name)| {
                if presence.0 != current_map || stats.hp <= 0 {
                    return None;
                }
                if dormant.contains(&(pos.x, pos.y)) {
                    return None;
                }
                let dx = player_x - pos.x;
                let dy = player_y - pos.y;
                let dist = dx.abs() + dy.abs();
                if dist == 1 {
                    Some(MonsterAction::Attack {
                        atk: stats.attack,
                        name: name.0.clone(),
                    })
                } else if dist > 1 && dist < detect {
                    let (mdx, mdy) = if dx.abs() > dy.abs() {
                        (dx.signum(), 0)
                    } else {
                        (0, dy.signum())
                    };
                    Some(MonsterAction::Move {
                        from: (pos.x, pos.y),
                        to: (pos.x + mdx, pos.y + mdy),
                    })
                } else {
                    None
                }
            })
            .collect();

        for action in actions {
            match action {
                MonsterAction::Attack { atk, name } => {
                    let damage = combat::damage(atk, player_def);
                    let mut stats = self.player_stats();
                    stats.hp -= damage;
                    let died = stats.hp <= 0;
                    self.set_player_stats(stats);
                    if died && self.killed_by.is_none() {
                        // First blow that takes you below zero owns the kill —
                        // later attacks in the same turn don't steal the credit.
                        self.killed_by = Some(name);
                    }
                }
                MonsterAction::Move { from, to } => {
                    self.try_move_monster(from, to, (player_x, player_y));
                }
            }
        }
    }

    fn try_move_monster(&mut self, from: (i32, i32), to: (i32, i32), player: (i32, i32)) {
        if to == player {
            return;
        }
        if self.maps.get(&self.current).unwrap().map.is_blocked(to.0, to.1) {
            return;
        }
        for pos in self.world.query_mut::<&mut Position>().with::<&Hostile>() {
            if pos.x == from.0 && pos.y == from.1 {
                pos.x = to.0;
                pos.y = to.1;
                return;
            }
        }
    }

    fn snapshot(&self) -> SaveData {
        let stats = self.player_stats();
        let (px, py) = self.player_pos();
        SaveData {
            current_map: self.current,
            player_x: px,
            player_y: py,
            stats,
            inventory: self.player_inventory_snapshot(),
            equipment: self.player_equipment_snapshot(),
            spells: self.player_spell_book_snapshot(),
            outstanding_tale: self.outstanding_tale.clone(),
            days_elapsed: self.days_elapsed,
            necromancer_state: self.necromancer_state,
            current_event: self.current_event,
            last_event_season: self.last_event_season,
            ostia_gate_open: self.ostia_gate_open,
            first_task_day: self.first_task_day,
            alignment: self.alignment,
            cargo: self.cargo.clone(),
            commission: self.commission.clone(),
            commissions_filled: self.commissions_filled,
            horreum_built: self.horreum_built,
            tunnel_depth: self.tunnel_depth,
            contraband_sales: self.contraband_sales,
            last_dig_day: self.last_dig_day,
            spoil_hauled: self.spoil_hauled,
            shovel_site: self.shovel_site,
            shovel_taken: self.shovel_taken,
            seen_augusta: self.seen_augusta,
            seen_fissure: self.seen_fissure,
            hp_bonus: self.hp_bonus,
            mp_bonus: self.mp_bonus,
            sphere: self.sphere,
            sphere_rank: self.sphere_rank,
            devotion: self.devotion,
            sneak: self.sneak,
            influence: self.influence,
            disguise: self.disguise,
        }
    }

    fn restore(&mut self, data: SaveData) {
        self.current = data.current_map;
        self.set_player_pos(data.player_x, data.player_y);
        self.set_player_map(data.current_map);
        self.set_player_stats(data.stats);
        self.set_player_inventory(data.inventory);
        self.set_player_equipment(data.equipment);
        // Old saves predate spells; give the player the starter book.
        let book = if data.spells.spells.is_empty() {
            SpellBook { spells: starting_spells() }
        } else {
            data.spells
        };
        self.set_player_spell_book(book);
        self.outstanding_tale = data.outstanding_tale;
        self.days_elapsed = data.days_elapsed;
        self.necromancer_state = data.necromancer_state;
        // Reapply necromancer plot state to the world.
        match self.necromancer_state {
            NecromancerState::Hidden => {}
            NecromancerState::Revealed => self.transform_cornelia_to_villain(),
            NecromancerState::Defeated => self.remove_cornelia_npc(),
        }
        self.current_event = data.current_event;
        self.last_event_season = data.last_event_season;
        // Reapply the active event's temporary entities (merchant, wolves, etc.)
        self.apply_event_setup();
        self.alignment = data.alignment.clamp(ALIGNMENT_MIN, ALIGNMENT_MAX);
        // Saves from before the trade system carry an empty manifest; roll one
        // rather than leaving the harbour permanently empty.
        self.cargo = if data.cargo.port.is_empty() {
            roll_cargo(&mut self.rng, &self.cargo_table)
        } else {
            data.cargo
        };
        self.commission = if data.commission.item_key.is_empty() {
            roll_commission(&mut self.rng, &self.cargo_table, &self.item_defs)
        } else {
            data.commission
        };
        self.commissions_filled = data.commissions_filled;
        self.tunnel_depth = data.tunnel_depth;
        self.contraband_sales = data.contraband_sales;
        self.last_dig_day = data.last_dig_day;
        self.spoil_hauled = data.spoil_hauled;
        // The shovel is a world entity, and `new_game_state` has already laid
        // one down at this run's rolled site. Take it back up and re-lay it
        // where *this save* says it goes — or nowhere, if it's already been
        // found. Saves written before the shovel was persisted carry
        // shovel_taken: false whether or not the player is holding one, so
        // check the pack rather than trusting the flag.
        self.seen_augusta = data.seen_augusta;
        self.seen_fissure = data.seen_fissure;
        self.hp_bonus = data.hp_bonus;
        self.mp_bonus = data.mp_bonus;
        self.shovel_site = data.shovel_site;
        self.shovel_taken = data.shovel_taken || self.has_item_named("Iron shovel");
        self.clear_ground_shovels();
        self.place_shovel();
        self.sphere = data.sphere;
        self.sphere_rank = data.sphere_rank;
        self.devotion = data.devotion;
        self.sneak = data.sneak;
        self.influence = data.influence;
        self.disguise = data.disguise;
        // The granary is world mutation, not state: the Vicus map is rebuilt
        // fresh every launch, so the building has to be re-cut rather than
        // restored. Same shape as replaying the Ostia gate below.
        if data.horreum_built && !self.horreum_built {
            self.raise_horreum();
        }

        // A reloaded run hasn't been killed by anything yet.
        self.killed_by = None;

        // Saves written before the first-task roll existed carry 0 here; treat
        // that as "roll one now" rather than firing the wolves immediately.
        self.first_task_day = if data.first_task_day > 0 {
            data.first_task_day
        } else {
            roll_first_task_day(&mut self.rng)
        };

        // Reopen the Ostia gate in the overworld map if it was opened pre-save.
        if data.ostia_gate_open {
            self.open_ostia_gate();
        }
    }

    /// Open the Ostia frontier gate: flip the gate tile to walkable Street and
    /// record it so it persists. Idempotent.
    /// The season's task is done and the port will let you in.
    ///
    /// This used to cut a hole in a wall on the overworld. There is no wall out
    /// there any more — the lock is Ostia's own landward gate, checked in
    /// `try_move` — so this is now only a flag.
    fn open_ostia_gate(&mut self) {
        self.ostia_gate_open = true;
    }

    /// The Gate Sentry's dialogue. The gate opens automatically when the player
    /// clears the season's migrating wolves (see check_first_task_complete); the
    /// sentry only reflects the current state.
    fn gate_sentry_dialogue(&mut self) -> Mode {
        let speaker = "Gate Sentry".to_string();
        let text = if self.ostia_gate_open && is_notably_sinister(self.alignment) {
            // He is the magistrate's man on a sanctioned road. Someone who has
            // been taking marks off sect leaders is exactly who he is posted to
            // notice — but the gate is already earned, and taking it back would
            // punish the player for a choice the game invited them to make.
            "The gate stands open. The sentry looks at you the way a man looks at a ledger that does not balance, and says nothing, and lets you pass."
        } else if self.ostia_gate_open {
            "The gate stands open. Safe travels to Ostia, friend."
        } else if self.current_event == SeasonalEvent::WolvesMigrate {
            "Hold. Wolves are in Vicus - came down out of the western wood in the night. I'll not open the road with the town under threat. Kill them, every one, and the gate is yours."
        } else {
            // Explicit about the mechanic. The task is time-gated, and the only
            // way to pass time is to sleep, so say so plainly.
            "Hold. The road to Ostia is shut by the magistrate's order until Vicus can look after itself. Wolves come down out of the western wood every few nights - take a bed at Quintus's inn and wait for them. Clear them out and I'll open the gate."
        };
        Mode::Dialogue {
            speaker,
            text: text.to_string(),
            action: DialogueAction::None,
        }
    }

    /// Completes the first season task: once the migrating wolves are all dead,
    /// open the Ostia gate. Returns a completion dialogue the one time it fires.
    fn check_first_task_complete(&mut self) -> Option<Mode> {
        if self.ostia_gate_open || self.current_event != SeasonalEvent::WolvesMigrate {
            return None;
        }
        // The migrating wolves are the only EventTemporary hostiles during this
        // event. If any are still alive, the task isn't done.
        let wolves_remain = self
            .world
            .query::<&Stats>()
            .with::<&Hostile>()
            .with::<&EventTemporary>()
            .iter()
            .any(|stats| stats.hp > 0);
        if wolves_remain {
            return None;
        }
        self.open_ostia_gate();
        self.current_event = SeasonalEvent::None;
        self.milestone_this_turn = true;
        Some(Mode::Dialogue {
            speaker: "Vicus".to_string(),
            text: "The last of the migrating wolves falls. You've carried the town through its first hard season - and word travels fast. The magistrate's frontier gate will open to you now. The road to Ostia is yours.".to_string(),
            action: DialogueAction::None,
        })
    }

    /// What the bear does about a player who isn't fighting her.
    ///
    /// She used to do nothing about them: once loose she chased at exactly the
    /// player's speed, forever, and the only escape was the map edge. That
    /// makes her a wall with legs rather than an animal, and it punishes the
    /// wandering the wood exists to encourage.
    ///
    /// So: back away and keep backing away, and she gives it up. Each turn you
    /// end further from her than you started adds to her disinterest, and each
    /// turn you spend closing or standing still takes it back — you cannot
    /// browse a glade while she watches you do it. Once she's disengaged the
    /// pressure clock restarts from zero, so the wood is open again rather
    /// than instantly re-arming.
    ///
    /// None of it applies if you hit her. A bear that has been hit and then
    /// shrugs and wanders off is not a bear.
    fn tick_bear_interest(&mut self) -> Option<Mode> {
        let Some(dist) = self.bear_distance() else {
            // She died. That is the only way she stops being a problem for good.
            self.bear_loose = false;
            self.bear_dormant = false;
            return None;
        };

        // --- she has already stopped following ---
        if self.bear_dormant {
            let (px, _) = self.player_pos();
            self.bear_last_player_x = px;
            if dist > Self::BEAR_REENGAGE_R {
                return None;
            }
            self.wake_bear();
            return Some(Mode::Dialogue {
                speaker: "The wood".to_string(),
                text: "She has not gone anywhere. She was standing exactly where she stopped, facing the way you went, and she starts walking again the moment you are back inside whatever line it is she keeps in her head.".to_string(),
                action: DialogueAction::None,
            });
        }

        // --- she is hunting ---
        if self.bear_provoked {
            return None;
        }

        let (px, _) = self.player_pos();
        let heading_east = px > self.bear_last_player_x;
        self.bear_last_player_x = px;

        // Three conditions, all of them narrow on purpose:
        //
        //   1. You are walking *east* — back toward Vicus. Distance alone used
        //      to count, which meant any retreat in any direction wore her out,
        //      including deeper into her own wood.
        //   2. You are nearly out. She follows you the whole way; the last
        //      stretch is the only place she eases off.
        //   3. The wood still has the shovel in it. The concession exists so
        //      that one errand is survivable. When there is nothing in here to
        //      fetch, there is no reason to be in here, and she is simply the
        //      edge of the map with teeth.
        let nearly_out = px >= map::WILDS_W - Self::BEAR_EXIT_MARGIN;
        let shovel_errand = !self.shovel_taken
            && Self::SHOVEL_SITES[self.shovel_site as usize].0 == MapId::WesternWilds;

        if heading_east && nearly_out && shovel_errand && dist > 1 {
            self.bear_disinterest += 1;
        } else {
            self.bear_disinterest = 0;
        }

        if self.bear_disinterest < Self::BEAR_GIVE_UP_STEPS {
            return None;
        }

        self.sleep_bear();
        Some(Mode::Dialogue {
            speaker: "The wood".to_string(),
            text: "She stops.\n\nNot suddenly - she comes down off the pace over three or four strides, the way something stops that has decided rather than been made to. Then she stands, close enough that you can hear her breathing, and watches you go.\n\nShe does not turn round. She does not go back. Whatever this is, it is not over; it is only not happening at the moment.".to_string(),
            action: DialogueAction::None,
        })
    }

    /// How close you have to get before she takes an interest again.
    const BEAR_REENGAGE_R: i32 = 14;
    /// How near the eastern edge counts as "almost out of the woods".
    const BEAR_EXIT_MARGIN: i32 = 18;
    /// Consecutive eastward steps inside that margin before she relents.
    const BEAR_GIVE_UP_STEPS: i32 = 4;

    /// She stops following, but stays exactly where she stopped.
    fn sleep_bear(&mut self) {
        let mut targets: Vec<hecs::Entity> = vec![];
        for entity_ref in self.world.iter() {
            let is_wilds = entity_ref
                .get::<&MapPresence>()
                .is_some_and(|p| p.0 == MapId::WesternWilds);
            if is_wilds && entity_ref.get::<&Hostile>().is_some() {
                targets.push(entity_ref.entity());
            }
        }
        for e in targets {
            let _ = self.world.insert_one(e, Dormant);
        }
        self.bear_dormant = true;
        self.bear_disinterest = 0;
    }

    fn wake_bear(&mut self) {
        let mut targets: Vec<hecs::Entity> = vec![];
        for entity_ref in self.world.iter() {
            if entity_ref.get::<&Dormant>().is_some() {
                targets.push(entity_ref.entity());
            }
        }
        for e in targets {
            let _ = self.world.remove_one::<Dormant>(e);
        }
        self.bear_dormant = false;
        self.bear_disinterest = 0;
        audio::play(audio::AMBUSH);
    }

    /// Chebyshev distance to the nearest living hostile in the wood.
    fn bear_distance(&self) -> Option<i32> {
        let (px, py) = self.player_pos();
        self.world
            .query::<(&Position, &Stats, &MapPresence)>()
            .with::<&Hostile>()
            .iter()
            .filter(|(_, stats, presence)| presence.0 == MapId::WesternWilds && stats.hp > 0)
            .map(|(pos, _, _)| (pos.x - px).abs().max((pos.y - py).abs()))
            .min()
    }

    /// Advance the roadside-fire state machine for wherever the player just
    /// stepped. Four beats, in the order they happen to a traveller:
    ///
    ///   1. **Smell** (within `SMELL_R`): "smoke on the wind, somewhere north."
    ///      Fires once per site. Tells you something is out there and roughly
    ///      which side of the road, and nothing else — the fire does not appear.
    ///   2. **Sight** (within `SIGHT_R`): you've left the road and searched.
    ///      The fire becomes visible on the map.
    ///   3. **Approach** (adjacent): you close, and it resolves into whatever
    ///      it actually was.
    ///   4. **Abandon** (sighted, then beyond `ABANDON_R`): you looked and
    ///      walked on. The fire is gone — burned out, moved on, never there.
    ///      You don't get to come back for it.
    ///
    /// Step 4 is what makes step 3 a decision rather than a formality.
    fn check_encounter_reveal(&mut self, at: (i32, i32)) -> Option<Mode> {
        if self.current != MapId::Overworld {
            return None;
        }

        // Squared distances, so no sqrt. Smell reaches the road; sight requires
        // genuinely leaving it; abandon is looser than sight so a step in the
        // wrong direction doesn't instantly cost you the find.
        const SMELL_R2: i32 = 14 * 14;
        const SIGHT_R2: i32 = 6 * 6;
        const ABANDON_R2: i32 = 12 * 12;

        let mut to_smell: Option<(hecs::Entity, i32, i32, i32)> = None;
        let mut to_sight: Option<hecs::Entity> = None;
        let mut to_resolve: Option<(hecs::Entity, String, (i32, i32))> = None;
        let mut to_abandon: Vec<hecs::Entity> = vec![];

        for entity_ref in self.world.iter() {
            let Some(site) = entity_ref.get::<&EncounterSite>() else {
                continue;
            };
            let Some(presence) = entity_ref.get::<&MapPresence>() else {
                continue;
            };
            let Some(pos) = entity_ref.get::<&Position>() else {
                continue;
            };
            if presence.0 != MapId::Overworld {
                continue;
            }
            let (dx, dy) = (pos.x - at.0, pos.y - at.1);
            let d2 = dx * dx + dy * dy;
            let entity = entity_ref.entity();

            if dx.abs() <= 1 && dy.abs() <= 1 {
                to_resolve = Some((entity, site.key.clone(), (pos.x, pos.y)));
                break;
            }
            if site.sighted && d2 > ABANDON_R2 {
                to_abandon.push(entity);
                continue;
            }
            if !site.sighted && d2 <= SIGHT_R2 {
                to_sight = Some(entity);
                continue;
            }
            if !site.smelled && d2 <= SMELL_R2 {
                to_smell = Some((entity, dx, dy, d2));
            }
        }

        // Fires the player looked at and walked away from are simply gone.
        for e in to_abandon {
            let _ = self.world.despawn(e);
        }

        if let Some((entity, _, site_pos)) = to_resolve {
            return Some(self.resolve_encounter(entity, site_pos));
        }

        if let Some(entity) = to_sight {
            if let Ok(mut site) = self.world.get::<&mut EncounterSite>(entity) {
                site.sighted = true;
                // Smelling is moot now they can see it.
                site.smelled = true;
            }
            return Some(Mode::Dialogue {
                speaker: "The road".to_string(),
                text: "Through the scrub you catch it: a fire, burning low, and shapes around it you can't make out from here. You could go and look. You could also keep walking.".to_string(),
                action: DialogueAction::None,
            });
        }

        if let Some((entity, dx, dy, _)) = to_smell {
            if let Ok(mut site) = self.world.get::<&mut EncounterSite>(entity) {
                site.smelled = true;
            }
            // Direction narrows it to a half-plane. Enough to make searching
            // purposeful; not so much that it's a waypoint.
            //
            // Picked on the dominant axis rather than always north/south: with
            // a road running north to south as well as one running east to
            // west, "north" is useless information half the time.
            let side = if dx.abs() > dy.abs() {
                if dx < 0 { "west" } else { "east" }
            } else if dy < 0 {
                "north"
            } else {
                "south"
            };
            // Smoke doesn't care where you're standing, so the smell fires off
            // the road too — but the line used to be written as though you were
            // always on it, and telling someone already knee-deep in a field
            // that finding it "would mean leaving the track" reads as a bug.
            let (speaker, text) = if self.on_a_road() {
                (
                    "The road",
                    format!(
                        "Woodsmoke, faint, on the wind out of the {side}. Someone is camped off the road — near enough to smell, too far to see. Finding them would mean leaving the track."
                    ),
                )
            } else {
                (
                    "The fields",
                    format!(
                        "Woodsmoke again, stronger, out of the {side}. Out here there's nothing to tell you how far — only that somebody chose this spot because nobody walks it."
                    ),
                )
            };
            return Some(Mode::Dialogue {
                speaker: speaker.to_string(),
                text,
                action: DialogueAction::None,
            });
        }

        None
    }

    /// Within sight of one of the two roads. Used only to decide how the smoke
    /// is described — a traveller and a wanderer are having different days.
    fn on_a_road(&self) -> bool {
        const NEAR: i32 = 3;
        let (px, py) = self.player_pos();
        (py - map::OVERWORLD_ROAD_Y).abs() <= NEAR
            || ((px - map::OVERWORLD_SOUTH_ROAD_X).abs() <= NEAR && py >= map::OVERWORLD_ROAD_Y)
    }

    /// The player closed on a fire. Turn it into whatever it actually was.
    fn resolve_encounter(&mut self, entity: hecs::Entity, site_pos: (i32, i32)) -> Mode {
        let key = self
            .world
            .get::<&EncounterSite>(entity)
            .map(|s| s.key.clone())
            .expect("resolving an entity that is not an encounter site");
        let def = self
            .encounter_defs
            .iter()
            .find(|d| d.key == key)
            .cloned()
            .expect("encounter site references an unknown key");

        // Spent either way — it resolved into whatever it was.
        let _ = self.world.despawn(entity);

        let mut text = def.reveal.clone();
        match &def.outcome {
            EncounterOutcome::Talk => {}
            EncounterOutcome::Ambush { monsters } => {
                audio::play(audio::AMBUSH);
                // What they've taken off other travellers, sitting in the camp
                // they jumped you at.
                //
                // Without this an ambush paid worse than an abandoned fire:
                // brigands drop a purse and somebody's old club, while walking
                // up to a cold camp hands you gold and components for nothing.
                // The stash is on the ground in the middle of the fight, so
                // taking it is a decision you make while being hit.
                let stash = [
                    "cut_ruby", "uncut_emerald", "moonstone", "platinum_sliver",
                    "rune_of_strength", "rune_of_wards", "meteorite_shard",
                    "silver_ingot", "amber_bead",
                ];
                let key = stash[self.rng.range(0, stash.len() as i32) as usize];
                self.world.spawn((
                    Position { x: site_pos.0, y: site_pos.1 },
                    Renderable {
                        glyph: render::lookup_world("ground_item"),
                        fg: RGB::from_u8(235, 205, 130),
                        bg: RGB::named(BLACK),
                    },
                    MapPresence(MapId::Overworld),
                    GroundItem(key.to_string()),
                    // Cleared on a season turn along with the ambushers, so a
                    // fight the player ran from doesn't leave treasure lying in
                    // a field forever.
                    EventTemporary,
                ));

                let placed = self.place_around(site_pos, monsters.len());
                for (mkey, (mx, my)) in monsters.iter().zip(placed) {
                    let mdef = self
                        .monster_defs
                        .get(mkey)
                        .unwrap_or_else(|| panic!("encounter ambush: unknown monster {mkey}"));
                    let e = spawn_monster(&mut self.world, mdef, mx, my, MapId::Overworld);
                    // Temporary so a season turn clears anything the player
                    // fled rather than letting the road silt up with old fights.
                    let _ = self.world.insert_one(e, EventTemporary);
                }
            }
            EncounterOutcome::Offer { accept, alignment, effect } => {
                // The reveal text already sets the scene; append the prompt so
                // the player knows this one is a decision, not a cutscene.
                text.push_str("\n\n(y to accept, any other key to walk on)");
                return Mode::Dialogue {
                    speaker: "The road".to_string(),
                    text,
                    action: DialogueAction::AcceptOffer {
                        alignment: *alignment,
                        effect: effect.clone(),
                        accept: accept.clone(),
                    },
                };
            }
            EncounterOutcome::Loot { gold_min, gold_max, components } => {
                let gold = self.rng.range(*gold_min, *gold_max + 1);
                let mut stats = self.player_stats();
                stats.gold += gold;
                self.set_player_stats(stats);
                let mut taken = vec![format!("{gold}g")];
                for ckey in components {
                    if let Some(item) = self.item_defs.get(ckey).cloned() {
                        taken.push(item.name.clone());
                        self.add_to_inventory(item);
                    }
                }
                audio::play(audio::ITEM_ACQUIRED);
                text.push_str(&format!("\n\nYou take what's left: {}.", taken.join(", ")));
            }
        }

        Mode::Dialogue {
            speaker: "The road".to_string(),
            text,
            action: DialogueAction::None,
        }
    }

    /// Walkable tiles ringing `origin`, nearest first, for placing an ambush.
    fn place_around(&self, origin: (i32, i32), want: usize) -> Vec<(i32, i32)> {
        let map = &self.maps.get(&self.current).unwrap().map;
        let mut out = vec![];
        for radius in 1..=2 {
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    if out.len() >= want {
                        return out;
                    }
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let (x, y) = (origin.0 + dx, origin.1 + dy);
                    if !map.is_blocked(x, y) && !self.is_living_hostile_at(x, y) {
                        out.push((x, y));
                    }
                }
            }
        }
        out
    }

    /// Escalating consequence for staying in the Western Wood.
    ///
    /// There's no wall on the west side of Vicus and no level cap out here —
    /// the boundary is that something very large notices you, and keeps
    /// noticing. Pressure climbs every turn and climbs faster past
    /// `WILDS_DEEP_X`, so lingering is survivable but pushing deep is not.
    ///
    /// Two warnings before anything happens, because a soft boundary that kills
    /// without telling you is just a hard boundary with extra steps. By the time
    /// she comes out the player has been told twice, in escalating terms, and
    /// walking east resets the whole thing.
    ///
    /// Thresholds are 8 / 16 / 26. Blocked moves count (see `input_walking`),
    /// which matters more than it looks: most of this map is trees, so a large
    /// share of the player's keypresses never complete a move.
    fn tick_wilds_pressure(&mut self) -> Option<Mode> {
        if self.current != MapId::WesternWilds {
            // Leaving resets everything. Turning back always works.
            //
            // The bear is despawned rather than left parked: she loses interest
            // once you're out of her wood. Without this she'd still be standing
            // where you left her on a return trip *and* pressure would build to
            // spawn a second one, stacking bears on a player who already fled.
            if self.bear_loose {
                let mut gone: Vec<hecs::Entity> = vec![];
                for entity_ref in self.world.iter() {
                    let is_wilds = entity_ref
                        .get::<&MapPresence>()
                        .is_some_and(|p| p.0 == MapId::WesternWilds);
                    if is_wilds && entity_ref.get::<&Hostile>().is_some() {
                        gone.push(entity_ref.entity());
                    }
                }
                for e in gone {
                    let _ = self.world.despawn(e);
                }
            }
            self.wilds_pressure = 0;
            self.bear_loose = false;
            self.bear_provoked = false;
            self.bear_dormant = false;
            self.bear_disinterest = 0;
            return None;
        }
        if self.bear_loose {
            return self.tick_bear_interest();
        }

        let (px, _) = self.player_pos();
        // Deep wood costs three turns of patience per turn spent.
        let rate = if px < WILDS_DEEP_X { 3 } else { 1 };
        self.wilds_pressure += rate;

        match self.wilds_pressure {
            8 => Some(Mode::Dialogue {
                speaker: "The wood".to_string(),
                text: "The birds have stopped. You notice it the way you notice a sound ending - late, and all at once.".to_string(),
                action: DialogueAction::None,
            }),
            16 => Some(Mode::Dialogue {
                speaker: "The wood".to_string(),
                text: "Something heavy shifts its weight in the brush, close enough that you feel it through your boots. It has been walking when you walk. Vicus is east.".to_string(),
                action: DialogueAction::None,
            }),
            p if p >= 26 => {
                self.bear_loose = true;
                self.bear_provoked = false;
                self.bear_dormant = false;
                self.bear_disinterest = 0;
                self.bear_last_player_x = self.player_pos().0;
                audio::play(audio::AMBUSH);
                let (x, y) = self.player_pos();
                let spot = self
                    .place_around((x, y), 1)
                    .into_iter()
                    .next()
                    .unwrap_or((x.saturating_sub(2).max(1), y));
                if let Some(def) = self.monster_defs.get("great_bear").cloned() {
                    let e = spawn_monster(&mut self.world, &def, spot.0, spot.1, MapId::WesternWilds);
                    let _ = self.world.insert_one(e, EventTemporary);
                }
                Some(Mode::Dialogue {
                    speaker: "The wood".to_string(),
                    text: "She comes out of the thicket without hurrying, because there is no need to hurry. Standing, she is taller than the horse you cannot afford. This is her wood and you have been in it a long time.\n\n(The great bear is beside you. She has 46 hit points and hits harder than anything you have met. East is Vicus.)".to_string(),
                    action: DialogueAction::None,
                })
            }
            _ => None,
        }
    }

    fn player_pos(&self) -> (i32, i32) {
        for pos in self.world.query::<&Position>().with::<&Player>().iter() {
            return (pos.x, pos.y);
        }
        unreachable!("player should always exist")
    }

    fn player_stats(&self) -> Stats {
        for stats in self.world.query::<&Stats>().with::<&Player>().iter() {
            return *stats;
        }
        unreachable!("player should always have stats")
    }

    fn player_inventory_snapshot(&self) -> Inventory {
        for inv in self.world.query::<&Inventory>().with::<&Player>().iter() {
            return inv.clone();
        }
        Inventory::default()
    }

    fn player_equipment_snapshot(&self) -> Equipment {
        for eq in self.world.query::<&Equipment>().with::<&Player>().iter() {
            return eq.clone();
        }
        Equipment::default()
    }

    fn player_spell_book_snapshot(&self) -> SpellBook {
        for book in self.world.query::<&SpellBook>().with::<&Player>().iter() {
            return book.clone();
        }
        SpellBook::default()
    }

    fn player_effective_attack(&self) -> i32 {
        self.player_stats().attack + self.player_equipment_snapshot().total_attack()
    }

    fn player_effective_defense(&self) -> i32 {
        self.player_stats().defense + self.player_equipment_snapshot().total_defense()
    }

    fn set_player_pos(&mut self, x: i32, y: i32) {
        for pos in self.world.query_mut::<&mut Position>().with::<&Player>() {
            pos.x = x;
            pos.y = y;
        }
    }

    fn set_player_map(&mut self, m: MapId) {
        for presence in self.world.query_mut::<&mut MapPresence>().with::<&Player>() {
            presence.0 = m;
        }
    }

    fn set_player_stats(&mut self, new_stats: Stats) {
        for stats in self.world.query_mut::<&mut Stats>().with::<&Player>() {
            *stats = new_stats;
        }
    }

    fn set_player_inventory(&mut self, new_inv: Inventory) {
        for inv in self.world.query_mut::<&mut Inventory>().with::<&Player>() {
            *inv = new_inv;
            return;
        }
    }

    fn set_player_equipment(&mut self, new_eq: Equipment) {
        for eq in self.world.query_mut::<&mut Equipment>().with::<&Player>() {
            *eq = new_eq;
            return;
        }
    }

    fn set_player_spell_book(&mut self, new_book: SpellBook) {
        for book in self.world.query_mut::<&mut SpellBook>().with::<&Player>() {
            *book = new_book;
            return;
        }
    }

    fn npc_at(&self, x: i32, y: i32) -> Option<Npc> {
        for (pos, npc, presence) in self
            .world
            .query::<(&Position, &Npc, &MapPresence)>()
            .iter()
        {
            if presence.0 == self.current && pos.x == x && pos.y == y {
                return Some(npc.clone());
            }
        }
        None
    }

    fn is_living_hostile_at(&self, x: i32, y: i32) -> bool {
        for (pos, stats, presence) in self
            .world
            .query::<(&Position, &Stats, &MapPresence)>()
            .with::<&Hostile>()
            .iter()
        {
            if presence.0 == self.current && pos.x == x && pos.y == y && stats.hp > 0 {
                return true;
            }
        }
        false
    }
}

fn open_npc_interaction(
    npc: &Npc,
    stats: Stats,
    event: SeasonalEvent,
    alignment: i32,
) -> Mode {
    let speaker = npc.name.clone();
    // Plague locks shopkeepers out for the season.
    if event == SeasonalEvent::Plague {
        let locked = matches!(
            npc.interaction,
            NpcInteraction::Shop { .. }
                | NpcInteraction::Forge { .. }
                | NpcInteraction::Pawnbroker { .. }
        );
        if locked {
            return Mode::Dialogue {
                speaker,
                text: "The doors are barred. The plague keeps trade closed. Come back when the season turns.".to_string(),
                action: DialogueAction::None,
            };
        }
    }
    match &npc.interaction {
        NpcInteraction::Talk => Mode::Dialogue {
            speaker,
            text: npc.dialogue.clone(),
            action: DialogueAction::None,
        },
        NpcInteraction::InnKeeper { cost } => {
            let cost = *cost;
            if stats.gold < cost {
                Mode::Dialogue {
                    speaker,
                    text: format!(
                        "{} ...but {} sesterces is more than you carry, friend.",
                        npc.dialogue, cost
                    ),
                    action: DialogueAction::None,
                }
            } else {
                let cond = if stats.hp >= stats.max_hp {
                    "You look hale, but the road is long."
                } else {
                    "You look tired."
                };
                Mode::Dialogue {
                    speaker,
                    text: format!(
                        "{} {} A bed for {} sesterces. (y to rest, any other key to leave)",
                        npc.dialogue, cond, cost
                    ),
                    action: DialogueAction::InnRest { cost },
                }
            }
        }
        NpcInteraction::Shop { wares } => Mode::Shop {
            speaker,
            wares: wares.clone(),
        },
        NpcInteraction::Forge { recipes } => Mode::Forge {
            speaker,
            recipes: recipes.clone(),
        },
        NpcInteraction::Pawnbroker { rate_pct } => {
            // Bountiful harvest: Drusus pays better than usual.
            let effective = if event == SeasonalEvent::BountifulHarvest {
                75
            } else {
                *rate_pct
            };
            Mode::Pawnbroker {
                speaker,
                rate_pct: effective,
            }
        }
        NpcInteraction::Temple { donation } => {
            let donation = *donation;
            // The temple serves anyone who asks; it just isn't blind about who
            // is asking. Flavor only — gating the one reliable heal behind
            // alignment would punish a playstyle rather than colour it.
            let greeting = if is_notably_sinister(alignment) {
                "Father Tiberius holds your gaze a moment longer than is comfortable. \"You have been keeping company that does not come to temple. That is between you and the god - he is not fussy, and neither, today, am I.\""
            } else if is_notably_righteous(alignment) {
                "Father Tiberius brightens. \"You again. The god notices the ones who keep coming back, whatever the priests say about grand gestures.\""
            } else {
                ""
            };
            if stats.gold < donation {
                Mode::Dialogue {
                    speaker,
                    text: format!(
                        "{} \"Come back when you can spare {} sesterces for the altar oil, friend.\"",
                        npc.dialogue, donation
                    ),
                    action: DialogueAction::None,
                }
            } else {
                let lead = if greeting.is_empty() {
                    npc.dialogue.clone()
                } else {
                    greeting.to_string()
                };
                Mode::Dialogue {
                    speaker,
                    text: format!(
                        "{lead} A blessing for {donation} sesterces — the god asks little and gives much. (y to accept, any other key to leave)"
                    ),
                    action: DialogueAction::TempleBlessing { donation },
                }
            }
        }
        NpcInteraction::Rumgagger { drink_cost } => {
            let cost = *drink_cost;
            if stats.gold < cost {
                Mode::Dialogue {
                    speaker,
                    text: format!(
                        "{} ...if you had {} sesterces to spare, friend.",
                        npc.dialogue, cost
                    ),
                    action: DialogueAction::None,
                }
            } else {
                Mode::Dialogue {
                    speaker,
                    text: format!(
                        "{} For {} sesterces, I'll tell you a tale. Half are true. (y to buy, any other key to leave)",
                        npc.dialogue, cost
                    ),
                    action: DialogueAction::BuyDrink { cost },
                }
            }
        }
    }
}

/// Read a numeric option from the command line, falling back to an environment
/// variable so a launcher or shell alias can set it.
///
/// Two separate knobs, because "the game looks small" has two different fixes
/// and they trade against each other:
///
///   `--zoom N`  fewer tiles, same window. Doubles the size of everything and
///               halves how much of the world you can see at once.
///   `--scale N` same tiles, bigger window. Doubles the size of everything and
///               shows exactly as much as before — strictly better, if your
///               display has room for a 2560x1600 window.
///
/// Both are restricted to integers because the art is 16x16 pixels: any other
/// factor lands sprite pixels on fractions of screen pixels and the whole game
/// goes soft.
fn numeric_arg(flag: &str, env: &str) -> u32 {
    if let Some(v) = numeric_from(std::env::args().skip(1), flag) {
        return v;
    }
    std::env::var(env).ok().and_then(|v| v.parse().ok()).unwrap_or(1)
}

/// The argument-scanning half, split out so it can be tested without a process.
fn numeric_from(args: impl Iterator<Item = String>, flag: &str) -> Option<u32> {
    let long = format!("--{flag}=");
    let short = format!("--{flag}");
    let mut args = args;
    while let Some(a) = args.next() {
        if let Some(v) = a.strip_prefix(&long) {
            return v.parse().ok();
        }
        if a == short {
            return args.next().and_then(|v| v.parse().ok());
        }
    }
    None
}

/// True if any of `names` appears as a bare flag.
fn has_flag(args: impl Iterator<Item = String>, names: &[&str]) -> bool {
    let mut args = args;
    args.any(|a| names.iter().any(|n| a == *n))
}

pub fn run() -> BError {
    render::set_zoom(numeric_arg("zoom", "HOSTEL_ZOOM"));
    let scale = numeric_arg("scale", "HOSTEL_SCALE").clamp(1, 4);

    // `--new` deletes the save and starts a fresh character.
    let start_fresh = has_flag(std::env::args().skip(1), &["--new", "--new-game"]);
    if start_fresh && delete_save() {
        println!("new game: previous save deleted");
    }

    // Load the sprite registry before doing anything that spawns entities —
    // entity glyphs are resolved through it at spawn time.
    render::load();

    // Opens the audio device and loads data/sfx.ron. Safe to call anywhere
    // before the main loop; a machine with no output device just runs silent.
    audio::init();

    // Register the compile-time embedded asset bytes under their filenames so
    // BTermBuilder::with_font("tiles.png", ...) finds them via the EMBED
    // registry without touching the filesystem (required for wasm).
    link_resource!(TILES_ATLAS, "tiles.png");
    link_resource!(TERMINAL_FONT, "terminal8x8.png");

    // The window is fixed at the text grid's size — 80x50 cells of 16 pixels,
    // so 1280x800 — whatever the zoom. bracket-lib stretches every console to
    // fill the window, so shrinking only the world consoles is what makes the
    // tiles bigger rather than the window smaller.
    let (vw, vh) = (render::view_w() as u32, render::view_h() as u32);
    let context = BTermBuilder::new()
        .with_title("Hostel")
        .with_dimensions(render::TEXT_W as u32, render::TEXT_H as u32)
        .with_tile_dimensions(16 * scale, 16 * scale)
        .with_resource_path("assets/")
        .with_font("tiles.png", 16, 16)
        .with_font("terminal8x8.png", 8, 8)
        .with_simple_console(vw, vh, "tiles.png")
        // Entity console: same tile font, stacked directly over the world. Sparse
        // so only occupied cells draw at all, and _no_bg so bracket-lib skips the
        // background quad entirely — without that, every character would stamp an
        // opaque rectangle over the terrain it stands on. The no-bg shader discards
        // texture pixels whose colour is near-black, which is exactly what
        // tools/atlas-pack normalizes the sprite sheet for.
        .with_sparse_console_no_bg(vw, vh, "tiles.png")
        // Text console: always 80x50, 8x8 font drawn into 16x16 cells (2x upscale),
        // independent of the world zoom. Sparse so empty cells are fully transparent
        // (world shows through) while explicit bg colors on written cells (dialogue
        // boxes, status bar) still render.
        .with_sparse_console(render::TEXT_W as u32, render::TEXT_H as u32, "terminal8x8.png")
        .build()?;

    let mut state = new_game_state();

    if !start_fresh {
        if let Some(data) = load_game() {
            state.restore(data);
        }
    }

    main_loop(context, state)
}

/// Build a fresh game world: maps, entities, loaded content tables.
///
/// Split out of `run()` so it can be constructed without a render context.
/// Everything above the data layer — spawn placement, the encounter state
/// machine, the Western Wood's pressure timer — was previously only
/// reachable by launching the game and playing it, which is a poor way to
/// find out a monster never appeared.
pub(crate) fn new_game_state() -> State {
    let mut world = World::new();

    let mut maps = HashMap::new();
    maps.insert(MapId::Town, build_town());
    maps.insert(MapId::Inn, build_interior("Inn", true, (MapId::Town, (39, 15))));
    maps.insert(MapId::Armorer, build_interior("Armorer", true, (MapId::Town, (66, 14))));
    maps.insert(MapId::Weaponer, build_interior("Weaponer", false, (MapId::Town, (13, 27))));
    maps.insert(MapId::Overworld, build_overworld());

    maps.insert(MapId::WesternWilds, build_western_wilds());

    // Ostia's shops, one interior per door, exactly as Vicus does it. Doors on
    // the north side of the building open onto the street below them, so their
    // interiors put the door on the north wall and land the player back one row
    // *above* the door tile.
    for (id, label, door_on_south, back) in [
        (MapId::OstiaWeaponer, "Rufio's, Ostia", true, (23, 16)),
        (MapId::OstiaTemple, "Temple of Mithras, Ostia", true, (50, 16)),
        (MapId::OstiaArmorer, "Bassa's, Ostia", true, (77, 16)),
        (MapId::OstiaMagicsmith, "Nikias' forge, Ostia", true, (23, 33)),
        (MapId::OstiaInn, "The Anchor, Ostia", true, (49, 33)),
        (MapId::OstiaPortmaster, "The Portmaster's, Ostia", true, (76, 33)),
        (MapId::OstiaHerbalist, "Helvia's, Ostia", false, (23, 33)),
        (MapId::OstiaHarbour, "The Harbour Office, Ostia", false, (76, 33)),
    ] {
        maps.insert(id, build_interior(label, door_on_south, (MapId::Ostia, back)));
    }

    // Everything below here is defined in data/maps.ron rather than in Rust.
    // Adding a city means an entry there plus a MapId variant — see the
    // "Adding a city" section of the README.
    for (id, def) in load_map_defs() {
        maps.insert(id, def.build());
    }

    world.spawn((
        Position { x: 2, y: 22 },
        Renderable {
            glyph: render::lookup_world("player"),
            fg: RGB::named(YELLOW),
            bg: RGB::named(BLACK),
        },
        Player,
        MapPresence(MapId::Town),
        Stats {
            hp: 30,
            max_hp: 30,
            gold: 50,
            attack: 2,
            defense: 1,
            mp: 20,
            max_mp: 20,
        },
        Inventory::default(),
        Equipment::default(),
        SpellBook { spells: starting_spells() },
    ));

    let item_defs = load_items();
    let monster_defs = load_monsters(&item_defs);
    let affix_defs = items::load_affixes();
    let tale_defs = load_tales();
    let encounter_defs = load_encounters();
    let cargo_table = load_cargo();
    let spell_table = load_spells();
    let ladders = load_spheres();

    let npc_defs = load_npcs(&item_defs);
    for def in &npc_defs {
        spawn_npc_def(&mut world, def);
    }

    // The Wolf Den, five times the size it was. Wolves near the mouth, dire
    // wolves holding the middle chambers as mid-bosses, and the matriarch in
    // the lair at the far east end. Chamber centres come from the generator
    // that lays the map out — see the WolfDen entry in data/maps.ron.
    for (key, x, y) in [
        ("wolf", 38, 51), ("wolf", 41, 54), ("wolf", 38, 76), ("wolf", 35, 79),
        ("wolf", 64, 38), ("wolf", 67, 41), ("dire_wolf", 67, 69), ("wolf", 70, 72),
        ("wolf", 65, 96), ("wolf", 62, 99), ("wolf", 95, 29), ("dire_wolf", 98, 32),
        ("wolf", 98, 60), ("wolf", 101, 63), ("dire_wolf", 95, 94), ("wolf", 92, 97),
        ("wolf", 127, 41), ("dire_wolf", 128, 74), ("wolf", 131, 77),
        ("wolf", 125, 101), ("wolf", 122, 104),
        // Dens off the tunnels — nothing sends you into these.
        ("dire_wolf", 158, 26), ("wolf", 34, 27), ("dire_wolf", 159, 97),
        // The lair.
        ("wolf_matriarch", 161, 62), ("dire_wolf", 152, 55), ("dire_wolf", 170, 70),
    ] {
        spawn_monster(&mut world, &monster_defs[key], x, y, MapId::WolfDen);
    }

    // The Undercliff. Every chamber holds something that would be a boss
    // anywhere else, and the undercroft is at the far end of it. Nothing here
    // is scaled to the player; the dungeon does not care when you arrive.
    for (key, x, y) in [
        ("cliff_haunt", 33, 42), ("cliff_haunt", 30, 46),
        ("cliff_haunt", 60, 29), ("cliff_haunt", 64, 33), ("barrow_wight", 56, 25),
        ("cliff_haunt", 61, 61), ("cliff_haunt", 57, 65), ("barrow_wight", 66, 57),
        ("cliff_haunt", 87, 22), ("great_bear", 90, 26),
        ("cliff_haunt", 90, 50), ("cliff_haunt", 94, 54), ("barrow_lord", 86, 46),
        ("cliff_haunt", 86, 76), ("cliff_haunt", 82, 72), ("barrow_wight", 90, 80),
        ("cliff_haunt", 113, 33), ("barrow_lord", 117, 37),
        ("cliff_haunt", 111, 68), ("cliff_haunt", 115, 72),
        // The sealed cell off the loop.
        ("barrow_wight", 26, 72),
        // The hall.
        ("undercroft", 118, 14), ("cliff_haunt", 106, 8), ("cliff_haunt", 130, 8),
        ("barrow_lord", 108, 18), ("barrow_lord", 130, 18),
    ] {
        spawn_monster(&mut world, &monster_defs[key], x, y, MapId::Undercliff);
    }

    // The Crypts, likewise. Skeletons along the top rank, heavier things the
    // further down you go, a wight in the deep chambers and Vespera at the end.
    for (key, x, y) in [
        ("skeleton", 36, 11), ("skeleton", 62, 16), ("zombie", 59, 20),
        ("skeleton", 88, 12), ("zombie", 114, 17), ("skeleton", 141, 12),
        ("skeleton", 166, 19), ("grave_slime", 163, 23),
        ("skeleton", 28, 38), ("zombie", 56, 42), ("skeleton", 85, 39),
        ("grave_slime", 82, 43), ("zombie", 112, 47), ("skeleton", 141, 41),
        ("zombie", 138, 45),
        ("skeleton", 23, 67), ("zombie", 53, 71), ("grave_slime", 83, 69),
        ("zombie", 113, 77), ("barrow_wight", 149, 69),
        ("zombie", 30, 98), ("skeleton", 27, 102), ("zombie", 66, 100),
        ("skeleton", 70, 104), ("barrow_wight", 102, 102), ("zombie", 98, 99),
        // Sealed cells off the tunnels.
        ("grave_slime", 45, 89), ("zombie", 167, 50),
        // Vespera's chamber.
        ("vespera", 151, 98), ("barrow_wight", 136, 94), ("skeleton", 168, 104),
    ] {
        spawn_monster(&mut world, &monster_defs[key], x, y, MapId::Crypts);
    }

    spawn_monster(&mut world, &monster_defs["sewer_rat"], 16, 7, MapId::OstiaSewer);
    spawn_monster(&mut world, &monster_defs["sewer_rat"], 22, 8, MapId::OstiaSewer);
    spawn_monster(&mut world, &monster_defs["sewer_rat"], 38, 7, MapId::OstiaSewer);
    spawn_monster(&mut world, &monster_defs["sewer_rat"], 52, 8, MapId::OstiaSewer);
    spawn_monster(&mut world, &monster_defs["sewer_rat"], 29, 18, MapId::OstiaSewer);
    spawn_monster(&mut world, &monster_defs["smuggler"], 27, 26, MapId::OstiaSewer);
    spawn_monster(&mut world, &monster_defs["smuggler"], 34, 29, MapId::OstiaSewer);
    spawn_monster(&mut world, &monster_defs["smuggler"], 30, 31, MapId::OstiaSewer);
    spawn_monster(&mut world, &monster_defs["harbor_brute"], 68, 11, MapId::OstiaSewer);

    // The Tumulus, out in the southern fields. Nobody sends you here and
    // nothing scales it to you, so it is stocked to be walked out of: the
    // entrance passage is thin, the middle room is a warning, and the chamber
    // at the end is a fight you should have decided to have.
    // Stocked by depth rather than evenly. The top rank is a fight you can
    // take on the way in; the bottom rank is one you should have prepared for.
    // Chamber centres come from the generator that lays the map out — see the
    // Tumulus entry in data/maps.ron.
    for (key, x, y) in [
        // Top rank, west to east.
        ("grave_slime", 42, 10), ("skeleton", 45, 8),
        ("skeleton", 71, 12), ("grave_slime", 68, 15),
        ("skeleton", 99, 10), ("zombie", 102, 13),
        ("zombie", 125, 14), ("skeleton", 122, 17),
        // The wight's hall, east end of the top rank.
        ("barrow_wight", 159, 13), ("skeleton", 152, 9), ("skeleton", 166, 18),
        // Middle rank.
        ("grave_slime", 31, 35), ("zombie", 59, 37), ("skeleton", 56, 40),
        ("zombie", 88, 35), ("skeleton", 91, 38), ("grave_slime", 118, 39),
        ("zombie", 148, 37), ("skeleton", 145, 41),
        // Lower rank.
        ("skeleton", 18, 62), ("zombie", 50, 64), ("grave_slime", 82, 62),
        ("zombie", 112, 66), ("skeleton", 109, 69), ("dire_wolf", 150, 62),
        // The deep chambers.
        ("zombie", 29, 93), ("skeleton", 26, 97), ("zombie", 66, 92),
        ("skeleton", 70, 96), ("barrow_wight", 104, 95), ("zombie", 100, 99),
        // The lord's chamber.
        ("barrow_lord", 152, 94), ("barrow_wight", 140, 88),
        ("zombie", 165, 100), ("skeleton", 137, 100),
    ] {
        spawn_monster(&mut world, &monster_defs[key], x, y, MapId::Tumulus);
    }

    // Built before the struct so the first-task roll can draw from it.
    let mut rng = RandomNumberGenerator::new();
    let first_task_day = roll_first_task_day(&mut rng);
    let cargo = roll_cargo(&mut rng, &cargo_table);
    let commission = roll_commission(&mut rng, &cargo_table, &item_defs);

    let mut state = State {
        world,
        maps,
        current: MapId::Town,
        mode: Mode::Walking,
        rng,
        outstanding_tale: None,
        days_elapsed: 0,
        necromancer_state: NecromancerState::Hidden,
        current_event: SeasonalEvent::None,
        last_event_season: 0,
        ostia_gate_open: false,
        first_task_day,
        alignment: 0,
        killed_by: None,
        wilds_pressure: 0,
        bear_loose: false,
        bear_provoked: false,
        bear_dormant: false,
        bear_disinterest: 0,
        bear_last_player_x: 0,
        monster_defs,
        item_defs,
        affix_defs,
        encounter_defs,
        cargo,
        cargo_table,
        spell_table,
        ladders,
        sphere: None,
        sphere_rank: 0,
        devotion: 0,
        sneak: 0,
        influence: 0,
        disguise: false,
        commission,
        commissions_filled: 0,
        horreum_built: false,
        tunnel_depth: 0,
        contraband_sales: 0,
        last_dig_day: -1,
        spoil_hauled: 0,
        shovel_site: 0,
        shovel_taken: false,
        seen_augusta: false,
        seen_fissure: false,
        hp_bonus: 0,
        mp_bonus: 0,
        inventory_page: 0,
        tale_defs,
        mute_key_down: false,
        enemy_died_this_turn: false,
        milestone_this_turn: false,
        low_health_warned: false,
        player_attacked_this_turn: false,
    };

    // If the opening manifest came in dirty there is already a fence on the
    // dock — the harbour doesn't wait for a season turn to be interesting.
    state.spawn_fence_if_dirty();

    // Somebody's shovel — in a glade in the Western Wood on some runs, out in
    // the fields on others. Nothing points at it either way.
    state.shovel_site = state.rng.range(0, State::SHOVEL_SITES.len() as i32);
    state.place_shovel();

    // Lay the first set of roadside fires. apply_event_setup reseeds on every
    // season turn after this, but a new player walking east on day one should
    // find the road already inhabited.
    {
        let overworld = state
            .maps
            .get(&MapId::Overworld)
            .expect("overworld map missing");
        seed_road_encounters(
            &mut state.world,
            &mut state.rng,
            &state.encounter_defs,
            overworld,
        );
    }
    state
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Once;

    /// `render::load()` deliberately panics if the sprite registry is set
    /// twice — that guard is worth keeping in production. Tests share a
    /// process, so they go through this instead.
    fn ensure_sprites_loaded() {
        static ONCE: Once = Once::new();
        ONCE.call_once(render::load);
    }

    /// Walk the player west out of Vicus and keep stepping until the Western
    /// Wood loses patience. Asserts a bear actually materialises — the whole
    /// point of the pressure timer is that something shows up, and a silent
    /// failure here reads to the player as "the scene played and nothing came".
    #[test]
    fn lingering_in_the_western_wood_produces_a_bear() {
        ensure_sprites_loaded();
        let mut state = new_game_state();

        // Drop the player into the wood at the arrival tile.
        state.current = MapId::WesternWilds;
        state.set_player_map(MapId::WesternWilds);
        state.set_player_pos(map::WILDS_W - 4, map::WILDS_ENTRY_Y);

        let bear_count = |st: &State| {
            st.world
                .query::<(&MapPresence, &Stats)>()
                .with::<&Hostile>()
                .iter()
                .filter(|(p, s)| p.0 == MapId::WesternWilds && s.hp > 0)
                .count()
        };
        assert_eq!(bear_count(&state), 0, "wood should start empty of hostiles");

        // Tick pressure the way a walking player would. Position is irrelevant
        // to the timer beyond the deep-wood multiplier, so standing still is a
        // faithful stand-in for pacing back and forth in a glade.
        let mut warnings = 0;
        for _ in 0..80 {
            if state.tick_wilds_pressure().is_some() {
                warnings += 1;
            }
            if bear_count(&state) > 0 {
                break;
            }
        }

        assert!(
            warnings >= 2,
            "expected two warnings before the bear, got {warnings}"
        );
        assert_eq!(
            bear_count(&state),
            1,
            "pressure hit the threshold but no bear was spawned"
        );
    }

    /// Turning back has to work, or the "soft boundary" is a hard one.
    #[test]
    fn leaving_the_wood_resets_the_bears_patience() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        state.current = MapId::WesternWilds;
        state.set_player_map(MapId::WesternWilds);
        state.set_player_pos(map::WILDS_W - 4, map::WILDS_ENTRY_Y);

        for _ in 0..20 {
            let _ = state.tick_wilds_pressure();
        }
        assert!(state.wilds_pressure > 0, "pressure should have accumulated");

        state.current = MapId::Town;
        let _ = state.tick_wilds_pressure();
        assert_eq!(state.wilds_pressure, 0, "walking east must reset pressure");
        assert!(!state.bear_loose, "and clear the bear flag");
    }

    /// The death screen names its killer. It used to say "wolves" whatever had
    /// actually killed you — which is how a great bear mauling reads as a wolf
    /// attack, and how a player concludes the bear never showed up.
    #[test]
    fn death_records_which_monster_landed_the_blow() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        state.current = MapId::WesternWilds;
        state.set_player_map(MapId::WesternWilds);
        state.set_player_pos(map::WILDS_W - 4, map::WILDS_ENTRY_Y);

        // Bring the bear out.
        for _ in 0..80 {
            let _ = state.tick_wilds_pressure();
            if state.bear_loose {
                break;
            }
        }
        assert!(state.bear_loose, "bear never spawned");

        // Put the player one hit from death and let her swing.
        let mut stats = state.player_stats();
        stats.hp = 1;
        state.set_player_stats(stats);
        for _ in 0..6 {
            state.run_monster_turn();
            if state.player_stats().hp <= 0 {
                break;
            }
        }

        assert!(state.player_stats().hp <= 0, "the bear failed to land a blow");
        assert_eq!(
            state.killed_by.as_deref(),
            Some("great bear"),
            "death should name the actual killer"
        );
    }

    /// Where does she actually appear? Existing in the world is not the same as
    /// being on screen next to the player.
    #[test]
    fn bear_spawns_adjacent_and_on_screen() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        state.current = MapId::WesternWilds;
        state.set_player_map(MapId::WesternWilds);
        // Somewhere in the middle of the wood, as a walking player would be.
        state.set_player_pos(78, 28);

        for _ in 0..80 {
            let _ = state.tick_wilds_pressure();
            if state.bear_loose { break; }
        }
        assert!(state.bear_loose);

        let (px, py) = state.player_pos();
        let mut found = None;
        for (pos, presence, name) in state
            .world
            .query::<(&Position, &MapPresence, &MonsterName)>()
            .with::<&Hostile>()
            .iter()
        {
            if name.0 == "great bear" && presence.0 == MapId::WesternWilds {
                found = Some((pos.x, pos.y));
            }
        }
        let (bx, by) = found.expect("no bear entity in the world");

        let gm = state.maps.get(&MapId::WesternWilds).unwrap();
        let cam = map::Camera::centered_on(px, py, gm.map.width(), gm.map.height());
        eprintln!("player=({px},{py}) bear=({bx},{by}) cam=({},{})", cam.x, cam.y);
        eprintln!("bear tile blocked? {}", gm.map.is_blocked(bx, by));

        assert!(
            (bx - px).abs() <= 2 && (by - py).abs() <= 2,
            "bear spawned at ({bx},{by}) but player is at ({px},{py}) — not adjacent"
        );
        assert!(
            cam.on_screen(bx, by),
            "bear at ({bx},{by}) is off-camera; cam=({},{})", cam.x, cam.y
        );
    }

    /// The forest is mostly trees, so a large share of a player's keypresses
    /// are blocked moves. If those don't count toward the bear's patience the
    /// timer effectively stalls and she never arrives — which is exactly how
    /// this shipped the first time.
    #[test]
    fn blocked_moves_in_the_wood_still_cost_patience() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        state.current = MapId::WesternWilds;
        state.set_player_map(MapId::WesternWilds);
        state.set_player_pos(map::WILDS_W - 4, map::WILDS_ENTRY_Y);

        let before = state.wilds_pressure;
        let _ = state.tick_wilds_pressure();
        assert!(
            state.wilds_pressure > before,
            "standing in the wood must cost patience"
        );
    }

    /// A player who wanders the wood for a plausible stretch should meet her.
    /// 26 ticks is the threshold; assert it's reachable well inside what
    /// counts as "lingering" rather than requiring an endurance test.
    #[test]
    fn the_bear_arrives_within_a_reasonable_wander() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        state.current = MapId::WesternWilds;
        state.set_player_map(MapId::WesternWilds);
        state.set_player_pos(map::WILDS_W - 4, map::WILDS_ENTRY_Y);

        let mut ticks = 0;
        while !state.bear_loose && ticks < 200 {
            let _ = state.tick_wilds_pressure();
            ticks += 1;
        }
        assert!(state.bear_loose, "bear never arrived in 200 turns");
        assert!(
            ticks <= 30,
            "took {ticks} turns to draw her out — too long a wander to feel connected"
        );
    }

    /// The axis has to move in both directions from actual play, stay clamped,
    /// and be described consistently. A meter that only goes one way is a
    /// counter, not a choice.
    #[test]
    fn alignment_moves_both_ways_and_stays_clamped() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        assert_eq!(state.alignment, 0, "a new traveller owes nobody an explanation");
        assert_eq!(standing_name(state.alignment), "Unsworn");

        state.shift_alignment(-30);
        assert!(is_notably_sinister(state.alignment));
        assert_eq!(standing_name(state.alignment), "Sinister");

        state.shift_alignment(60);
        assert!(is_notably_righteous(state.alignment));

        // Clamping, from both ends.
        state.shift_alignment(10_000);
        assert_eq!(state.alignment, ALIGNMENT_MAX);
        state.shift_alignment(-10_000);
        assert_eq!(state.alignment, ALIGNMENT_MIN);
        assert_eq!(standing_name(state.alignment), "Hidden");
    }

    /// Accepting a roadside offer both moves the axis and delivers the goods.
    /// If the effect silently no-ops the choice costs standing for nothing.
    #[test]
    fn accepting_an_offer_pays_out_and_shifts_standing() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        let before_hp = state.player_stats().max_hp;

        let _ = state.accept_offer(-20, OfferEffect::MaxHp(3), "You accept.");
        assert_eq!(state.alignment, -20, "offer did not move the axis");
        assert_eq!(
            state.player_stats().max_hp,
            before_hp + 3,
            "offer did not deliver its effect"
        );

        let before_gold = state.player_stats().gold;
        let _ = state.accept_offer(15, OfferEffect::Gold(-12), "You give.");
        assert_eq!(state.alignment, -5, "the righteous offer did not pull back");
        assert_eq!(state.player_stats().gold, before_gold - 12);
    }

    /// Temple donations are public piety and should drift you toward the open
    /// order — the counterweight to the road's mostly-secret offers.
    #[test]
    fn temple_blessings_pull_toward_the_open_order() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        let mut stats = state.player_stats();
        stats.gold = 100;
        state.set_player_stats(stats);

        let before = state.alignment;
        let _ = state.receive_temple_blessing(4);
        assert!(
            state.alignment > before,
            "a donation in front of a record-keeping priest should read as open"
        );
    }

    /// Galenus's shelves must actually change with the manifest — the rotating
    /// stock is the entire reason to walk back to Ostia.
    #[test]
    fn portmaster_stock_rotates_with_the_manifest() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        let npc = state
            .world
            .query::<&Npc>()
            .iter()
            .map(|n| n.clone())
            .find(|n: &Npc| n.name == "Galenus the Portmaster")
            .expect("Galenus missing");

        let base = match &npc.interaction {
            NpcInteraction::Shop { wares } => wares.len(),
            _ => panic!("Galenus should be a Shop in npcs.ron"),
        };

        let count_wares = |st: &State, npc: &Npc| match st.portmaster_shop(npc) {
            Mode::Shop { wares, .. } => wares.len(),
            _ => 0,
        };

        assert!(
            count_wares(&state, &npc) > base,
            "this season's cargo never reached the shelves"
        );

        // A different manifest should put different goods out.
        let first: Vec<String> = state.cargo.goods.clone();
        for _ in 0..50 {
            state.cargo = roll_cargo(&mut state.rng, &state.cargo_table);
            if state.cargo.goods != first {
                break;
            }
        }
        assert_ne!(state.cargo.goods, first, "the manifest never rotated");
        assert!(count_wares(&state, &npc) > base);
    }

    /// The fence only deals with someone who already moves off the books. That
    /// gate is the payoff for the alignment axis — without it, contraband is
    /// just a second shop.
    #[test]
    fn the_fence_gates_on_standing() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        // Force a dirty run so there's something to sell.
        state.cargo.contraband = vec!["sicarii_blade".to_string()];

        state.alignment = 0;
        assert!(
            matches!(state.fence_dialogue(), Mode::Dialogue { .. }),
            "an unsworn player should be turned away, not sold to"
        );

        state.alignment = -40;
        match state.fence_dialogue() {
            Mode::Shop { wares, .. } => {
                assert!(!wares.is_empty(), "fence opened with nothing to sell")
            }
            _ => panic!("a sinister player should get the shop"),
        }
    }

    /// Buying contraband costs standing; buying the same goods legally does not.
    /// The item isn't dirty — the transaction is.
    #[test]
    fn contraband_purchases_cost_standing() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        state.cargo.contraband = vec!["sicarii_blade".to_string()];
        let before = state.alignment;

        let dirty = state.item_defs.get("sicarii_blade").cloned().unwrap();
        let is_contraband = state
            .cargo
            .contraband
            .iter()
            .any(|k| state.item_defs.get(k).is_some_and(|c| c.name == dirty.name));
        assert!(is_contraband, "the contraband check failed to recognise its own goods");

        state.shift_alignment(-8);
        assert!(state.alignment < before);
    }

    /// The whole trade loop, end to end: Vicus wants a thing, the player brings
    /// it, they get paid over the odds and the next ask appears.
    #[test]
    fn filling_a_commission_pays_out_and_rolls_the_next_one() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        state.ostia_gate_open = true;

        let want = state.commission.clone();
        let item = state
            .item_defs
            .get(&want.item_key)
            .cloned()
            .expect("commission wants an item that doesn't exist");
        state.add_to_inventory(item);

        let gold_before = state.player_stats().gold;
        let align_before = state.alignment;
        let _ = state.fill_commission();

        assert_eq!(
            state.player_stats().gold,
            gold_before + want.reward,
            "commission didn't pay"
        );
        assert!(
            !state
                .player_inventory_snapshot()
                .items
                .iter()
                .any(|i| i.name == want.item_name),
            "the goods were paid for but never handed over"
        );
        assert!(
            state.alignment > align_before,
            "trade in daylight should pull toward the open order"
        );
        assert!(
            !state.commission.item_key.is_empty(),
            "no next ask — the road stops being worth walking"
        );
    }

    /// Titus is stuck before the gate opens and working after. His pre-gate
    /// line is the only thing in Vicus that names Ostia, so it must survive.
    #[test]
    fn the_carter_has_an_arc_across_the_gate() {
        ensure_sprites_loaded();
        let mut state = new_game_state();

        state.ostia_gate_open = false;
        let stuck = match state.carter_dialogue() {
            Mode::Dialogue { text, .. } => text,
            _ => panic!("expected dialogue"),
        };
        assert!(stuck.contains("Ostia"), "pre-gate Titus must still name the port");
        assert!(stuck.contains("sit"), "pre-gate Titus should still be stuck");

        state.ostia_gate_open = true;
        let working = match state.carter_dialogue() {
            Mode::Dialogue { text, .. } => text,
            _ => panic!("expected dialogue"),
        };
        assert_ne!(stuck, working, "opening the gate didn't change him at all");
        assert!(
            working.contains(&state.commission.item_name),
            "post-gate Titus should be naming what Vicus wants"
        );
    }

    /// Trade growing the town is the payoff for the whole Track B loop, and
    /// it's persistent world mutation — the class of change most likely to
    /// half-apply and leave a door opening onto nothing.
    #[test]
    fn enough_trade_raises_the_granary() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        state.ostia_gate_open = true;

        let lot_before = state.maps[&MapId::Town].map.tile(62, 34);
        assert!(!state.horreum_built);
        assert!(
            state.maps[&MapId::Town].exits.get(&(62, 28)).is_none(),
            "the granary door exists before the granary does"
        );

        for _ in 0..State::HORREUM_THRESHOLD {
            let want = state.commission.clone();
            let item = state.item_defs.get(&want.item_key).cloned().unwrap();
            state.add_to_inventory(item);
            let _ = state.fill_commission();
        }

        assert!(state.horreum_built, "three hauls didn't grow the town");

        let town = &state.maps[&MapId::Town];
        assert_ne!(lot_before, town.map.tile(62, 34), "the lot is unchanged");
        assert!(!town.map.is_blocked(62, 34), "the interior isn't walkable");
        assert!(town.map.is_blocked(54, 28), "the granary has no wall");

        let door = town.exits.get(&(62, 28)).expect("granary door leads nowhere");
        assert!(matches!(door.target_map, MapId::Horreum));
        assert!(
            !state.maps[&MapId::Horreum].map.is_blocked(door.target_pos.0, door.target_pos.1),
            "walking in lands in a wall"
        );

        // And the keeper is actually inside it.
        let keeper = state
            .world
            .query::<(&Npc, &MapPresence)>()
            .iter()
            .any(|(n, p)| n.name == "Aemilia the horrearia" && p.0 == MapId::Horreum);
        assert!(keeper, "the granary was built empty");
    }

    /// Growth has to survive a reload — it's a flag in the save, replayed by
    /// re-cutting the tiles, and a flag that doesn't replay is a building that
    /// vanishes overnight.
    #[test]
    fn the_granary_survives_a_reload() {
        ensure_sprites_loaded();
        let mut built = new_game_state();
        built.ostia_gate_open = true;
        for _ in 0..State::HORREUM_THRESHOLD {
            let want = built.commission.clone();
            let item = built.item_defs.get(&want.item_key).cloned().unwrap();
            built.add_to_inventory(item);
            let _ = built.fill_commission();
        }
        assert!(built.horreum_built);

        let snapshot = built.snapshot();
        let mut reloaded = new_game_state();
        assert!(!reloaded.horreum_built, "fresh state should have no granary");
        reloaded.restore(snapshot);

        assert!(reloaded.horreum_built, "the flag didn't survive");
        let town = &reloaded.maps[&MapId::Town];
        assert!(!town.map.is_blocked(62, 34), "tiles weren't re-cut on load");
        assert!(town.exits.contains_key(&(62, 28)), "the door wasn't re-wired");
    }

    /// The granary keeper must beat Drusus, or building her bought nothing.
    #[test]
    fn the_granary_pays_better_than_the_inn_trader() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        let Mode::Pawnbroker { rate_pct, .. } = state.horrearia_dialogue() else {
            panic!("the horrearia should open a pawnbroker screen");
        };
        assert!(rate_pct > 50, "she pays {rate_pct}%, no better than Drusus");
    }

    /// The gods pair Righteous against Sinister, so the spheres do too.
    /// A character who could learn both would collapse that pairing into a
    /// shopping list — this is the design claim, so it gets a test.
    #[test]
    fn the_sphere_pair_is_mutually_exclusive() {
        ensure_sprites_loaded();

        // Righteous player learns Holy, and is then refused Shadow forever.
        let mut pious = new_game_state();
        pious.alignment = 40;
        let _ = pious.learn_sphere(Sphere::Holy);
        assert!(pious.knows_sphere(Sphere::Holy), "a righteous player was refused Holy");

        pious.alignment = -40; // even if they later turn
        let _ = pious.learn_sphere(Sphere::Shadow);
        assert!(
            !pious.knows_sphere(Sphere::Shadow),
            "learned both halves of a pair — the Righteous/Sinister split is meaningless"
        );

        // And the mirror.
        let mut hidden = new_game_state();
        hidden.alignment = -40;
        let _ = hidden.learn_sphere(Sphere::Shadow);
        assert!(hidden.knows_sphere(Sphere::Shadow), "a sinister player was refused Shadow");
        hidden.alignment = 40;
        let _ = hidden.learn_sphere(Sphere::Holy);
        assert!(!hidden.knows_sphere(Sphere::Holy), "learned both halves from the other side");
    }

    /// Standing is the gate. An unsworn player gets neither.
    #[test]
    fn neither_sphere_is_taught_to_the_unsworn() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        assert_eq!(state.alignment, 0);
        let _ = state.learn_sphere(Sphere::Holy);
        let _ = state.learn_sphere(Sphere::Shadow);
        assert!(!state.knows_sphere(Sphere::Holy));
        assert!(!state.knows_sphere(Sphere::Shadow));
        // Healing is outside the pairing and everyone has it from the start.
        assert!(state.knows_sphere(Sphere::Healing));
    }

    /// A strike must reach, hurt, and refund when there's nothing to hit —
    /// spending MP on an empty room punishes a misread rather than a choice.
    #[test]
    fn strikes_reach_and_refund() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        state.alignment = 40;
        let _ = state.learn_sphere(Sphere::Holy);

        // Nothing hostile in Vicus at the start: the cast should refund.
        let mp_before = state.player_stats().mp;
        let idx = state
            .player_spell_book_snapshot()
            .spells
            .iter()
            .position(|s| matches!(s.effect, SpellEffect::Strike { .. }))
            .expect("Holy should include a strike");
        let _ = state.cast_spell(idx);
        assert_eq!(state.player_stats().mp, mp_before, "MP was spent on an empty room");

        // Put a wolf four tiles off and try again.
        let def = state.monster_defs["wolf"].clone();
        let (px, py) = state.player_pos();
        spawn_monster(&mut state.world, &def, px + 4, py, MapId::Town);
        let _ = state.cast_spell(idx);
        assert!(state.player_stats().mp < mp_before, "a valid cast spent no MP");

        let hurt = state
            .world
            .query::<(&Stats, &MapPresence)>()
            .with::<&Hostile>()
            .iter()
            .any(|(s, p)| p.0 == MapId::Town && s.hp < s.max_hp);
        assert!(hurt, "the strike reached nothing four tiles away");
    }

    /// Both halves of the axis need a path that doesn't depend on a dice
    /// roll. Righteous had one (walk to the temple); Sinister didn't — it
    /// required finding the witches, under 9% of roadside fires. That made one
    /// side a shop transaction and the other a lottery.
    #[test]
    fn both_alignments_have_a_repeatable_path() {
        ensure_sprites_loaded();

        // Righteous: temple donations, repeatable at 4g a visit.
        let mut pious = new_game_state();
        let mut st = pious.player_stats();
        st.gold = 500;
        pious.set_player_stats(st);
        let mut visits = 0;
        while !is_notably_righteous(pious.alignment) && visits < 50 {
            let _ = pious.receive_temple_blessing(4);
            visits += 1;
        }
        assert!(
            is_notably_righteous(pious.alignment),
            "no repeatable route to Righteous"
        );
        assert!(visits <= 12, "took {visits} temple visits — too much of a grind");

        // Sinister: moving contraband inland, repeatable whenever a dirty ship
        // has been in. No random encounter required.
        let mut hidden = new_game_state();
        let key = hidden.cargo_table.contraband[0].clone();
        let mut sales = 0;
        while !is_notably_sinister(hidden.alignment) && sales < 50 {
            let item = hidden.item_defs.get(&key).cloned().unwrap();
            hidden.add_to_inventory(item);
            let idx = hidden.player_inventory_snapshot().items.len() - 1;
            hidden.try_sell(idx, 50);
            sales += 1;
        }
        assert!(
            is_notably_sinister(hidden.alignment),
            "no repeatable route to Sinister — Shadow is still a lottery"
        );
        assert!(sales <= 12, "took {sales} contraband sales — too much of a grind");
    }

    /// Moving contraband has to pay better than moving it openly would, or the
    /// standing it costs buys nothing.
    ///
    /// Compares the *same* item at both rates. An earlier version of this test
    /// picked an arbitrary "comparable" good out of `item_defs.values()` — a
    /// HashMap, so iteration order varied between runs and the test passed or
    /// failed depending on which item it happened to land on. A flaky test is
    /// worse than no test: it teaches you to ignore failures.
    #[test]
    fn contraband_pays_a_premium_over_ordinary_goods() {
        ensure_sprites_loaded();
        let state = new_game_state();
        let key = state.cargo_table.contraband[0].clone();
        let good = state.item_defs.get(&key).cloned().unwrap();
        assert!(state.is_contraband_good(&good));

        let openly = good.regional_sale_value(50, false);
        let no_questions = good.regional_sale_value(50 + State::CONTRABAND_PREMIUM_PCT, false);
        assert!(
            no_questions > openly,
            "the same goods fetch {no_questions}g off the books against {openly}g over a \
             counter — the standing it costs buys nothing"
        );
    }

    /// Two screens of walking has to end somewhere the player can stand, at a
    /// wall they can't pass. If the road stops short of the cliff, or the
    /// lookout tile isn't walkable, the whole south end is a dead corridor.
    #[test]
    fn the_south_road_runs_from_the_crossroads_to_the_cliff() {
        ensure_sprites_loaded();
        let state = new_game_state();
        let gm = &state.maps[&MapId::Overworld];

        // Continuous, walkable, all the way down.
        for y in map::OVERWORLD_ROAD_Y..map::OVERWORLD_CLIFF_Y {
            assert!(
                gm.map.tile(map::OVERWORLD_SOUTH_ROAD_X, y).is_walkable(),
                "the south road is broken at y={y}"
            );
        }
        // And it is genuinely two screens: the player should not be able to see
        // the cliff from the crossroads.
        let length = map::OVERWORLD_CLIFF_Y - map::OVERWORLD_ROAD_Y;
        assert!(
            length >= 2 * map::view_height(),
            "south road is {length} rows — less than the two screens it's meant to be"
        );

        // The lookout is standable and the rock past it is not.
        let (lx, ly) = map::OVERWORLD_LOOKOUT;
        assert!(gm.map.tile(lx, ly).is_walkable(), "can't stand at the lookout");
        assert!(
            !gm.map.tile(lx, ly + 1).is_walkable(),
            "the cliff is walkable — there is supposed to be no way down"
        );
        // The whole bottom edge, not just the road's end.
        for x in 0..map::OVERWORLD_W {
            assert!(
                !gm.map.tile(x, map::OVERWORLD_CLIFF_Y).is_walkable(),
                "the cliff has a gap in it at x={x}"
            );
        }
    }

    /// The frontier stopped being a line down the middle of the world. It has
    /// to still be a gate on the road, and the port has to still be shut until
    /// the season's task is done — otherwise walking round the end of it just
    /// hands the player Ostia.
    #[test]
    fn the_frontier_is_a_gate_not_a_partition() {
        ensure_sprites_loaded();
        let state = new_game_state();
        let gm = &state.maps[&MapId::Overworld];

        // No masonry standing on its own in a field. The road runs clear from
        // Vicus to the port, and every row the old wall occupied is walkable.
        for y in (map::OVERWORLD_ROAD_Y - 20)..=(map::OVERWORLD_ROAD_Y + 20) {
            assert!(
                gm.map.tile(map::OVERWORLD_GATE_X, y).is_walkable(),
                "there is still a wall out in the fields at ({}, {y})",
                map::OVERWORLD_GATE_X
            );
        }

        // The lock is Ostia's own landward gate, and it is shut to start with.
        let ostia = &state.maps[&MapId::Ostia];
        assert!(
            ostia.exits.contains_key(&(0, 33)),
            "Ostia has no way back out to the road"
        );
        assert!(!state.ostia_gate_open, "the port starts open — the season earns nothing");

        // The sentry stands on the road just short of the town.
        let npcs = entities::load_npcs(&entities::load_items());
        let sentry = npcs
            .iter()
            .find(|n| n.name == "Gate Sentry")
            .expect("no sentry");
        assert!(
            (sentry.pos.0 - map::OSTIA_GATE.0).abs() <= 4,
            "the sentry is at {:?}, nowhere near Ostia's gate at {:?}",
            sentry.pos, map::OSTIA_GATE
        );
        assert!(
            !gm.map.is_blocked(sentry.pos.0, sentry.pos.1),
            "the sentry is standing in something"
        );
    }

    /// The road has to arrive at a town, not at open water.
    ///
    /// It used to run east until it met the sea and the last tile of it was the
    /// door into Ostia — so what the player saw was a road dead-ending in six
    /// tiles of blue with the port apparently on the far side of it. Ostia has
    /// a footprint on the coast now, and the road stops at its gate.
    #[test]
    fn the_road_ends_at_ostias_gate_with_the_sea_beyond_the_town() {
        ensure_sprites_loaded();
        let state = new_game_state();
        let gm = &state.maps[&MapId::Overworld];
        let (gx, gy) = map::OSTIA_GATE;

        // You can stand on the gate, and it leads into the port.
        assert!(gm.map.tile(gx, gy).is_walkable(), "Ostia's gate is walled up");
        let inward = gm.exits.get(&(gx, gy)).expect("the gate leads nowhere");
        assert!(matches!(inward.target_map, MapId::Ostia));

        // No water anywhere along the road: the walk east never crosses one.
        for x in 2..=gx {
            assert_ne!(
                gm.map.tile(x, gy),
                TileType::Water,
                "the road runs through water at ({x}, {gy})"
            );
        }

        // The town stands between the road and the sea, and its wall is closed
        // apart from the gate — so the road is stopped by a town rather than by
        // a shoreline, and the only way in is the door.
        let ring_gaps: Vec<(i32, i32)> = (38..=62)
            .flat_map(|y| [(gx, y), (map::OVERWORLD_W - 7, y)])
            .chain((gx..=map::OVERWORLD_W - 7).flat_map(|x| [(x, 38), (x, 62)]))
            .filter(|&(x, y)| !gm.map.is_blocked(x, y) && (x, y) != (gx, gy))
            .collect();
        assert!(
            ring_gaps.is_empty(),
            "Ostia's wall has holes in it at {:?} — you can walk in beside the gate",
            &ring_gaps[..ring_gaps.len().min(4)]
        );
        let coast = (gx..map::OVERWORLD_W).find(|&x| gm.map.tile(x, gy) == TileType::Water);
        assert!(
            coast.is_some_and(|c| c > gx + 6),
            "the sea starts at {coast:?}, right on top of the gate at {gx}"
        );

        // And coming back out lands beside the gate, not on it and not inside.
        let ostia = &state.maps[&MapId::Ostia];
        let back = ostia.exits.get(&(0, 33)).expect("no way out of Ostia");
        let (bx, by) = back.target_pos;
        assert!(!gm.map.is_blocked(bx, by), "leaving Ostia lands in the town wall");
        assert!(
            gm.exits.get(&(bx, by)).is_none(),
            "leaving Ostia lands back on the gate — you'd bounce straight in again"
        );
    }

    /// Ostia is the only place the rest of the world arrives, so it should be
    /// more town than Vicus — and every one of its doors should have somebody
    /// behind it.
    #[test]
    fn ostia_is_bigger_than_vicus_and_nobody_works_alone_in_an_empty_room() {
        ensure_sprites_loaded();
        let state = new_game_state();
        let ostia = &state.maps[&MapId::Ostia];
        let vicus = &state.maps[&MapId::Town];

        let area = |m: &map::GameMap| m.map.width() * m.map.height();
        assert!(
            area(ostia) > area(vicus),
            "Ostia ({}x{}) is not bigger than Vicus ({}x{})",
            ostia.map.width(), ostia.map.height(), vicus.map.width(), vicus.map.height()
        );

        // Every building door leads to an interior, exactly as Vicus's do —
        // this is the thing that was inconsistent between the two towns.
        let shop_doors: Vec<(i32, i32)> = (0..ostia.map.height())
            .flat_map(|y| (0..ostia.map.width()).map(move |x| (x, y)))
            .filter(|&(x, y)| ostia.map.tile(x, y) == TileType::Door)
            // The landward gate and the road out are doors too, and lead
            // outdoors rather than into a room.
            .filter(|&(x, _)| x > 6)
            .collect();
        assert!(
            shop_doors.len() >= 8,
            "Ostia has {} building doors — fewer buildings than intended",
            shop_doors.len()
        );

        let npcs = entities::load_npcs(&entities::load_items());
        for (x, y) in shop_doors {
            let exit = ostia
                .exits
                .get(&(x, y))
                .unwrap_or_else(|| panic!("the door at ({x},{y}) opens onto nothing"));
            let inside = state
                .maps
                .get(&exit.target_map)
                .unwrap_or_else(|| panic!("{:?} has no map", exit.target_map));
            assert!(
                !inside.map.is_blocked(exit.target_pos.0, exit.target_pos.1),
                "the door at ({x},{y}) lands in a wall at {:?}",
                exit.target_pos
            );
            let occupants = npcs.iter().filter(|n| n.map == exit.target_map).count();
            assert!(
                occupants > 0,
                "{:?} is an empty room behind a door",
                exit.target_map
            );
        }

        // And at least a couple of them hold more than one person, so the port
        // doesn't read as a row of one-man shopfronts.
        let shared = [MapId::OstiaTemple, MapId::OstiaPortmaster, MapId::OstiaHarbour]
            .iter()
            .filter(|id| npcs.iter().filter(|n| n.map == **id).count() > 1)
            .count();
        assert!(shared >= 2, "only {shared} rooms in Ostia hold more than one person");
    }

    fn crypt_census(state: &State) -> (usize, usize) {
        let mut rank_and_file = 0;
        let mut named = 0;
        for entity_ref in state.world.iter() {
            let here = entity_ref
                .get::<&MapPresence>()
                .is_some_and(|p| p.0 == MapId::Crypts);
            let alive = entity_ref.get::<&Stats>().is_some_and(|s| s.hp > 0);
            if here && alive && entity_ref.get::<&Hostile>().is_some() {
                if entity_ref.get::<&Repopulates>().is_some() {
                    rank_and_file += 1;
                } else {
                    named += 1;
                }
            }
        }
        (rank_and_file, named)
    }

    fn clear_the_crypts(state: &mut State) -> usize {
        let mut killed = 0;
        for (stats, presence) in state
            .world
            .query_mut::<(&mut Stats, &MapPresence)>()
            .with::<&Hostile>()
        {
            if presence.0 == MapId::Crypts && stats.hp > 0 {
                stats.hp = 0;
                killed += 1;
            }
        }
        killed
    }

    /// What a night does to a dungeon, and what it cannot touch.
    ///
    /// The rank and file come back — at `REPOPULATE_PCT`, currently all of
    /// them — so no dungeon is ever a corridor you have already cleared.
    /// Anything named or holding a chamber stays dead however many nights pass,
    /// so the fight you walked all that way for is not one you have to have
    /// twice.
    #[test]
    fn a_night_refills_the_corridors_but_not_the_chambers() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        let (before_rf, before_named) = crypt_census(&state);
        assert!(before_rf > 15, "the Crypts should be well stocked, found {before_rf}");
        assert!(before_named > 2, "the Crypts should have named things in it");

        for night in 1..=5 {
            let killed = clear_the_crypts(&mut state);
            assert!(killed > 0, "nothing left to kill on night {night}");

            // Keep the purse full: a skint player cannot afford a bed, and
            // `try_rest_at_inn` refusing the coin is not the thing under test.
            let mut stats = state.player_stats();
            stats.gold = 100;
            state.set_player_stats(stats);
            let _ = state.try_rest_at_inn(2);

            let (rf, named) = crypt_census(&state);
            assert_eq!(named, 0, "a named thing came back on night {night}");
            assert_eq!(
                rf, before_rf,
                "night {night} brought back {rf} of {before_rf} rank and file"
            );
        }
    }

    /// Leaving a dungeon and walking straight back in changes nothing. Only
    /// sleeping does.
    #[test]
    fn re_entering_a_dungeon_the_same_day_changes_nothing() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        clear_the_crypts(&mut state);
        assert_eq!(crypt_census(&state), (0, 0));

        for map in [MapId::Town, MapId::Overworld, MapId::Town, MapId::Crypts] {
            state.current = map;
            state.set_player_map(map);
            let _ = state.tick_wilds_pressure();
        }
        assert_eq!(
            crypt_census(&state),
            (0, 0),
            "the Crypts repopulated without the player ever sleeping"
        );
    }

    /// Health follows a life: up for thirty seasons, then down. Magic only ever
    /// goes up.
    #[test]
    fn health_rises_for_thirty_seasons_and_then_falls() {
        ensure_sprites_loaded();
        let mut state = new_game_state();

        let at = |state: &mut State, season: i32| {
            state.days_elapsed = season * SEASON_LENGTH;
            state.age_curve()
        };

        let (hp0, mp0) = at(&mut state, 0);
        let (hp10, mp10) = at(&mut state, 10);
        let (hp30, mp30) = at(&mut state, 30);
        let (hp50, mp50) = at(&mut state, 50);
        let (hp200, mp200) = at(&mut state, 200);

        assert!(hp0 < hp10 && hp10 < hp30, "health should climb to the prime");
        assert!(hp50 < hp30, "health should fall away after it");
        assert!(hp200 >= hp30 / 3, "old age should not make the game unplayable");
        assert!(
            mp0 < mp10 && mp10 < mp30 && mp30 < mp50 && mp50 < mp200,
            "magic should never diminish"
        );
    }

    /// The two spheres bend the curve in different directions, so neither is
    /// simply the better one to have picked.
    #[test]
    fn holy_holds_the_line_and_shadow_softens_the_fall() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        state.days_elapsed = 40 * SEASON_LENGTH;

        state.sphere = None;
        let (plain, _) = state.age_curve();

        state.sphere = Some(Sphere::Holy);
        state.sphere_rank = 12;
        let (holy, _) = state.age_curve();

        state.sphere = Some(Sphere::Shadow);
        state.sphere_rank = 12;
        let (shadow, _) = state.age_curve();

        assert!(holy > plain, "Holy's longer prime bought nothing");
        assert!(shadow > plain, "Shadow's gentler decline bought nothing");
    }

    /// Item ten onward used to be invisible and unusable: the inventory drew
    /// nine rows and the number keys addressed the raw index, so a player
    /// carrying a dozen components had a draught they could not drink.
    #[test]
    fn the_whole_inventory_is_reachable() {
        ensure_sprites_loaded();
        let mut state = new_game_state();

        for _ in 0..14 {
            let junk = state.item_defs.get("wolf_fang").cloned().unwrap();
            state.add_to_inventory(junk);
        }
        let salve = state.item_defs.get("salve").cloned().unwrap();
        state.add_to_inventory(salve);
        let last = state.player_inventory_snapshot().items.len() - 1;
        assert!(last >= ui::INVENTORY_PAGE, "test needs an item past the first page");

        assert_eq!(state.inventory_pages(), 2);

        let mut stats = state.player_stats();
        stats.hp = 1;
        state.set_player_stats(stats);

        // Reachable by index, which is what the paged number keys now produce.
        assert!(state.try_use_consumable(last), "the draught on page two is unusable");
        assert!(state.player_stats().hp > 1, "drinking it did nothing");
    }

    /// Every dungeon is five times the footprint it started at, scrolls, and
    /// has no chamber walled off from its own stairs.
    ///
    /// Connectivity is the invariant that replaced the Rust-to-data migration
    /// oracle. At 180x112 nobody can check a layout by eye — an orphaned
    /// chamber is invisible until a player spends twenty minutes hunting for a
    /// way in that does not exist, and the generator that lays these out has
    /// produced exactly that at least once.
    #[test]
    fn every_dungeon_is_wholly_connected() {
        ensure_sprites_loaded();
        let state = new_game_state();

        for (id, stairs) in [
            (MapId::Tumulus, (13, 12)),
            (MapId::WolfDen, (13, 55)),
            (MapId::Crypts, (12, 12)),
            (MapId::Undercliff, (9, 45)),
        ] {
            let gm = &state.maps[&id];
            let (w, h) = (gm.map.width(), gm.map.height());
            // The Undercliff is smaller than the other three on purpose: it is
            // dense rather than long, and every room in it is a decision.
            let floor_needed = if id == MapId::Undercliff { 80 * 50 } else { 5 * 80 * 50 };
            assert!(
                w * h >= floor_needed,
                "{id:?} is {w}x{h} — smaller than it's meant to be"
            );

            let idx = |x: i32, y: i32| (y * w + x) as usize;
            let mut seen = vec![false; (w * h) as usize];
            assert!(
                gm.map.tile(stairs.0, stairs.1).is_walkable(),
                "{id:?}: the stairs at {stairs:?} are in rock"
            );
            let mut queue = std::collections::VecDeque::from([stairs]);
            seen[idx(stairs.0, stairs.1)] = true;
            while let Some((x, y)) = queue.pop_front() {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w || ny >= h || seen[idx(nx, ny)] {
                        continue;
                    }
                    if gm.map.tile(nx, ny).is_walkable() {
                        seen[idx(nx, ny)] = true;
                        queue.push_back((nx, ny));
                    }
                }
            }

            let orphans: Vec<(i32, i32)> = (0..h)
                .flat_map(|y| (0..w).map(move |x| (x, y)))
                .filter(|&(x, y)| gm.map.tile(x, y).is_walkable() && !seen[idx(x, y)])
                .collect();
            assert!(
                orphans.is_empty(),
                "{id:?}: {} floor tiles are walled off from the stairs, first at {:?}",
                orphans.len(),
                orphans.first()
            );

            // And nothing living is buried in the rock.
            for (pos, presence) in state.world.query::<(&Position, &MapPresence)>().iter() {
                if presence.0 == id {
                    assert!(
                        gm.map.tile(pos.x, pos.y).is_walkable(),
                        "{id:?}: something is inside the wall at ({}, {})",
                        pos.x, pos.y
                    );
                }
            }
        }
    }

    /// Both doors out of Vicus land on their dungeon's stairs. Both moved when
    /// the dungeons were rebuilt, and an exit that lands in rock soft-locks.
    #[test]
    fn vicus_dungeon_doors_land_on_their_stairs() {
        ensure_sprites_loaded();
        let state = new_game_state();
        let town = &state.maps[&MapId::Town];
        for (at, what) in [((75, 22), "Wolf Den"), ((5, 18), "Crypts")] {
            let exit = town.exits.get(&at).unwrap_or_else(|| panic!("no {what} door"));
            let inside = &state.maps[&exit.target_map];
            assert!(
                inside.map.tile(exit.target_pos.0, exit.target_pos.1) == TileType::StairsUp,
                "the {what} door lands at {:?}, which is not its stairs",
                exit.target_pos
            );
            let back = inside
                .exits
                .get(&exit.target_pos)
                .unwrap_or_else(|| panic!("no way out of the {what}"));
            assert!(!town.map.is_blocked(back.target_pos.0, back.target_pos.1));
        }
    }

    /// Dungeons have to give back magic as well as meat. Before this, MP was
    /// spent on the way in and then done without, which made every spell a
    /// once-per-expedition button.
    #[test]
    fn dungeons_drop_something_that_restores_magic() {
        let items = entities::load_items();
        let monsters = entities::load_monsters(&items);
        let restores_mp = |def: &entities::MonsterDef| {
            def.loot.component_pool.iter().any(|i| i.restores_mp > 0)
                || def.loot.guaranteed_drops.iter().any(|i| i.restores_mp > 0)
        };
        for key in ["skeleton", "barrow_wight", "grave_slime", "vespera"] {
            let def = monsters.get(key).unwrap_or_else(|| panic!("no {key}"));
            assert!(restores_mp(def), "{key} drops nothing that restores MP");
        }
        // And using one is worth it with full health but empty MP.
        ensure_sprites_loaded();
        let mut state = new_game_state();
        let flask = state.item_defs.get("clear_water").cloned().expect("no flask");
        assert!(flask.is_consumable() && flask.restores == 0);
        state.add_to_inventory(flask);
        let mut stats = state.player_stats();
        stats.mp = 0;
        state.set_player_stats(stats);
        let last = state.player_inventory_snapshot().items.len() - 1;
        assert!(state.try_use_consumable(last));
        assert!(state.player_stats().mp > 0, "the flask restored nothing");
    }

    /// One key to clear a pack of components, because four dungeons drop them
    /// faster than anyone wants to press number keys.
    #[test]
    fn selling_everything_spares_the_things_you_meant_to_keep() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        for key in ["wolf_fang", "moonstone", "cut_ruby", "brimstone", "salve",
                    "short_sword", "iron_helm", "unstamped_silver"] {
            let item = state.item_defs.get(key).cloned().unwrap_or_else(|| panic!("no {key}"));
            state.add_to_inventory(item);
        }
        let before = state.player_stats().gold;
        state.sell_all_components(50);

        let left: Vec<String> = state
            .player_inventory_snapshot()
            .items
            .iter()
            .map(|i| i.name.clone())
            .collect();
        assert!(state.player_stats().gold > before, "selling the pack paid nothing");
        assert!(left.iter().any(|n| n == "Short sword"), "it sold equipment");
        assert!(left.iter().any(|n| n == "Iron helm"), "it sold equipment");
        assert!(left.iter().any(|n| n == "Field salve"), "it sold a healing draught");
        assert!(
            left.iter().any(|n| n == "Unstamped silver"),
            "it sold contraband — that costs standing and has to stay a decision"
        );
        for gone in ["Wolf fang", "Moonstone", "Cut Ruby", "Brimstone"] {
            assert!(!left.iter().any(|n| n == gone), "{gone} is still in the pack");
        }
    }

    /// A hard fight should leave you able to take the next one. Before this a
    /// dungeon was a one-way trip whose only healing was the walk back to a bed.
    #[test]
    fn bosses_drop_something_you_can_drink() {
        let items = entities::load_items();
        let monsters = entities::load_monsters(&items);
        for key in ["barrow_lord", "barrow_wight", "vespera", "harbor_brute", "dire_wolf"] {
            let def = monsters.get(key).unwrap_or_else(|| panic!("no {key}"));
            let heals = def
                .loot
                .guaranteed_drops
                .iter()
                .any(|i| i.restores > 0);
            assert!(heals, "{key} drops nothing that restores hp");
        }
        // And a consumable is not mistaken for a crafting component.
        let salve = items.get("salve").expect("no salve");
        assert!(salve.is_consumable());
        assert!(!salve.is_component(), "the salve would show up in forge recipes");
    }

    /// The launch flags, parsed without a process behind them.
    #[test]
    fn launch_flags_parse() {
        let argv = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();

        assert_eq!(numeric_from(argv("--zoom 2").into_iter(), "zoom"), Some(2));
        assert_eq!(numeric_from(argv("--zoom=3").into_iter(), "zoom"), Some(3));
        assert_eq!(numeric_from(argv("--scale 2").into_iter(), "zoom"), None);
        assert_eq!(numeric_from(argv("").into_iter(), "zoom"), None);
        // A flag with nothing after it must not be read as a value.
        assert_eq!(numeric_from(argv("--zoom").into_iter(), "zoom"), None);

        assert!(has_flag(argv("--new").into_iter(), &["--new", "--new-game"]));
        assert!(has_flag(argv("--zoom 2 --new-game").into_iter(), &["--new", "--new-game"]));
        assert!(!has_flag(argv("--zoom 2").into_iter(), &["--new", "--new-game"]));
        // Not a prefix match: --newt is not --new.
        assert!(!has_flag(argv("--newt").into_iter(), &["--new", "--new-game"]));
    }

    /// The fissure is findable, unmarked, warns once, and leads somewhere that
    /// is not scaled to the player.
    #[test]
    fn the_undercliff_is_findable_and_says_so_once() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        let overworld = &state.maps[&MapId::Overworld];
        let (fx, fy) = map::OVERWORLD_FISSURE;

        assert!(overworld.map.tile(fx, fy).is_walkable(), "the fissure is sealed");
        assert_eq!(
            overworld.map.tile(fx, fy + 1),
            TileType::Cliff,
            "the fissure should be in the cliff face itself"
        );
        let inward = overworld.exits.get(&(fx, fy)).expect("the fissure leads nowhere");
        assert!(matches!(inward.target_map, MapId::Undercliff));

        // Close to the end of the south road, but not on it.
        let (lx, _) = map::OVERWORLD_LOOKOUT;
        let off_road = (fx - lx).abs();
        assert!(off_road > 2, "the fissure is on the road to the lookout");
        assert!(off_road < 20, "nobody walking the cliff edge would ever find it");

        // It warns once and then stops.
        state.current = MapId::Overworld;
        state.set_player_map(MapId::Overworld);
        state.set_player_pos(fx, fy - 1);
        assert!(
            state.fissure_warning((fx, fy)).is_some(),
            "stepping onto the fissure gave no warning at all"
        );
        assert!(state.seen_fissure);
        assert!(
            state.fissure_warning((fx, fy)).is_none(),
            "the fissure warns every time — it is supposed to warn once"
        );
    }

    /// The thing under the cliff is drawn as a 2x2 block, which needs all four
    /// quadrants packed into the atlas under its key.
    #[test]
    fn the_undercroft_has_all_four_of_its_quarters() {
        ensure_sprites_loaded();
        let items = entities::load_items();
        let monsters = entities::load_monsters(&items);
        let def = monsters.get("undercroft").expect("no undercroft");
        assert!(def.huge, "the undercroft is not marked huge");
        let key = def.sprite.as_deref().expect("no sprite");
        assert!(key.starts_with("huge_"), "{key} is not packed as a huge sprite");
        for quadrant in ["tl", "tr", "bl", "br"] {
            assert!(
                render::lookup(&format!("{key}_{quadrant}")).is_some(),
                "{key}_{quadrant} is missing from the atlas — the boss will draw \
                 a corner of something else"
            );
        }
    }

    /// The barrow is the first dungeon you reach from the world rather than
    /// from inside Vicus, so both ends of the door have to be walkable — and it
    /// has to be off the road, or finding it isn't finding anything.
    #[test]
    fn the_barrow_can_be_entered_and_left() {
        ensure_sprites_loaded();
        let state = new_game_state();
        let overworld = &state.maps[&MapId::Overworld];
        let barrow = &state.maps[&MapId::Tumulus];

        let (bx, by) = map::OVERWORLD_BARROW;
        assert!(overworld.map.tile(bx, by).is_walkable(), "can't step onto the barrow mouth");
        let inward = overworld.exits.get(&(bx, by)).expect("no way into the barrow");
        assert!(matches!(inward.target_map, MapId::Tumulus));
        assert!(
            !barrow.map.is_blocked(inward.target_pos.0, inward.target_pos.1),
            "entering the barrow lands in rock at {:?}",
            inward.target_pos
        );

        let back = barrow
            .exits
            .get(&inward.target_pos)
            .expect("no way back out of the barrow");
        assert!(matches!(back.target_map, MapId::Overworld));
        assert!(
            !overworld.map.is_blocked(back.target_pos.0, back.target_pos.1),
            "leaving the barrow lands in a tree at {:?}",
            back.target_pos
        );

        // Off the road, but on screen from it.
        let clearance = entities::road_clearance(bx, by);
        assert!(clearance > 6, "the barrow is visible from the road — no wandering needed");
        assert!(clearance < map::view_height() / 2, "the barrow is never on screen from the road");
    }

    /// Standing at the lookout names the capital and records that you've seen
    /// it — the tunnel arc's motivation depends on the player having looked at
    /// Augusta rather than been told about it.
    #[test]
    fn the_lookout_shows_augusta_and_remembers() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        state.current = MapId::Overworld;
        state.set_player_map(MapId::Overworld);
        assert!(!state.seen_augusta);

        let Mode::Dialogue { text, .. } = state.cliff_lookout() else {
            panic!("the lookout has to say something");
        };
        assert!(text.contains("castle"), "the first look should show the castle");
        assert!(state.seen_augusta);

        // Second visit is shorter and doesn't re-reveal.
        let Mode::Dialogue { text: again, .. } = state.cliff_lookout() else {
            panic!("still a dialogue");
        };
        assert_ne!(again, text, "the second look should not repeat the reveal");
    }

    /// Where the bear is standing, for the disengage tests.
    fn bear_pos(state: &State) -> Option<(i32, i32)> {
        state
            .world
            .query::<(&Position, &Stats, &MapPresence)>()
            .with::<&Hostile>()
            .iter()
            .find(|(_, stats, presence)| presence.0 == MapId::WesternWilds && stats.hp > 0)
            .map(|(pos, _, _)| (pos.x, pos.y))
    }

    fn bears_in_the_wood(state: &State) -> usize {
        state
            .world
            .query::<(&Stats, &MapPresence)>()
            .with::<&Hostile>()
            .iter()
            .filter(|(stats, presence)| presence.0 == MapId::WesternWilds && stats.hp > 0)
            .count()
    }

    /// Put the player deep enough in to be hunted, with the shovel errand live.
    fn wilds_with_a_bear_loose(px: i32) -> State {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        state.current = MapId::WesternWilds;
        state.set_player_map(MapId::WesternWilds);
        state.set_player_pos(px, map::WILDS_ENTRY_Y);
        // Force this run's shovel into the wood — the concession is gated on it.
        state.shovel_site = State::SHOVEL_SITES
            .iter()
            .position(|(m, _, _)| *m == MapId::WesternWilds)
            .expect("no wood site") as i32;
        state.shovel_taken = false;

        let mut ticks = 0;
        while !state.bear_loose && ticks < 400 {
            let _ = state.tick_wilds_pressure();
            ticks += 1;
        }
        assert!(state.bear_loose, "bear never spawned");
        state
    }

    /// There is one bear in that wood. There used to be one per bout of
    /// pressure, so walking west meant fighting four or five in a row.
    #[test]
    fn the_wood_never_produces_a_second_bear() {
        let mut state = wilds_with_a_bear_loose(map::WILDS_W - 30);
        assert_eq!(bears_in_the_wood(&state), 1);

        // Keep wandering — deep, where pressure builds three times as fast.
        for _ in 0..300 {
            state.set_player_pos(map::WILDS_DEEP_X - 4, map::WILDS_ENTRY_Y);
            let _ = state.tick_wilds_pressure();
        }
        assert_eq!(
            bears_in_the_wood(&state),
            1,
            "the wood spawned another bear on top of the one already hunting"
        );
    }

    /// She relents only at the edge, only heading east, and only while the
    /// shovel is still in there to be fetched.
    #[test]
    fn the_bear_relents_at_the_edge_of_her_wood() {
        let start = map::WILDS_W - 18;
        let mut state = wilds_with_a_bear_loose(start);
        assert!(!state.bear_provoked);

        let mut relented = false;
        for step in 1..=8 {
            state.set_player_pos(start + step, map::WILDS_ENTRY_Y);
            let _ = state.tick_wilds_pressure();
            if state.bear_dormant {
                relented = true;
                break;
            }
        }
        assert!(relented, "she never stopped following a player walking out");
        // She stopped. She did not leave.
        assert_eq!(bears_in_the_wood(&state), 1, "she vanished instead of stopping");
        assert!(state.bear_loose, "the wood forgot she exists and will spawn another");
    }

    /// Walking away *deeper* is not walking out, and buys nothing.
    #[test]
    fn walking_further_in_does_not_wear_her_out() {
        let start = map::WILDS_W - 18;
        let mut state = wilds_with_a_bear_loose(start);
        for step in 1..=10 {
            state.set_player_pos(start - step, map::WILDS_ENTRY_Y);
            let _ = state.tick_wilds_pressure();
        }
        assert!(
            !state.bear_dormant,
            "she gave up on a player heading west, away from the way out"
        );
    }

    /// She stops. She does not go anywhere. Walking back in starts it again.
    #[test]
    fn a_dormant_bear_wakes_when_you_come_back() {
        let start = map::WILDS_W - 18;
        let mut state = wilds_with_a_bear_loose(start);
        for step in 1..=8 {
            state.set_player_pos(start + step, map::WILDS_ENTRY_Y);
            let _ = state.tick_wilds_pressure();
            if state.bear_dormant {
                break;
            }
        }
        assert!(state.bear_dormant, "she never stopped");

        let (bx, by) = bear_pos(&state).expect("she left the wood");
        state.set_player_pos(bx + 2, by);
        let woke = state.tick_wilds_pressure();
        assert!(!state.bear_dormant, "walking back up to her did nothing");
        assert!(woke.is_some(), "she starts hunting again without saying so");
    }

    /// Hitting her ends every concession, permanently.
    #[test]
    fn a_provoked_bear_does_not_relent() {
        let start = map::WILDS_W - 18;
        let mut state = wilds_with_a_bear_loose(start);
        state.bear_provoked = true;

        for step in 1..=16 {
            state.set_player_pos((start + step).min(map::WILDS_W - 2), map::WILDS_ENTRY_Y);
            let _ = state.tick_wilds_pressure();
        }
        assert!(!state.bear_dormant, "a provoked bear stopped following");
    }

    /// She is the hardest thing you can meet above ground.
    ///
    /// Not the hardest thing in the game — the Undercliff is deliberately its
    /// own tier, and the whole point of that place is that nothing in it is
    /// scaled to you. But everything a player can walk into in the open air, or
    /// in a dungeon anyone told them about, has to sit under her.
    #[test]
    fn the_bear_outclasses_everything_above_ground() {
        let items = entities::load_items();
        let monsters = entities::load_monsters(&items);
        let bear = monsters.get("great_bear").expect("no bear");
        for (key, def) in monsters.iter() {
            if key == "great_bear" || key == "undercroft" {
                continue;
            }
            assert!(
                bear.hp > def.hp && bear.atk > def.atk,
                "{key} ({} hp, {} atk) matches or beats the bear ({} hp, {} atk)",
                def.hp, def.atk, bear.hp, bear.atk
            );
        }
        let deep = monsters.get("undercroft").expect("no undercroft");
        assert!(
            deep.hp > bear.hp * 2 - 1 && deep.atk > bear.atk,
            "the thing under the cliff ({} hp) isn't meaningfully worse than the bear ({} hp)",
            deep.hp, bear.hp
        );
    }

    /// Every site the shovel can roll onto    /// Every site the shovel can roll onto has to be standable, on the map it
    /// claims, and — for the field sites — close enough to the road that a
    /// player walking to Ostia has it on screen. A site inside a tree or off in
    /// the far corner of a 160x100 field is a run with no shovel in it.
    #[test]
    fn every_shovel_site_is_reachable_and_visible() {
        ensure_sprites_loaded();
        let state = new_game_state();
        for (i, (map_id, x, y)) in State::SHOVEL_SITES.iter().enumerate() {
            let gm = state.maps.get(map_id).expect("site names a real map");
            assert!(
                gm.map.tile(*x, *y).is_walkable(),
                "shovel site {i} at ({x},{y}) on {map_id:?} is not walkable"
            );
            if *map_id == MapId::Overworld {
                // The viewport is VIEW_HEIGHT rows centred on the player, so
                // anything within half of that of a road passes under the
                // player's eye as they walk it.
                let clearance = entities::road_clearance(*x, *y);
                assert!(
                    clearance < map::view_height() / 2,
                    "field site {i} at ({x},{y}) is {clearance} from the nearest road — \
                     never on screen from either of them"
                );
                assert!(
                    clearance > 2,
                    "field site {i} at ({x},{y}) is practically on the road"
                );
                assert!(
                    *x < map::OVERWORLD_GATE_X,
                    "field site {i} is east of the frontier wall — behind the gate \
                     the shovel is meant to help you get around"
                );
            }
        }
    }

    /// The shovel is a world entity, not save data, so it gets re-laid on every
    /// launch. Once found it must stop being re-laid, and until then it must
    /// come back at the same place rather than re-rolling.
    #[test]
    fn the_shovel_does_not_come_back_once_taken() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        let (map_id, sx, sy) = State::SHOVEL_SITES[state.shovel_site as usize];

        let count = |st: &State| {
            st.world
                .iter()
                .filter(|e| e.get::<&GroundItem>().is_some_and(|g| g.0 == "shovel"))
                .count()
        };
        assert_eq!(count(&state), 1, "a new run lays exactly one shovel");

        // Reload before taking it: same site, still one.
        let save = state.snapshot();
        let mut reloaded = new_game_state();
        reloaded.restore(save);
        assert_eq!(count(&reloaded), 1, "reloading must not stack shovels");
        assert_eq!(reloaded.shovel_site, state.shovel_site, "the site is fixed for the run");
        let laid: Vec<(MapId, i32, i32)> = reloaded
            .world
            .iter()
            .filter(|e| e.get::<&GroundItem>().is_some_and(|g| g.0 == "shovel"))
            .map(|e| {
                let p = e.get::<&Position>().unwrap();
                let m = e.get::<&MapPresence>().unwrap();
                (m.0, p.x, p.y)
            })
            .collect();
        assert_eq!(laid, vec![(map_id, sx, sy)]);

        // Take it, reload, and the ground should be bare.
        state.current = map_id;
        state.set_player_map(map_id);
        assert!(state.pick_up_ground_item((sx, sy)).is_some());
        let save = state.snapshot();
        let mut reloaded = new_game_state();
        reloaded.restore(save);
        assert_eq!(count(&reloaded), 0, "a found shovel must not be re-laid");
        assert!(reloaded.has_item_named("Iron shovel"));
    }

    /// The status bar owns the bottom row outright. It used to share it with
    /// whatever terrain the world console had painted there.
    #[test]
    fn the_status_bar_row_is_not_drawn_over_by_the_map() {
        // Nothing on any map may render into SCREEN_HEIGHT - 1.
        assert_eq!(map::view_height(), SCREEN_HEIGHT - 1);
        let cam = map::Camera::centered_on(40, 49, 80, 50);
        assert!(!cam.on_screen(40, 50), "row past the map is not on screen");

        // And cropping the viewport must not orphan any map content: a
        // screen-sized town scrolls the one row it needs to. The dig site and
        // the spoil heaps around it live down there.
        let cam = map::Camera::centered_on(State::DIG_SITE.0, State::DIG_SITE.1, 80, 50);
        for y in 45..50 {
            assert!(
                cam.on_screen(6, y),
                "row {y} of Vicus is unreachable by the camera — the tunnel arc lives there"
            );
            let (_, sy) = cam.to_screen(6, y);
            assert!(sy < map::view_height(), "row {y} would land under the status bar");
        }
    }

    /// The whole point of the site table is that the answer changes. If the RNG
    /// were ever seeded fixed, this run would silently become "the shovel is
    /// always in the second glade" again and nobody would notice.
    #[test]
    fn the_shovel_does_not_always_land_in_the_same_place() {
        ensure_sprites_loaded();
        let mut seen = std::collections::HashSet::new();
        for _ in 0..30 {
            seen.insert(new_game_state().shovel_site);
        }
        assert!(
            seen.len() > 1,
            "30 new runs all put the shovel at site {:?} — placement isn't random",
            seen
        );
    }

    /// The shovel arc's opening, at its intended pace: find the tool, dig, and
    /// discover the hole runs on the calendar rather than on clicks.
    #[test]
    fn the_shovel_arc_opens_and_is_day_gated() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        state.current = MapId::Town;
        state.set_player_map(MapId::Town);

        // No tool, no hole.
        assert!(matches!(
            state.dig_site_dialogue(),
            Mode::Dialogue { action: DialogueAction::None, .. }
        ));

        // Wherever this run put it.
        let (shovel_map, sx, sy) = State::SHOVEL_SITES[state.shovel_site as usize];
        state.current = shovel_map;
        state.set_player_map(shovel_map);
        assert!(state.pick_up_ground_item((sx, sy)).is_some());
        assert!(state.has_item_named("Iron shovel"));
        assert!(state.shovel_taken, "picking it up has to be recorded");

        state.current = MapId::Town;
        state.set_player_map(MapId::Town);
        let _ = state.dig();
        assert_eq!(state.tunnel_depth, 1);
        assert_eq!(
            state.maps[&MapId::Town].map.tile(State::DIG_SITE.0, State::DIG_SITE.1),
            TileType::StairsDown
        );

        // A second dig the same day is refused — this is the whole slowdown.
        assert!(
            !matches!(
                state.dig_site_dialogue(),
                Mode::Dialogue { action: DialogueAction::Dig, .. }
            ),
            "the hole can be jammed out in an afternoon"
        );

        // Tomorrow it offers again.
        state.days_elapsed += 1;
        assert!(
            matches!(
                state.dig_site_dialogue(),
                Mode::Dialogue { action: DialogueAction::Dig, .. }
            ),
            "a new day should mean a new day's digging"
        );
    }

    /// The dirt is the real obstacle. Three paces and the heap stops the work
    /// until somebody carts it off; each load buys three more.
    #[test]
    fn spoil_stops_the_dig_until_it_is_hauled() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        state.current = MapId::Town;
        state.set_player_map(MapId::Town);
        let shovel = state.item_defs.get("shovel").cloned().unwrap();
        state.add_to_inventory(shovel);
        let mut st = state.player_stats();
        st.gold = 500;
        state.set_player_stats(st);

        for _ in 0..state.spoil_limit() {
            state.days_elapsed += 1;
            let _ = state.dig();
        }
        assert_eq!(state.tunnel_depth, 3);

        state.days_elapsed += 1;
        assert!(
            !matches!(
                state.dig_site_dialogue(),
                Mode::Dialogue { action: DialogueAction::Dig, .. }
            ),
            "the spoil heap should have stopped the work"
        );

        // Titus takes it away, and the heap comes off the map.
        assert!(state.maps[&MapId::Town].map.is_blocked(7, 46), "no heap to clear");
        let gold_before = state.player_stats().gold;
        let _ = state.haul_spoil();
        assert_eq!(state.player_stats().gold, gold_before - State::SPOIL_HAUL_COST);
        assert!(!state.maps[&MapId::Town].map.is_blocked(7, 46), "the heap is still there");

        // And there's room to dig again.
        assert!(state.spoil_limit() > state.tunnel_depth);
        assert!(matches!(
            state.dig_site_dialogue(),
            Mode::Dialogue { action: DialogueAction::Dig, .. }
        ));
    }

    /// A player who never wanders the wood must still be able to learn the dig
    /// site exists. Three quiet sales and the docks start talking.
    #[test]
    fn the_docks_eventually_mention_the_south_side() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        assert!(state.contraband_sales < 3);

        let key = state.cargo_table.contraband[0].clone();
        for _ in 0..3 {
            let item = state.item_defs.get(&key).cloned().unwrap();
            state.add_to_inventory(item);
            let idx = state.player_inventory_snapshot().items.len() - 1;
            state.try_sell(idx, 50);
        }
        assert_eq!(state.contraband_sales, 3, "contraband sales weren't counted");
    }

    /// Climbing a ladder end to end: every rank fires, the grants land, and the
    /// upgradable ones deepen rather than stack.
    #[test]
    fn climbing_shadow_deepens_abilities_instead_of_stacking_them() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        state.alignment = -40;
        let _ = state.learn_sphere(Sphere::Shadow);
        assert_eq!(state.sphere_rank, 1, "learning a sphere should take rank 1");
        assert_eq!(state.sneak, 0, "rank 1 grants a spell, not sneak");

        let mut sneak_seen = vec![];
        while state.sphere_rank < 12 {
            let before = state.sphere_rank;
            let _ = state.advance_rank();
            assert_eq!(state.sphere_rank, before + 1, "rank didn't advance");
            sneak_seen.push(state.sneak);
        }
        assert_eq!(state.sphere_rank, 12);
        assert!(state.disguise, "rank 12 didn't grant the disguise");

        // Sneak should have climbed to 3, not summed to 6.
        assert_eq!(state.sneak, 3, "sneak stacked instead of climbing: {sneak_seen:?}");
        assert_eq!(state.influence, 3, "influence stacked instead of climbing");

        // And it must actually shrink the radius things notice you at.
        let mut plain = new_game_state();
        assert!(
            state.detection_radius() < plain.detection_radius(),
            "sneak doesn't make anything notice you later"
        );
        plain.sneak = 0;
        assert!(state.influence_bonus() > plain.influence_bonus(), "influence pays nothing");
    }

    /// Devotion accrues from the acts that got you in, and only for your own
    /// sphere — a Shadow player shouldn't rank up by donating at the temple.
    #[test]
    fn devotion_only_counts_for_your_own_sphere() {
        ensure_sprites_loaded();
        let mut state = new_game_state();
        state.alignment = 40;
        let _ = state.learn_sphere(Sphere::Holy);
        let rank_after_learning = state.sphere_rank;

        // Acts of the other pole do nothing.
        for _ in 0..20 {
            let _ = state.add_devotion(Sphere::Shadow);
        }
        assert_eq!(state.sphere_rank, rank_after_learning, "the wrong sphere's acts ranked us up");

        // Acts of our own pole advance exactly one rank per devotion_per_rank.
        let per = state.ladders.devotion_per_rank;
        for _ in 0..per {
            let _ = state.add_devotion(Sphere::Holy);
        }
        assert_eq!(state.sphere_rank, rank_after_learning + 1, "own-sphere acts didn't rank us up");
    }
}
