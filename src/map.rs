use bracket_lib::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::render;

pub const SCREEN_WIDTH: i32 = 80;
pub const SCREEN_HEIGHT: i32 = 50;

/// Rows of the screen the map may draw into. The bottom row belongs to the
/// status bar and nothing else — the world console used to paint all 50 rows,
/// so terrain and sprites rendered underneath the status text and the two
/// fought over the same cells.
///
/// Note this is a viewport crop, not a map crop: the camera clamps to
/// `map_h - VIEW_HEIGHT`, so a screen-sized 80x50 town simply scrolls up by one
/// row when you walk into its bottom rows. Nothing on any map becomes
/// unreachable or unviewable — which matters, because the dig site sits at
/// (6, 46) and the spoil heaps around it.
pub fn view_height() -> i32 {
    render::view_h() - 1
}

/// Columns of map on screen. A separate thing from `SCREEN_WIDTH`, which is the
/// size the towns and interiors are *built* at and must not move.
pub fn view_width() -> i32 {
    render::view_w()
}

/// A viewport into a map. For maps no taller than `VIEW_HEIGHT` (interiors) the
/// camera clamps to (0,0) and rendering is identical to a direct 1:1 draw. For
/// taller maps (towns by one row, the overworld by many) it follows the player
/// and scrolls, clamped so the view never runs past the map edge.
#[derive(Clone, Copy)]
pub struct Camera {
    pub x: i32,
    pub y: i32,
}

impl Camera {
    pub fn centered_on(px: i32, py: i32, map_w: i32, map_h: i32) -> Self {
        let (vw, vh) = (view_width(), view_height());
        let max_x = (map_w - vw).max(0);
        let max_y = (map_h - vh).max(0);
        Camera {
            x: (px - vw / 2).clamp(0, max_x),
            y: (py - vh / 2).clamp(0, max_y),
        }
    }

    /// World coords -> screen coords.
    pub fn to_screen(&self, wx: i32, wy: i32) -> (i32, i32) {
        (wx - self.x, wy - self.y)
    }

    pub fn on_screen(&self, wx: i32, wy: i32) -> bool {
        let (sx, sy) = self.to_screen(wx, wy);
        sx >= 0 && sx < view_width() && sy >= 0 && sy < view_height()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum TileType {
    Wall,
    Floor,
    Street,
    Door,
    Grass,
    Tree,
    // Vicus' central feature was moved to its own `Well` variant; `Water` is kept
    // here for future maps that need actual water tiles (Mike's terrain types.rtf
    // lists coastal/ocean variants). Suppressing the unused-variant warning until
    // a map references it.
    #[allow(dead_code)]
    Water,
    Well,
    StairsDown,
    StairsUp,
    /// A way into somewhere, out in the open — a cave mouth, a barrow's
    /// doorway. Distinct from `StairsDown`, which is an interior staircase;
    /// this one has to read as a hole in a hillside from across a field, which
    /// is exactly what Mike's `dungeon_entrance` tile draws.
    DungeonEntrance,
    /// Impassable rock. Mike's terrain doc lists mountains as their own type
    /// ("slow/rocky footing / impassible / hills / gray rocks"); this is the
    /// impassable one, and the first barrier in the game that isn't a built
    /// wall or a tree. It closes the south end of the fields, and Augusta lies
    /// at the bottom of it.
    Cliff,
}

impl TileType {
    pub fn is_walkable(self) -> bool {
        matches!(
            self,
            TileType::Floor
                | TileType::Street
                | TileType::Door
                | TileType::Grass
                | TileType::StairsDown
                | TileType::StairsUp
                | TileType::DungeonEntrance
        )
    }

    /// (sprite_key, cp437_fallback_glyph, foreground tint)
    pub fn appearance(self) -> (&'static str, char, RGB) {
        match self {
            TileType::Wall => ("wall", '#', RGB::named(GRAY)),
            // Cooler and darker than the wall grey. The two are the only
            // impassable non-tree tiles and they sit next to each other on the
            // overworld, so they need to differ in luminance rather than hue.
            TileType::Cliff => ("cliff", '^', RGB::from_u8(122, 130, 138)),
            TileType::DungeonEntrance => ("dungeon_entrance", '>', RGB::from_u8(190, 175, 140)),
            // Near-white on purpose. A tint *multiplies* the sprite, so it can
            // only ever darken — the floor can never be brighter than its
            // source art, which is why an earlier attempt at "lighter dungeon
            // floors" that only changed this colour achieved nothing. (It in
            // fact achieved slightly less than nothing: bracket-lib's DARKGRAY
            // is (169,169,169), brighter than the value that replaced it.) The
            // fix was to change the tile — see floor_generic in
            // data/tile_curation.ron — and then get out of its way here.
            // Plain grey. The tile itself is flat near-white, so this colour is
            // the floor: no pattern, nothing competing with what is standing on
            // it. Two earlier goes at this were a dark speckle you could not see
            // monsters against, and a blue-lavender weave you could.
            TileType::Floor => ("floor_generic", '.', RGB::from_u8(142, 143, 148)),
            TileType::Street => ("street", ',', RGB::from_u8(139, 90, 43)),
            TileType::Door => ("door_closed", '+', RGB::named(YELLOW)),
            TileType::Grass => ("grass", '"', RGB::from_u8(40, 130, 50)),
            TileType::Tree => ("tree_bushy", 'T', RGB::from_u8(0, 100, 0)),
            TileType::Water => ("water", '~', RGB::named(BLUE)),
            TileType::Well => ("well", 'o', RGB::named(WHITE)),
            TileType::StairsDown => ("stairs_down", '>', RGB::named(WHITE)),
            TileType::StairsUp => ("stairs_up", '<', RGB::named(WHITE)),
        }
    }
}

/// One drawing instruction in a data-defined map.
///
/// The whole vocabulary, derived from what the eight hand-written builders in
/// this file actually did: they used `set`, `rect_filled` and `rect_outline`,
/// plus loops that amount to horizontal and vertical runs, plus one L-shaped
/// corridor walker in the Western Wood. That's it. Seven ops covers every map
/// in the game.
#[derive(Clone, Deserialize)]
pub enum MapOp {
    /// Paint the whole map. Usually the first op — Grass for open country,
    /// Wall or Tree for anything you carve passages out of.
    Fill { tile: TileType },
    Rect { x1: i32, y1: i32, x2: i32, y2: i32, tile: TileType },
    RectOutline { x1: i32, y1: i32, x2: i32, y2: i32, tile: TileType },
    HLine { y: i32, x1: i32, x2: i32, tile: TileType },
    VLine { x: i32, y1: i32, y2: i32, tile: TileType },
    Set { x: i32, y: i32, tile: TileType },
    /// Loose decoration — trees, rubble. A list rather than a rule, because
    /// scattered detail that reads as natural is nearly always hand-placed.
    Scatter { points: Vec<(i32, i32)>, tile: TileType },
    /// L-shaped corridor: horizontal from `from`, then vertical to `to`.
    /// Threads chambers together without carving a straight line.
    Path { from: (i32, i32), to: (i32, i32), tile: TileType },
}

#[derive(Clone, Deserialize)]
pub struct ExitDef {
    pub at: (i32, i32),
    pub to: MapId,
    pub pos: (i32, i32),
}

/// A map defined entirely in data. See data/maps.ron.
#[derive(Clone, Deserialize)]
pub struct MapDef {
    pub label: String,
    pub width: i32,
    pub height: i32,
    pub ops: Vec<MapOp>,
    #[serde(default)]
    pub exits: Vec<ExitDef>,
}

impl MapDef {
    /// Execute the ops in order onto a fresh map. Later ops paint over earlier
    /// ones, which is how a door gets punched through a wall that was drawn
    /// first — the same way the hand-written builders worked.
    pub fn build(&self) -> GameMap {
        let mut map = Map::filled(self.width, self.height, TileType::Wall);
        for op in &self.ops {
            match op {
                MapOp::Fill { tile } => {
                    map.rect_filled(0, 0, self.width - 1, self.height - 1, *tile)
                }
                MapOp::Rect { x1, y1, x2, y2, tile } => map.rect_filled(*x1, *y1, *x2, *y2, *tile),
                MapOp::RectOutline { x1, y1, x2, y2, tile } => {
                    map.rect_outline(*x1, *y1, *x2, *y2, *tile)
                }
                MapOp::HLine { y, x1, x2, tile } => {
                    for x in *x1..=*x2 {
                        map.set(x, *y, *tile);
                    }
                }
                MapOp::VLine { x, y1, y2, tile } => {
                    for y in *y1..=*y2 {
                        map.set(*x, y, *tile);
                    }
                }
                MapOp::Set { x, y, tile } => map.set(*x, *y, *tile),
                MapOp::Scatter { points, tile } => {
                    for (x, y) in points {
                        map.set(*x, *y, *tile);
                    }
                }
                MapOp::Path { from, to, tile } => {
                    let (mut x, mut y) = *from;
                    map.set(x, y, *tile);
                    while x != to.0 {
                        x += if to.0 > x { 1 } else { -1 };
                        map.set(x, y, *tile);
                    }
                    while y != to.1 {
                        y += if to.1 > y { 1 } else { -1 };
                        map.set(x, y, *tile);
                    }
                }
            }
        }

        let mut exits = HashMap::new();
        for e in &self.exits {
            exits.insert(e.at, Exit { target_map: e.to, target_pos: e.pos });
        }
        // `label` is &'static str on GameMap because every map was a literal in
        // source until now. Leaking here is deliberate and bounded: maps load
        // once at startup and live for the process.
        GameMap { map, label: Box::leak(self.label.clone().into_boxed_str()), exits }
    }
}

/// Every data-defined map, keyed by MapId. Adding a city is an entry here plus
/// one enum variant — no Rust map code at all.
pub fn load_map_defs() -> HashMap<MapId, MapDef> {
    let s = include_str!("../data/maps.ron");
    ron::from_str(s).expect("failed to parse data/maps.ron")
}

pub struct Map {
    tiles: Vec<TileType>,
    width: i32,
    height: i32,
}

impl Map {
    pub fn filled(width: i32, height: i32, tile: TileType) -> Self {
        Map {
            tiles: vec![tile; (width * height) as usize],
            width,
            height,
        }
    }

    pub fn set(&mut self, x: i32, y: i32, tile: TileType) {
        if x >= 0 && x < self.width && y >= 0 && y < self.height {
            let idx = xy_idx(x, y, self.width);
            self.tiles[idx] = tile;
        }
    }

    pub fn rect_filled(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, tile: TileType) {
        for y in y1..=y2 {
            for x in x1..=x2 {
                self.set(x, y, tile);
            }
        }
    }

    pub fn rect_outline(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, tile: TileType) {
        for x in x1..=x2 {
            self.set(x, y1, tile);
            self.set(x, y2, tile);
        }
        for y in y1..=y2 {
            self.set(x1, y, tile);
            self.set(x2, y, tile);
        }
    }

    /// The tile at a position, or `Wall` for anything off-map — out of bounds
    /// behaves like solid rock, which is what every caller wants.
    pub fn tile(&self, x: i32, y: i32) -> TileType {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return TileType::Wall;
        }
        self.tiles[xy_idx(x, y, self.width)]
    }

    pub fn is_blocked(&self, x: i32, y: i32) -> bool {
        // Delegates to `tile` so out-of-bounds handling lives in one place.
        !self.tile(x, y).is_walkable()
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn draw(&self, ctx: &mut BTerm, cam: &Camera) {
        ctx.set_active_console(render::CONSOLE_WORLD);
        // Render only the visible window into the map. The last row is the
        // status bar's and is never drawn into.
        for sy in 0..view_height() {
            for sx in 0..view_width() {
                let wx = sx + cam.x;
                let wy = sy + cam.y;
                if wx < 0 || wx >= self.width || wy < 0 || wy >= self.height {
                    continue;
                }
                let idx = xy_idx(wx, wy, self.width);
                let (key, _fallback, fg) = self.tiles[idx].appearance();
                let glyph = render::lookup_world(key);
                ctx.set(sx, sy, fg, RGB::named(BLACK), glyph);
            }
        }
    }
}

fn xy_idx(x: i32, y: i32, width: i32) -> usize {
    ((y * width) + x) as usize
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum MapId {
    Town,
    Inn,
    Weaponer,
    Armorer,
    WolfDen,
    Crypts,
    Overworld,
    Ostia,
    OstiaSewer,
    WesternWilds,
    /// Vicus's granary. Only reachable once trade has grown enough to build it.
    Horreum,
    /// A burial mound in the southern fields. Found by leaving the road.
    Tumulus,
    /// A fissure at the foot of the cliff. Unmarked, and not scaled to you.
    Undercliff,
    // Ostia's buildings. Vicus's shops are rooms you walk into through a door;
    // Ostia's were rooms drawn on the town map that you simply stood in, so the
    // same action — walking up to a shop — worked two different ways depending
    // on which town you were in. These make the port behave like the village.
    OstiaTemple,
    OstiaWeaponer,
    OstiaArmorer,
    OstiaMagicsmith,
    OstiaInn,
    OstiaPortmaster,
    OstiaHerbalist,
    OstiaHarbour,
}

#[derive(Clone, Copy)]
pub struct Exit {
    pub target_map: MapId,
    pub target_pos: (i32, i32),
}

pub struct GameMap {
    pub map: Map,
    pub label: &'static str,
    pub exits: HashMap<(i32, i32), Exit>,
}

pub fn build_town() -> GameMap {
    let mut map = Map::filled(SCREEN_WIDTH, SCREEN_HEIGHT, TileType::Grass);

    map.rect_outline(0, 0, SCREEN_WIDTH - 1, SCREEN_HEIGHT - 1, TileType::Wall);

    map.rect_outline(28, 5, 50, 14, TileType::Wall);
    map.rect_filled(29, 6, 49, 13, TileType::Floor);
    map.set(39, 14, TileType::Door);

    map.rect_outline(58, 5, 75, 13, TileType::Wall);
    map.rect_filled(59, 6, 74, 12, TileType::Floor);
    map.set(66, 13, TileType::Door);

    map.rect_outline(5, 28, 22, 40, TileType::Wall);
    map.rect_filled(6, 29, 21, 39, TileType::Floor);
    map.set(13, 28, TileType::Door);

    for x in 1..SCREEN_WIDTH - 1 {
        map.set(x, 22, TileType::Street);
    }
    map.set(40, 22, TileType::Well);
    map.set(75, 22, TileType::StairsDown);
    map.set(5, 18, TileType::StairsDown);
    // East gate: the road continues out of town to the overworld road to Ostia.
    map.set(SCREEN_WIDTH - 1, 22, TileType::Door);
    // West end of the road: a gap in the treeline where the track carries on
    // into the old forest. Not a gate and not maintained — Vicus simply stops
    // and the wood begins. Nothing bars it; what keeps people out is what
    // lives in there.
    map.set(0, 22, TileType::Grass);

    let trees = [
        (8, 3), (3, 8), (78, 6), (54, 4), (45, 18), (60, 25),
        (35, 35), (70, 40), (25, 18), (50, 30), (75, 35), (4, 45), (40, 45),
    ];
    for (x, y) in trees {
        map.set(x, y, TileType::Tree);
    }

    // The western wilds. Vicus doesn't end at a tidy wall on this side — it
    // peters out into old forest, thinning eastward, and the map edge behind
    // it is the real boundary. This is where the migrating wolves come down
    // from each season (the Wolf Den to the east is a separate local pack).
    //
    // The band skips y=17..25 so the road, the player's starting tile at
    // (2,22), and the approach to the Crypts stairs at (5,18) stay clear.
    for y in 1..SCREEN_HEIGHT - 1 {
        if (17..=25).contains(&y) {
            continue;
        }
        map.set(1, y, TileType::Tree);
        if y % 2 == 0 {
            map.set(2, y, TileType::Tree);
        }
        if y % 5 == 0 {
            map.set(3, y, TileType::Tree);
        }
    }

    let mut exits = HashMap::new();
    exits.insert((39, 14), Exit { target_map: MapId::Inn, target_pos: (40, 31) });
    exits.insert((66, 13), Exit { target_map: MapId::Armorer, target_pos: (40, 31) });
    exits.insert((13, 28), Exit { target_map: MapId::Weaponer, target_pos: (40, 19) });
    exits.insert((75, 22), Exit { target_map: MapId::WolfDen, target_pos: (13, 55) });
    exits.insert((5, 18), Exit { target_map: MapId::Crypts, target_pos: (12, 12) });
    // East gate -> the overworld road. Player emerges just inside the west edge.
    exits.insert((SCREEN_WIDTH - 1, 22), Exit { target_map: MapId::Overworld, target_pos: (3, 50) });
    // West track -> the wilds. Player emerges at the eastern edge of the wood.
    exits.insert((0, 22), Exit { target_map: MapId::WesternWilds, target_pos: (WILDS_W - 4, WILDS_ENTRY_Y) });

    GameMap { map, label: "Vicus (town)", exits }
}

/// The scrolling overworld between Vicus and Ostia. Larger than the screen
/// (160x100), so the camera follows the player. A road runs west (Vicus) to
/// east (Ostia, a port on the sea along the east edge).
pub const OVERWORLD_W: i32 = 160;
/// Tall enough for two full screens of field south of the road before the
/// cliff. The road sits at y=50 and the viewport is `VIEW_HEIGHT` rows, so
/// "two screens south" is 2 * 49 = 98 rows, putting the cliff at y=148.
pub const OVERWORLD_H: i32 = 154;
pub const OVERWORLD_ROAD_Y: i32 = 50;
/// Where the south road leaves the Ostia road. West of the frontier wall, so
/// it's open from the first day — the fields are for wandering, and gating
/// them behind the wolves would make the early game a corridor again.
pub const OVERWORLD_SOUTH_ROAD_X: i32 = 44;
/// The rock face that closes the south end. Everything from here to the bottom
/// edge is impassable.
pub const OVERWORLD_CLIFF_Y: i32 = 148;
/// The last tile of the south road: the lip of the cliff, with Augusta laid
/// out below and no way down from here.
pub const OVERWORLD_LOOKOUT: (i32, i32) = (OVERWORLD_SOUTH_ROAD_X, OVERWORLD_CLIFF_Y - 1);
/// The barrow's mouth, out in the fields east of the south road. Far enough off
/// it that you have to leave the track, close enough that it's on screen while
/// you walk past — the same bargain the roadside fires make.
pub const OVERWORLD_BARROW: (i32, i32) = (OVERWORLD_SOUTH_ROAD_X + 17, 104);
/// A crack in the base of the cliff, off to one side of the lookout. Close
/// enough to the end of the south road that anyone who walks the edge will find
/// it; far enough that nobody finds it by accident on the way to the view.
pub const OVERWORLD_FISSURE: (i32, i32) = (OVERWORLD_SOUTH_ROAD_X + 8, OVERWORLD_CLIFF_Y - 1);
/// Where the sentry stands on the road, a little short of Ostia.
///
/// There is no wall out here any more. There were two attempts at one: a full-
/// height partition that cut the world in half, then a short fortified stretch
/// that read, correctly, as a length of brickwork standing on its own in a
/// field with grass on both sides of it. A frontier post in open country needs
/// terrain or a town behind it to make sense of it, and this one had neither.
///
/// So the wall moved to where a wall belongs: Ostia has its own, around the
/// landward side of the town, with the sea closing the eastern edge. The
/// season's task is enforced at that gate (see the Ostia branch in
/// `State::try_move`), and out here there is only a man on the road.
pub const OVERWORLD_GATE_X: i32 = 124;
/// Where the road ends: Ostia's landward gate, on the town's western wall.
pub const OSTIA_GATE: (i32, i32) = (OVERWORLD_W - 20, OVERWORLD_ROAD_Y);

pub fn build_overworld() -> GameMap {
    let (w, h) = (OVERWORLD_W, OVERWORLD_H);
    let mut map = Map::filled(w, h, TileType::Grass);

    // The sea along the east edge — Ostia is a port.
    for y in 0..h {
        for x in (w - 6)..w {
            map.set(x, y, TileType::Water);
        }
    }

    // Tree lines frame the playable area so the player can't wander off-map.
    for x in 0..w {
        map.set(x, 0, TileType::Tree);
        map.set(x, 1, TileType::Tree);
        map.set(x, h - 2, TileType::Tree);
        map.set(x, h - 1, TileType::Tree);
    }
    for y in 0..h {
        map.set(0, y, TileType::Tree);
        map.set(1, y, TileType::Tree);
    }

    // The road, west to east, stopping at Ostia's landward gate.
    for x in 2..=OSTIA_GATE.0 {
        map.set(x, OVERWORLD_ROAD_Y, TileType::Street);
    }

    // The south road. It leaves the Ostia road at a crossroads in open field
    // and runs two screens down to the cliff, with nothing on it — the fields
    // to either side are the content, and the road is what makes crossing them
    // a choice rather than a chore.
    for y in OVERWORLD_ROAD_Y..OVERWORLD_CLIFF_Y {
        map.set(OVERWORLD_SOUTH_ROAD_X, y, TileType::Street);
    }

    // The cliff, closing the bottom of the map. Drawn after the border trees
    // so the south edge reads as rock rather than forest.
    for y in OVERWORLD_CLIFF_Y..h {
        for x in 0..w {
            map.set(x, y, TileType::Cliff);
        }
    }

    // Scattered trees for flavor (deterministic, away from the road).
    let trees = [
        (12, 20), (28, 35), (45, 18), (60, 70), (33, 78), (70, 28),
        (95, 65), (110, 22), (125, 75), (100, 40), (140, 60), (135, 30),
        (18, 65), (50, 60), (88, 80), (115, 85), (75, 15), (40, 88),
    ];
    for (x, y) in trees {
        map.set(x, y, TileType::Tree);
    }

    // Ostia itself, standing on the coast.
    //
    // Without this the road simply ran east until it hit the sea and the last
    // tile of it was the way into the port — so what the player actually saw
    // was a road dead-ending in six tiles of water with the town apparently on
    // the far side. It read as a river you were somehow crossing. The town has
    // a footprint now: walls between the road's end and the water, a gate where
    // the road arrives, and coast visible north and south of it.
    // Walls with a town inside them, not a slab of brick. Filling the whole
    // footprint solid stopped the road dead-ending in water but replaced one
    // odd-looking thing with another: a featureless red rectangle the size of a
    // screen. An outline with roofs and yards inside reads as somewhere people
    // live, at the scale the overworld draws things.
    let (tx1, ty1, tx2, ty2) = (OSTIA_GATE.0, 38, w - 7, 62);
    map.rect_filled(tx1, ty1, tx2, ty2, TileType::Floor);
    map.rect_outline(tx1, ty1, tx2, ty2, TileType::Wall);
    // Blocks inside the walls, with lanes between them.
    for (bx1, by1, bx2, by2) in [
        (tx1 + 2, ty1 + 2, tx1 + 6, ty1 + 8),
        (tx1 + 9, ty1 + 2, tx2 - 2, ty1 + 6),
        (tx1 + 2, ty1 + 11, tx1 + 5, ty2 - 2),
        (tx1 + 8, ty1 + 9, tx2 - 5, ty1 + 16),
        (tx2 - 3, ty1 + 9, tx2 - 1, ty2 - 4),
        (tx1 + 8, ty1 + 19, tx2 - 6, ty2 - 2),
    ] {
        map.rect_filled(bx1, by1, bx2, by2, TileType::Wall);
    }
    map.set(OSTIA_GATE.0, OSTIA_GATE.1, TileType::Door);

    // A coastline rather than a ruled line. The sea was a perfectly straight
    // six-column band, which next to a perfectly straight town wall made the
    // whole east edge look like a diagram.
    for y in 0..h {
        let ragged = match (y * 7 + (y / 3)) % 5 {
            0 | 1 => 0,
            2 => 1,
            3 => 2,
            _ => 1,
        };
        for x in (w - 6 - ragged)..(w - 6) {
            // Never eat into the town itself.
            if map.tile(x, y) == TileType::Grass {
                map.set(x, y, TileType::Water);
            }
        }
    }

    // A burial mound out in the grass. The first dungeon in the game that is
    // not entered from inside Vicus — you find this one by wandering.
    map.set(OVERWORLD_BARROW.0, OVERWORLD_BARROW.1, TileType::DungeonEntrance);

    // And a crack in the cliff itself. Nothing points at this one either, and
    // unlike the barrow, nothing in it is scaled to the player.
    map.set(OVERWORLD_FISSURE.0, OVERWORLD_FISSURE.1, TileType::DungeonEntrance);

    let mut exits = HashMap::new();
    exits.insert(
        OVERWORLD_BARROW,
        Exit { target_map: MapId::Tumulus, target_pos: (13, 12) },
    );
    exits.insert(
        OVERWORLD_FISSURE,
        Exit { target_map: MapId::Undercliff, target_pos: (9, 45) },
    );
    // West end of the road -> back through Vicus's east gate.
    exits.insert(
        (2, OVERWORLD_ROAD_Y),
        Exit { target_map: MapId::Town, target_pos: (SCREEN_WIDTH - 2, 22) },
    );
    // Ostia's landward gate, where the road arrives.
    exits.insert(
        OSTIA_GATE,
        Exit { target_map: MapId::Ostia, target_pos: (2, 33) },
    );

    GameMap { map, label: "The Road to Ostia", exits }
}

/// Ostia — a Roman port town on the sea. Screen-sized like Vicus (no scroll).
/// Harbor water across the south with a central dock walkway; a church at top
/// center for the priest; two stub buildings flanking it, left empty so
/// contributors can fill them following the Vicus pattern (add a building rect
/// + a door + an exit, then NPCs in data/npcs.ron).
// --- Replaced by data/maps.ron ---
//
// These four builders are no longer game code: the maps they describe now live
// in data. They're kept, test-only, as the reference oracle for
// `data_defined_maps_match_the_builders_they_replace` — the test that proves
// the translation was faithful tile-for-tile. Delete them and that proof goes
// with them.
#[cfg(test)]
pub fn build_ostia() -> GameMap {
    let mut map = Map::filled(SCREEN_WIDTH, SCREEN_HEIGHT, TileType::Grass);
    map.rect_outline(0, 0, SCREEN_WIDTH - 1, SCREEN_HEIGHT - 1, TileType::Wall);

    // Harbor: water across the south.
    for y in 45..SCREEN_HEIGHT - 1 {
        for x in 1..SCREEN_WIDTH - 1 {
            map.set(x, y, TileType::Water);
        }
    }
    // Central dock walkway running north from the harbor gate into town.
    for y in 23..49 {
        map.set(40, y, TileType::Street);
    }
    // Harbor gate at the south edge -> back to the overworld docks.
    map.set(40, SCREEN_HEIGHT - 1, TileType::Door);

    // Main east-west street.
    for x in 1..SCREEN_WIDTH - 1 {
        map.set(x, 23, TileType::Street);
    }

    // Church (top center) — houses the priest (see data/npcs.ron).
    map.rect_outline(33, 5, 47, 16, TileType::Wall);
    map.rect_filled(34, 6, 46, 15, TileType::Floor);
    map.set(40, 16, TileType::Door);

    // Stub building, west — empty, for a future shop.
    map.rect_outline(8, 6, 24, 16, TileType::Wall);
    map.rect_filled(9, 7, 23, 15, TileType::Floor);
    map.set(16, 16, TileType::Door);

    // Stub building, east — empty, for a future shop (a trader fits a port).
    map.rect_outline(56, 6, 72, 16, TileType::Wall);
    map.rect_filled(57, 7, 71, 15, TileType::Floor);
    map.set(64, 16, TileType::Door);

    // Spur street west off the dock walkway, ending at the cloaca grating.
    // Deliberately a side path rather than a tile on the walkway itself —
    // the player shouldn't fall into the sewer every time they walk up from
    // the harbor, but the spur reads as intentional so it's still findable.
    for x in 34..40 {
        map.set(x, 30, TileType::Street);
    }
    map.set(33, 30, TileType::StairsDown);

    let mut exits = HashMap::new();
    // Harbor gate -> overworld, landing just west of Ostia's entrance tile.
    exits.insert(
        (40, SCREEN_HEIGHT - 1),
        Exit { target_map: MapId::Overworld, target_pos: (OVERWORLD_W - 8, OVERWORLD_ROAD_Y) },
    );
    // Grating -> the cloaca beneath the town.
    exits.insert(
        (33, 30),
        Exit { target_map: MapId::OstiaSewer, target_pos: (5, 5) },
    );

    GameMap { map, label: "Ostia (port)", exits }
}

/// The Cloaca — Ostia's sewer, one floor, entered from the grating on the
/// spur street west of the dock. Rats in the corridors, smugglers holed up in
/// the side cistern, and a harbor brute in the flooded east chamber.
///
/// This is what makes the trip to Ostia pay: the town itself is a shop and a
/// temple, but the cloaca is where the loot is.
#[cfg(test)]
pub fn build_ostia_sewer() -> GameMap {
    let mut map = Map::filled(SCREEN_WIDTH, SCREEN_HEIGHT, TileType::Wall);

    // Entrance chamber (NW) — cramped, with the stairs back up.
    map.rect_filled(3, 3, 12, 10, TileType::Floor);
    map.set(5, 5, TileType::StairsUp);

    // Main drain: two-tile-wide corridor running the length of the level, so
    // there's room to fight without getting pinned in a one-tile hallway.
    map.rect_filled(12, 7, 70, 8, TileType::Floor);

    // Branch south into the side cistern — the smugglers' hideout.
    map.rect_filled(28, 8, 30, 22, TileType::Floor);
    map.rect_filled(22, 22, 40, 32, TileType::Floor);

    // Boss chamber (east) — wide, for the harbor brute.
    map.rect_filled(60, 4, 75, 18, TileType::Floor);

    // Standing water partway down the drain. Impassable, so the corridor
    // pinches and the player has to commit to a side.
    for y in 4..=6 {
        map.set(45, y, TileType::Water);
    }
    for y in 9..=11 {
        map.set(45, y, TileType::Water);
    }

    let mut exits = HashMap::new();
    exits.insert(
        (5, 5),
        Exit { target_map: MapId::Ostia, target_pos: (34, 30) },
    );

    GameMap { map, label: "The Cloaca", exits }
}

pub const WILDS_W: i32 = 120;
pub const WILDS_H: i32 = 60;
pub const WILDS_ENTRY_Y: i32 = 30;
/// West of this line the wood is old growth and the bear considers it hers.
/// Pressure builds faster past it — see `State::tick_wilds_pressure`.
pub const WILDS_DEEP_X: i32 = 45;

/// The old forest west of Vicus. Trackless, larger than the screen, and
/// deliberately without a destination — there is nothing to *find* here in the
/// way Ostia is something to find.
///
/// It exists because a town with a road that dead-ends at an invisible wall on
/// one side reads as a box rather than a place. Going west is possible; what
/// stops you is that something very large lives out there and grows less
/// tolerant the longer you stay. The boundary is enforced by threat rather than
/// geometry, which is the difference between a world and a level.
pub fn build_western_wilds() -> GameMap {
    let (w, h) = (WILDS_W, WILDS_H);
    let mut map = Map::filled(w, h, TileType::Tree);

    // Clearings and the gaps between them. Rather than carving a maze, punch
    // out overlapping glades along a rough east-west drift so the player can
    // always push deeper, but never along a straight line.
    let glades = [
        (108, 30, 10, 6), (96, 26, 9, 7), (88, 36, 8, 6),
        (78, 28, 10, 8), (68, 38, 9, 6), (62, 22, 8, 7),
        (52, 32, 10, 7), (44, 24, 8, 6), (38, 40, 9, 7),
        (30, 30, 10, 8), (22, 20, 8, 6), (18, 42, 9, 7),
        (10, 32, 8, 6),
    ];
    for (cx, cy, rw, rh) in glades {
        map.rect_filled(cx - rw / 2, cy - rh / 2, cx + rw / 2, cy + rh / 2, TileType::Grass);
    }
    // Thread the glades together so the wood is traversable without being open.
    for pair in glades.windows(2) {
        let (ax, ay, _, _) = pair[0];
        let (bx, by, _, _) = pair[1];
        let (mut x, mut y) = (ax, ay);
        while x != bx {
            x += if bx > x { 1 } else { -1 };
            map.set(x, y, TileType::Grass);
        }
        while y != by {
            y += if by > y { 1 } else { -1 };
            map.set(x, y, TileType::Grass);
        }
    }

    // A stream through the deep wood — flavour, and it forces a detour.
    for y in 8..(h - 8) {
        map.set(26, y, TileType::Water);
    }
    map.set(26, 30, TileType::Grass); // one crossing

    // Solid border; the map edge is the map edge.
    map.rect_outline(0, 0, w - 1, h - 1, TileType::Tree);

    // The way back to Vicus, on the eastern edge. The track has to run all the
    // way from the first glade to the map edge — a fixed-width stub left two
    // tiles of untouched forest between the two and sealed the whole wood off
    // from its own entrance. (Caught by
    // `western_wilds_is_traversable_end_to_end`, which is why it exists.)
    for x in glades[0].0..w {
        map.set(x, WILDS_ENTRY_Y, TileType::Grass);
    }

    let mut exits = HashMap::new();
    exits.insert(
        (w - 1, WILDS_ENTRY_Y),
        Exit { target_map: MapId::Town, target_pos: (1, 22) },
    );

    GameMap { map, label: "The Western Wood", exits }
}

pub fn build_interior(
    label: &'static str,
    door_on_south: bool,
    exit_to: (MapId, (i32, i32)),
) -> GameMap {
    let mut map = Map::filled(SCREEN_WIDTH, SCREEN_HEIGHT, TileType::Wall);

    let (x1, y1, x2, y2) = (30, 18, 50, 32);
    map.rect_filled(x1 + 1, y1 + 1, x2 - 1, y2 - 1, TileType::Floor);

    let (door_x, door_y) = if door_on_south { (40, y2) } else { (40, y1) };
    map.set(door_x, door_y, TileType::Door);

    let mut exits = HashMap::new();
    exits.insert(
        (door_x, door_y),
        Exit { target_map: exit_to.0, target_pos: exit_to.1 },
    );

    GameMap { map, label, exits }
}

#[cfg(test)]
pub fn build_crypts() -> GameMap {
    let mut map = Map::filled(SCREEN_WIDTH, SCREEN_HEIGHT, TileType::Wall);

    // Entrance chamber (NW)
    map.rect_filled(4, 5, 12, 11, TileType::Floor);
    map.set(8, 8, TileType::StairsUp);

    // Corridor east from entrance to central tomb
    map.rect_filled(12, 8, 30, 8, TileType::Floor);

    // Central tomb chamber
    map.rect_filled(25, 5, 38, 18, TileType::Floor);

    // Corridor to boss tomb
    map.rect_filled(38, 11, 50, 11, TileType::Floor);

    // Boss tomb (east)
    map.rect_filled(48, 5, 72, 25, TileType::Floor);

    let mut exits = HashMap::new();
    exits.insert((8, 8), Exit { target_map: MapId::Town, target_pos: (5, 19) });

    GameMap { map, label: "Crypts of Vicus", exits }
}

#[cfg(test)]
pub fn build_wolf_den() -> GameMap {
    let mut map = Map::filled(SCREEN_WIDTH, SCREEN_HEIGHT, TileType::Wall);

    // Entrance room (top-left)
    map.rect_filled(5, 5, 16, 15, TileType::Floor);
    // Stairs up at the entrance
    map.set(10, 10, TileType::StairsUp);

    // Corridor connecting entrance to boss room (along y=10)
    map.rect_filled(16, 9, 50, 11, TileType::Floor);

    // Boss room (right)
    map.rect_filled(50, 4, 72, 18, TileType::Floor);

    let mut exits = HashMap::new();
    exits.insert((10, 10), Exit { target_map: MapId::Town, target_pos: (74, 22) });

    GameMap { map, label: "Wolf Den", exits }
}


#[cfg(test)]
mod tests {
    use super::*;

    /// Every position a thing gets placed at has to be walkable, or the thing
    /// is stuck inside a wall and unreachable. Compile-time can't catch that —
    /// the coordinates are just integers. These assertions do.
    ///
    /// When a new city lands, add its map + placements here; it's cheap and it
    /// catches the single most common authoring mistake.
    fn assert_walkable(map: &Map, label: &str, points: &[(i32, i32, &str)]) {
        for &(x, y, what) in points {
            assert!(
                !map.is_blocked(x, y),
                "{label}: {what} at ({x},{y}) is inside a wall / blocked tile"
            );
        }
    }

    /// A trackless wood is very easy to carve into disconnected pockets. If the
    /// player can walk in and then find themselves unable to reach the deep
    /// west (or worse, unable to get back out), the map is broken in a way
    /// nothing else catches.
    #[test]
    fn western_wilds_is_traversable_end_to_end() {
        let gm = build_western_wilds();
        let map = &gm.map;
        let entry = (WILDS_W - 4, WILDS_ENTRY_Y);
        assert!(!map.is_blocked(entry.0, entry.1), "arrival tile is blocked");

        let mut seen = vec![false; (WILDS_W * WILDS_H) as usize];
        let idx = |x: i32, y: i32| (y * WILDS_W + x) as usize;
        let mut stack = vec![entry];
        seen[idx(entry.0, entry.1)] = true;

        while let Some((x, y)) = stack.pop() {
            for (dx, dy) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= WILDS_W || ny >= WILDS_H {
                    continue;
                }
                if seen[idx(nx, ny)] || map.is_blocked(nx, ny) {
                    continue;
                }
                seen[idx(nx, ny)] = true;
                stack.push((nx, ny));
            }
        }

        // The way home must always be reachable — this is a soft boundary, and
        // a soft boundary you can't retreat from is a hard one.
        assert!(
            seen[idx(WILDS_W - 1, WILDS_ENTRY_Y)],
            "the exit back to Vicus is unreachable from the arrival tile"
        );

        // The deep west has to be reachable or the bear guards nothing.
        let deep_reachable = (1..WILDS_DEEP_X)
            .any(|x| (1..WILDS_H - 1).any(|y| seen[idx(x, y)]));
        assert!(
            deep_reachable,
            "nothing west of WILDS_DEEP_X ({WILDS_DEEP_X}) is reachable — the \
             pressure mechanic has no territory to guard"
        );
    }

    /// Vicus's west road has to actually lead somewhere now.
    #[test]
    fn vicus_west_track_round_trips_to_the_wilds() {
        let town = build_town();
        let wilds = build_western_wilds();

        let out = town.exits.get(&(0, 22)).expect("Vicus west track exit missing");
        assert!(matches!(out.target_map, MapId::WesternWilds));
        assert!(
            !wilds.map.is_blocked(out.target_pos.0, out.target_pos.1),
            "walking west out of Vicus lands in a tree at {:?}",
            out.target_pos
        );

        let back = wilds
            .exits
            .get(&(WILDS_W - 1, WILDS_ENTRY_Y))
            .expect("wilds exit back to Vicus missing");
        assert!(matches!(back.target_map, MapId::Town));
        assert!(
            !town.map.is_blocked(back.target_pos.0, back.target_pos.1),
            "walking back east lands in a wall at {:?}",
            back.target_pos
        );
    }

    /// The data-defined maps must be byte-identical to the hand-written
    /// builders they replace.
    ///
    /// This is the whole safety net for the migration. A translated map that is
    /// *nearly* right — one wall short, a door a tile off — passes every other
    /// test in this file and then strands somebody in a corner at run time.
    /// Comparing tile-for-tile against the original builder makes that
    /// impossible to get wrong quietly.
    #[test]
    fn data_defined_maps_match_the_builders_they_replace() {
        let defs = load_map_defs();
        // Only the Cloaca is left. This oracle guarded the *migration* from Rust
        // to data — "the data version is byte-identical to the builder it
        // replaced" — and that job is finished for everything that has since
        // been redesigned in data/maps.ron: Ostia (rebuilt around a landward
        // approach), and the Wolf Den and the Crypts (both five times the size
        // they were). For those, the builder is no longer the answer; the
        // invariant that matters now is connectivity, which
        // `every_dungeon_is_wholly_connected` checks instead. The builders stay
        // as reference geometry for the placement tests below.
        let cases: [(MapId, GameMap); 1] = [(MapId::OstiaSewer, build_ostia_sewer())];

        for (id, original) in cases {
            let def = defs.get(&id).unwrap_or_else(|| panic!("{id:?} missing from data/maps.ron"));
            let built = def.build();

            assert_eq!(
                (built.map.width(), built.map.height()),
                (original.map.width(), original.map.height()),
                "{id:?}: dimensions differ"
            );

            let mut diffs = vec![];
            for y in 0..original.map.height() {
                for x in 0..original.map.width() {
                    if built.map.tile(x, y) != original.map.tile(x, y) {
                        diffs.push((x, y, original.map.tile(x, y), built.map.tile(x, y)));
                    }
                }
            }
            assert!(
                diffs.is_empty(),
                "{id:?}: {} tiles differ from the original builder. First few: {:?}",
                diffs.len(),
                &diffs[..diffs.len().min(5)]
            );

            assert_eq!(built.label, original.label, "{id:?}: label differs");

            let mut a: Vec<_> = original.exits.iter().map(|(k, v)| (*k, v.target_map, v.target_pos)).collect();
            let mut b: Vec<_> = built.exits.iter().map(|(k, v)| (*k, v.target_map, v.target_pos)).collect();
            a.sort_by_key(|e| e.0);
            b.sort_by_key(|e| e.0);
            assert_eq!(a, b, "{id:?}: exits differ");
        }
    }

    /// The shovel and the dig site both have to be somewhere a player can
    /// actually stand, and the shovel has to be inside the bear's tolerance —
    /// a prize you cannot survive collecting is not a prize.
    #[test]
    fn the_shovel_and_the_dig_site_are_reachable() {
        let wood = build_western_wilds();
        let town = build_town();

        assert!(!wood.map.is_blocked(96, 26), "the shovel is buried in a tree");
        assert!(!town.map.is_blocked(6, 46), "the dig site is inside something");

        // Flood-fill the wood from the arrival tile: the shovel must be
        // connected, not stranded in a sealed glade.
        let mut seen = vec![false; (WILDS_W * WILDS_H) as usize];
        let idx = |x: i32, y: i32| (y * WILDS_W + x) as usize;
        let mut stack = vec![(WILDS_W - 4, WILDS_ENTRY_Y)];
        seen[idx(WILDS_W - 4, WILDS_ENTRY_Y)] = true;
        while let Some((x, y)) = stack.pop() {
            for (dx, dy) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= WILDS_W || ny >= WILDS_H { continue; }
                if seen[idx(nx, ny)] || wood.map.is_blocked(nx, ny) { continue; }
                seen[idx(nx, ny)] = true;
                stack.push((nx, ny));
            }
        }
        assert!(seen[idx(96, 26)], "the shovel is walled off from the wood's entrance");

        // Rough walking distance from the entrance, against the bear's first
        // warning at 8 turns and her arrival at 26. Manhattan is generous here
        // (the wood is not open ground) but a shovel more than a dozen tiles in
        // means she is on you before you reach it.
        let steps = (WILDS_W - 4 - 96).abs() + (WILDS_ENTRY_Y - 26).abs();
        assert!(
            steps < 26,
            "the shovel is {steps} steps in — the bear arrives at 26, so it can't be fetched"
        );
    }

    #[test]
    fn vicus_placements_are_walkable() {
        let gm = build_town();
        assert_walkable(
            &gm.map,
            "Vicus",
            &[
                (2, 22, "player start"),
                (76, 21, "Titus the carter"),
                (18, 22, "Aulus"),
                (60, 22, "Cornelia"),
                (5, 18, "Crypts stairs"),
                (75, 22, "Wolf Den stairs"),
                (79, 22, "east gate"),
                (5, 12, "migrating wolf (north)"),
                (4, 31, "migrating wolf (south)"),
                (7, 24, "migrating wolf (road)"),
            ],
        );
    }

    /// The western treeline is scenery, not a maze. Every destination in Vicus
    /// has to stay reachable from the player's starting tile after it lands.
    #[test]
    fn vicus_is_fully_connected_after_the_treeline() {
        let gm = build_town();
        let map = &gm.map;
        let mut seen = vec![false; (SCREEN_WIDTH * SCREEN_HEIGHT) as usize];
        let idx = |x: i32, y: i32| (y * SCREEN_WIDTH + x) as usize;
        let mut stack = vec![(2i32, 22i32)];
        seen[idx(2, 22)] = true;

        while let Some((x, y)) = stack.pop() {
            for (dx, dy) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= SCREEN_WIDTH || ny >= SCREEN_HEIGHT {
                    continue;
                }
                if seen[idx(nx, ny)] || map.is_blocked(nx, ny) {
                    continue;
                }
                seen[idx(nx, ny)] = true;
                stack.push((nx, ny));
            }
        }

        for (x, y, what) in [
            (79, 22, "east gate / the way to Ostia"),
            (0, 22, "west track into the wood"),
            (5, 18, "Crypts stairs"),
            (75, 22, "Wolf Den stairs"),
            (39, 14, "Inn door"),
            (66, 13, "Armorer door"),
            (13, 28, "Weaponer door"),
            (76, 21, "Titus the carter"),
            (5, 12, "migrating wolf spawn (north)"),
            (4, 31, "migrating wolf spawn (south)"),
        ] {
            assert!(
                seen[idx(x, y)],
                "{what} at ({x},{y}) is unreachable from the player's start"
            );
        }
    }

    #[test]
    fn ostia_placements_are_walkable() {
        let gm = load_map_defs()
            .remove(&MapId::Ostia)
            .expect("Ostia missing from data/maps.ron")
            .build();
        assert_walkable(
            &gm.map,
            "Ostia",
            &[
                (2, 33, "arrival tile from the road"),
                (6, 33, "the landward gate"),
                (89, 24, "Cassia (beside the quay)"),
                (90, 33, "the quay"),
                (102, 33, "the end of the long jetty"),
                (46, 52, "cloaca grating"),
                (45, 52, "grating spur street"),
                (23, 15, "weaponer's door"),
                (50, 15, "temple door"),
                (77, 15, "armorer's door"),
                (23, 32, "magicsmith's door"),
                (49, 32, "inn door"),
                (76, 32, "portmaster's door"),
                (23, 34, "herbalist's door"),
                (76, 34, "harbour office door"),
            ],
        );
    }

    #[test]
    fn cloaca_placements_are_walkable() {
        let gm = build_ostia_sewer();
        assert_walkable(
            &gm.map,
            "Cloaca",
            &[
                (5, 5, "stairs up / arrival"),
                (16, 7, "sewer_rat"),
                (22, 8, "sewer_rat"),
                (38, 7, "sewer_rat"),
                (52, 8, "sewer_rat"),
                (29, 18, "sewer_rat (branch)"),
                (27, 26, "smuggler (cistern)"),
                (34, 29, "smuggler (cistern)"),
                (30, 31, "smuggler (cistern)"),
                (68, 11, "harbor_brute (boss room)"),
            ],
        );
    }

    /// An exit that lands the player inside a wall soft-locks them. Check both
    /// ends of every door we added.
    #[test]
    fn ostia_cloaca_round_trip_lands_on_walkable_tiles() {
        let mut defs = load_map_defs();
        let ostia = defs.remove(&MapId::Ostia).expect("Ostia missing").build();
        let sewer = build_ostia_sewer();

        let down = ostia.exits.get(&(46, 52)).expect("grating exit missing");
        assert!(matches!(down.target_map, MapId::OstiaSewer));
        assert!(
            !sewer.map.is_blocked(down.target_pos.0, down.target_pos.1),
            "descending the grating lands in a wall at {:?}",
            down.target_pos
        );

        let up = sewer.exits.get(&(5, 5)).expect("stairs-up exit missing");
        assert!(matches!(up.target_map, MapId::Ostia));
        assert!(
            !ostia.map.is_blocked(up.target_pos.0, up.target_pos.1),
            "climbing out of the cloaca lands in a wall at {:?}",
            up.target_pos
        );
    }

    /// The boss room is only worth building if the player can reach it.
    /// Flood-fill from the entrance and confirm every spawn is connected.
    #[test]
    fn cloaca_is_fully_connected() {
        let gm = build_ostia_sewer();
        let map = &gm.map;
        let mut seen = vec![false; (SCREEN_WIDTH * SCREEN_HEIGHT) as usize];
        let mut stack = vec![(5i32, 5i32)];
        let idx = |x: i32, y: i32| (y * SCREEN_WIDTH + x) as usize;
        seen[idx(5, 5)] = true;

        while let Some((x, y)) = stack.pop() {
            for (dx, dy) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= SCREEN_WIDTH || ny >= SCREEN_HEIGHT {
                    continue;
                }
                if seen[idx(nx, ny)] || map.is_blocked(nx, ny) {
                    continue;
                }
                seen[idx(nx, ny)] = true;
                stack.push((nx, ny));
            }
        }

        for (x, y, what) in [
            (68, 11, "harbor_brute / boss room"),
            (30, 31, "smuggler / south cistern"),
            (52, 8, "sewer_rat / east drain"),
        ] {
            assert!(
                seen[idx(x, y)],
                "{what} at ({x},{y}) is walled off from the entrance"
            );
        }
    }
}
