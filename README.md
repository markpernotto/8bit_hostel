# Hostel

A turn-based, party-based RPG set around 100 AD.

Originally designed in 1999–2003 by **Mark Pernotto**, **Mike Schwalke**, and **James** — three friends who never quite got around to finishing it. Revived in 2026, partly to finish what we started, partly in memory of Mike (passed ~2008).

> 2026-05 — James is being invited back into the project. If you're him: welcome home. Start with the [Design corpus](#the-design-corpus) and [For new contributors](#for-new-contributors) sections below.

## Status

**Phase 33 — Dungeons, and a life to spend in them.** Hostel renders with Mike Schwalke's hand-drawn 16×16 pixel art, extracted from Tile Studio project files (`.tsp`) recovered in May 2026. The atlas in `assets/tiles.png` holds **57 entries curated from a 305-tile extraction** — 54 keys, one of which is packed as four quadrants for the game's only 2x2 sprite.

There are now **four dungeons**: the Wolf Den and the Crypts under Vicus, the Tumulus out in the southern fields, and the Undercliff at the foot of the cliff. The first three are 180×112 and scroll; the last is unmarked and not scaled to you. A character's max health rises for thirty seasons and then declines, while magic never does.

The original 1999–2003 design called for a tile-based game from the start (`5-23.rtf` lays out a 3000-tile budget at 16×16). The 2026 revival kept ASCII as a substrate through Phase 9.

### What's playable now

You wake at the western edge of **Vicus**, a small Roman hamlet rendered in Mike's tile art. A road runs east-west through town with a well in the middle and a stairway down at the east end. Three labeled buildings line the road: **INN**, **ARMORER**, **WEAPONER**.

You can:

- **Walk around Vicus** — grass, road, trees, well, stone walls, doors all painted with Mike's tiles. Buildings have yellow rooftop signs labeling them.
- Step through doors to enter and leave buildings.
- Bump into NPCs to talk: two peasants on the road (Aulus, Cornelia) and three shopkeepers inside their buildings (Quintus, Marcus, Lucius). Each NPC has a distinct face Mike drew.
- Pay **Quintus the innkeeper** 2 sesterces to rest — restores HP **and MP** and saves your game.
- Buy mundane weapons from **Marcus** and mundane armor from **Lucius** (per Mike's design rule, merchants don't sell magic items).
- Press `i` to open your inventory and equip items into 6 slots (Head / L Hand / R Hand / Body / Back / Wrists).
- **Drink what you find.** Field salves, physician's draughts and Mithraic tinctures come off common dungeon monsters and are guaranteed from every boss — and the magical dead carry **flasks of clear water** and **consecrated lamp oil**, which give MP back. Without those, magic was a resource you spent on the way in and then did without, which quietly made every spell a once-per-expedition button. They're used straight from the inventory by number — so a long dungeon is survivable on what it gives you rather than only on what you carried in.
- Press `c` to cast a spell. Everyone starts with **Healing** — Mend (2 MP, +5 HP), Heal (6 MP, +15 HP), Restore (15 MP, full HP).
- **Twelve ranks, and a slow climb.** Each sphere is a twelve-rank ladder (`data/spheres.ron`), and you advance by doing more of what got you in — donations and honest haulage for Holy, quiet business for Shadow. Roughly a rank every couple of seasons, so it's an arc across a run rather than a purchase. **Holy** climbs through armour, conviction and nerve to something miraculous; **Shadow** through Softfoot → Ghostfoot → Unseen (things notice you later and later) and Connected → Spoken For → Spider (better terms from people who keep no books). Upgradable abilities *deepen* rather than stack — rank 6's Ghostfoot replaces rank 2's Softfoot, it doesn't sit beside it. Rank 12 on **either** ladder is the **Ambivalent Disguise**: at the far end of either road you learn to pass as the other, and the scholars are still arguing which pole that is.
- **Learn a second sphere — but only one.** The gods pair Righteous against Sinister, so the spheres do too. Carry yourself openly and **Father Tiberius** will teach you **Holy** (*Sunlance*, *Pyre*). Keep your accounts where nobody can read them and the **women on the road** will teach you **Shadow** (*Withering*, *Unmaking*) — longer reach, less of it seen coming. Learning either bars the other permanently. Both strike at range and ignore armour, which makes magic something a sword can't do rather than a costlier sword. Neither is offered to the unsworn: *"The god is not a shop and I am not a clerk."*
- Descend into the **Wolf Den** (east end of the road) — 180×112 and scrolling, with three ranks of chambers threaded by single-tile tunnels, two dead-end dens nothing sends you into, and the lair at the far east end. Eighteen wolves, eight dire wolves holding the middle chambers, and the **wolf matriarch** at the back: pale where her pack is brown, so you can tell her apart at a glance.
- Or descend into the **Crypts of Vicus** (north of the western gate, near the start) — the same size, six chambers along the top rank and three more below, with two sealed cells off the tunnels. Skeletons, zombies and grave slimes through the middle, **barrow wights** in the deep rooms, and **Vespera the Pale** at the bottom of the last one. Drops include rare components AND **Cornelia's signet ring** — a clue pointing at the town's hidden necromancer.
- Bring the signet to **Cornelia** in town and confront her. She reveals her true form and attacks. Defeat her for ~150g, an equipment drop, a rare component, and her **Grimoire** (worth 200g at Drusus). The Crypts arc closes.
- **Loot magic items** from monster drops, rarities Mundane (white) / Uncommon (blue) / Rare (yellow) / Very Rare (gold). Items have prefix and/or suffix affixes — "Cruel Bronze axe of the Wolf".
- **Loot material components** — wolves drop common ones (Wolf fang, Brimstone), dire wolves drop rare ones (Cut Ruby, Moonstone, Rune of Strength, etc.).
- Bring components to **Sextus the Magicsmith** in the Weaponer's shop. Five recipes turn pairs of components into named uniques — Solar Blade, Wolf-bound Cuirass, Stormwarden Helm, Soulstone Cloak, Bracers of the Eagle.
- Buy a drink for **Rumgagger** in the Inn (3 sesterces). He'll tell you a tale pointing at a specific spot in town. **40% real** — walk there to find a reward. **40% lies** — walk there to find nothing. **20% ambush** — walk there to find **Rax the Hollow-Eyed** and her two pack-mates waiting for you. Mike's "wild goose chase" with teeth.
- Sell unwanted loot to **Drusus the Trader** in the Inn at 50% of fair value. Rare and Very Rare items pay genuinely more cash (1.5× / 2.5× / 4.0× multipliers by tier).
- The status bar shows the **date** — `Day N, Spring 100 AD` — and increments visibly on each inn rest. (7 days per season; 28 per year.)
- **You age.** Max health climbs for thirty seasons and then starts going the other way; magic never diminishes. An old character is frail and terrifying at the same time. The two spheres bend the curve differently rather than one simply being better at not dying: **Holy** holds the line longer, a season of prime per rank; **Shadow** loses less when it finally goes. Health never drops below a third of its peak.
- **A night refills the corridors, but not the chambers.** Leave a dungeon and walk straight back in and nothing has changed — what you killed an hour ago is still dead. **Sleep**, though, and the rank and file are back: no dungeon is ever a corridor you have already cleared. Anything **named or holding a chamber stays dead for good**, however many nights pass, so the fight you walked all that way for is not one you have to have twice. (The refill rate is a single constant, `State::REPOPULATE_PCT` — with four dungeons and about fifteen minutes of content, whether these places are too easy or too hard is still an open question, and that is the dial for it.) Town ambushes (Rax + her wolves) stay one-shot.
- **Seasonal events** roll on each season change (10% chance each, 50% none): **Theft** (gold stolen on rest), **Plague** (shopkeepers refuse trade), **Bountiful Harvest** (Drusus pays 75%), **Travelling Merchant** (Marcellus from Ostia appears with rare wares), **Wolves Migrate** (wolves loose in town until killed or season turns). Active event shown as `[tag]` in the status bar.
- **Leave Vicus through the east gate** onto a **scrolling overworld** — the camera follows you across a road that runs to the coast. The screen scrolls; towns don't (they fit one screen).
- **Take the south road to the cliff.** A crossroads in the fields east of Vicus turns south, and the road runs two full screens through open grass before the ground simply ends. Below it is **Augusta** — the capital, roofs past counting, a river with bridges, a castle on the rock above. There is no way down. There is a burial mound out in those fields, too, if you leave the road to look.
- **The Tumulus** — a burial mound out in the southern fields, off the road to the cliff. Nothing sends you there; you find it by leaving the road. Twenty chambers on three descending ranks, with two loops that leave a rank and rejoin it further along and two cells that only open off a tunnel. A **barrow wight** holds the hall at the east end of the top rank, reachable within a few minutes of walking in and not survivable for a while after that; the **barrow lord** is at the bottom of the map behind the deepest tunnels.
- **The Undercliff** — a crack in the rock at the foot of the cliff, wide as a door, with no rubble at its mouth. It gives you one warning, the first time you step on it, and after that it is just a hole in a cliff. **Nothing in it is scaled to you**: every chamber holds something that would be a boss anywhere else, and at the far end is the **undercroft** — the only thing in the game drawn twice the size of everything else, so you can see what you have walked into from across the hall and still have time to leave.
- **Walk west out of Vicus into the old forest.** The road doesn't stop at a wall — it carries on into **The Western Wood**, trackless and larger than the screen, with no destination in it. What stops you is that something notices. Linger, or push into the deep wood, and you get two warnings — the birds stop; something heavy shifts its weight nearby — and then a **great bear** comes out of the thicket without hurrying. There is exactly one of her, she does not respawn, and she is the most dangerous thing in the game by a distance. She follows you the whole way out; the only place she eases off is the last stretch before the treeline, and only if you are walking east, and only while the shovel is still in there to be fetched. Even then she does not leave — she stops, and stands, and watches you go, and walking back in starts it again. Hit her once and none of that applies ever again. It's a boundary made of threat instead of geometry.
- The wood is also where the **migrating wolves** come down from.
- **The road is a trade route.** Goods are worth half again as much where they're scarce: cargo off the ships is ordinary on Ostia's dock and dear two days inland, and everything you prise out of the Crypts or the Wolf Den is the reverse. Shop and pawn screens mark which prices are regional, so it's something you can read rather than infer. The margins are cut so hauling **loses** money at Drusus's 50% and **pays** at Aemilia's 80% — building the granary is what opens the route. **Helvia the herbalist** now buys at the Ostia end, so it runs both ways: a Rune of Strength fetches 17g dumped at Drusus where it dropped, or 31g carried east.
- **Somebody's shovel** is lying somewhere, and where changes every run. Two of the seven sites are glades in the Western Wood, inside the bear's tolerance if you don't dawdle; the other five are out in the open fields west of the frontier wall, off the road but close enough to it that a traveller who looks around on the way to Ostia will spot it. Nothing points at it either way — no marker, no NPC, no quest arrow. A run that hands it to you on the road east is a lucky run, and you have no way of knowing which kind of run you're in until you find it.
- **The south-west corner of Vicus has soft ground**, well behind the Weaponer and out of sight of the road. With the shovel you can dig — **one day's work a day**, so the hole runs on the same calendar as everything else. Three days in you're under the wall, and the roof doesn't give: it's stone, too thick to be a wall, and there's something up there nobody in Vicus has ever mentioned. Meanwhile the spoil piles beside the entrance until it stops the work, and you need somebody with a cart who won't ask. **Titus** will, at night, for 35g a load — and tells you he's had a cart on that road eleven years and knows exactly what a heap of fresh spoil means, and has not said so out loud. (If you never go wandering, **Cassia** starts repeating a dock rumour about the south side once you've moved enough cargo quietly.) The arc continues — see [design/TUNNEL_ARC.md](design/TUNNEL_ARC.md).
- **The town grows.** Fill three of Titus's commissions and a crew comes up from Ostia to raise a **horreum** — a granary — on the empty lot south of the road. It's a real building that wasn't there before, with a **HORREUM** plaque and **Aemilia the horrearia** inside, who buys anything at 80% against Drusus's 50% because she has somewhere to put it and he has a corner of an inn. The change is permanent and survives reloading.
- **Titus the carter** waits by the **EAST GATE**, cargo stuck, and will tell you there's a port two days east. Open the gate and he can work again — after which he's the man who knows **what Vicus wants**. There's always an ask: some import with proper call inland and no way to get it overland. Bring one back off the Ostia dock and he pays well over the shelf price, because what he's paying for is the walk, the season's wait, and the bear. Fill it and the next ask is waiting.
- **Travel to Ostia, a Roman port town.** The road is watched by the **Gate Sentry**, and Ostia's own landward gate is shut to you until Vicus is done with its wolves — there is no wall out in the fields, so you can walk around the sentry and find the town gate barred anyway. Three to five nights in (rolled at new game, weighted toward four), wolves come out of the western wood and into Vicus. Drive them off and the gate opens. Resting at Quintus's inn is how nights pass — he'll tell you so.
- **Ostia** is the biggest place in the game — 110×66, so unlike Vicus it scrolls. It **stands on the coast on the overworld map**: the road east ends at the town's landward gate, with the walls between you and the water and the sea visible past them. You arrive **by land from the west**; inside, the **sea is east**, past the town, with a quay and three jetties out over the water. Seven buildings, all signed, all with somebody behind the door, and nobody working alone in an empty room:
  - **Father Tiberius** at the temple of Mithras will bless you for 4 sesterces — full HP *and* MP, and unlike an inn rest it **doesn't advance the calendar**. A mid-expedition top-up. The temple stays open during **Plague**, when the shops are barred.
  - **Galenus the Portmaster** stocks his standing wares plus **whatever this season's ship actually brought in**. The manifest rotates: **Tarraco** sends Hispanic steel and silver, **Massilia** amber and Gaulish mail, **Carthago** ivory and Numidian hides, **Alexandria** glass and a scribe's rod. You meet the wider world as names on a manifest and goods on a shelf long before there's any road to it.
  - Some runs come in dirty. When they do there's **a man by the crates** on the dock selling what never cleared inspection — and he only deals with someone who already moves off the books. Buying from him costs standing; the same goods through the front door cost nothing but coin. The item isn't dirty, the transaction is.
  - **Rufio the port weaponer** and **Bassa the port armorer** sell what a frontier village structurally cannot stock — a harpe at 11 attack, lorica segmentata at 9 defence — priced so that reaching them is a trade-route problem rather than a shopping trip.
  - **Nikias the magicsmith** takes port components and makes the only six things in the game that beat what Rufio and Bassa sell.
  - **The Anchor**, an inn. Before it existed the only bed in the game was in Vicus, so every night at the port cost a two-day round trip.
  - **Helvia the herbalist** keeps a shop of alarming jars, and buys at 60%.
  - **Priscus the pilot** in the harbour office has taken ships over that bar for forty years and will tell you what's out there. **Gaia of the quay** gave up waiting on a ship and buys what walks in instead, at 65% — the best rate in the game outside Vicus's granary, and somewhere to empty a pack without walking two days back to Drusus. Press `a` and she takes every component at once.
  - **Cassia the dockhand** tells you what came in this season, every season. Her overdue Tarraco galley does eventually make harbour — short by a third, with a captain drinking like a man who has decided not to think about it.
- **Righteous vs. Sinister.** Sinister isn't necessarily evil, just secret — that framing is the whole design. Not a morality meter — it tracks whether you move in the open, under temple and magistrate, or in the parts of the world that keep no records. Take the sect's mark on the road, or a horn from women the temple doesn't license, and you drift toward the hidden. Keep a roadside shrine's fire lit, or give at Ostia's temple, and you drift back. Your standing shows on the inventory screen (`i`), and crossing a band tells you. **Father Tiberius** and the **Gate Sentry** both notice — neither of them bars you, because a system that locks content behind a playstyle punishes the choice it invited.
- **The road has people on it — but you have to find them.** Walking to Ostia you'll catch **woodsmoke on the wind**, and which side of the road it's on. That's all. The fire is too far off the track to see; finding it means leaving the road and searching the scrub. Get close and you'll spot it — a fire burning low, shapes around it you can't make out. Then it's your call whether to close. **Walk on and it's gone** — burned out, moved on, never there. Who's at one: A pilgrim walking to see the sea. A drover with a dozen goats and no gate to sell them through. **Brigands** who kick dirt over the flames when they see you. A **wrecked cart**, no bodies, still worth searching. Two women tending a fire that burns the wrong colour. A man in undyed wool who wants to tell you about the Twelve. The set is re-laid every season, so the road is never the same walk twice.
- **Descend into the Cloaca**, Ostia's sewer, through the grating on the spur street west of the dock. **Sewer rats** in the main drain, **smugglers** holed up in the south cistern (the first humanoid enemies in the game, and a reliable mid-tier equipment source), and a **harbor brute** in the flooded east chamber guarding 40-70g plus components.
- Die. The world continues; your save endures. Run the game again to reload from your last rest.

Combat is bump-to-attack, turn-based. Damage is `atk² / (atk + def)`, floored at 1 — armour always helps, never makes you immune, and heavier hits carry further through it than light ones. Casting a spell takes a turn just like moving — monsters get to act after. MP refills at the inn and at Ostia's temple, and nowhere else; manage it.

Healing is the proof-of-concept for the magic system architecture. The other 11 spheres in Mike's original design (Psychotropic, Elemental, Divination, Transportation, Mental, Holy, Disease, plus four to be designed) plug into the same Spell/SpellEffect machinery — they're mostly content from here.

## The design corpus

Hostel has an unusually rich design archive for an unfinished hobby project, all preserved in [`design/`](design/):

### Mike's letters (1999–2003)

Mike Schwalke was the creative lead. His correspondence introduced the design pillars that still shape the game:

- [`design/5-23.rtf`](design/5-23.rtf) — **"TILES TILES TILES"** letter. The 3000-tile budget, 16×16 cells, 8-tiles-per-character spec, the 6-slot equipment system, the FF/DofE town-and-interior approach.
- [`design/6-09.rtf`](design/6-09.rtf) — Cultural variety (Roman/Aztec/Egyptian/Dwarf towns), seasonal events, the **palette-swap-for-uniques** trick that powers Rax and Cornelia's villain form today.
- [`design/6-16.rtf`](design/6-16.rtf) — Material-component crafting (Sextus the Magicsmith).
- [`design/6-22.rtf`](design/6-22.rtf) — Wild animal behavior.
- [`design/7-15.rtf`](design/7-15.rtf) — Kingdom/Colonization-lite vision; medieval profession lists.

### Mark's letters (June 2003)

- [`design/pernotto-the618.rtf`](design/pernotto-the618.rtf), [`design/pernotto-the620.rtf`](design/pernotto-the620.rtf) — Mark's responses to Mike and James. Includes the prototype Java tile editor design (superseded by our Rust pipeline) and reference-game studies of FF1-3 and Diablo II.

### The trove (surfaced May 2026)

Decades-old material recovered from an old hard drive, in [`design/added_trove/`](design/added_trove/):

- [`design/added_trove/Weapons.java.txt`](design/added_trove/Weapons.java.txt) — Mark's 2003 weapon-affix prototype. Affix vocabulary: *Magnanamous, Tristan's, Toothbrush, Bong*. Inside-joke history; kept for the record.
- [`design/added_trove/terrain types.rtf`](design/added_trove/terrain%20types.rtf) — Mike's terrain inventory.
- [`design/added_trove/tiles/`](design/added_trove/tiles/) — **Mike's actual hand-drawn pixel art**: 305 tiles across two Tile Studio project files (`schwalke.tsp`, `newchars.tsp`), plus 12 individually-exported BMPs.

### Distilled vision

- [`design/MIKE_TILE_VISION.md`](design/MIKE_TILE_VISION.md) — A consolidated visual-design reference compiled from the RTFs. The single best read for understanding the artistic intent without re-reading the whole corpus.

## Graphics pipeline

Phase 10 wired up a small, self-contained system for turning Mike's old Tile Studio projects into in-game sprites.

### Layout

```
data/tile_curation.ron    Source of truth: which sprite-key maps to which source tile
                          (e.g. "player" -> "schwalke.tsp/tbr00_yoko_tile033")
data/sprites.ron          Auto-generated: maps sprite-key -> atlas index (engine uses this)
assets/tiles.png          Auto-generated: the packed 16-column atlas, 16x16 cells
assets/terminal8x8.png    bracket-lib's stock 8x8 CP437 font, for UI text overlays
tools/tsp-extract/        Rust tool: parses Tile Studio .tsp binary files into per-tile PNGs
tools/atlas-pack/         Rust tool: packs curated PNGs into the atlas + emits sprites.ron
```

### How a tile gets from Mike's hard drive into the game

1. **Extract** — `cd tools/tsp-extract && cargo run --release -- ../../design/added_trove/tiles/schwalke.tsp ./extracted/schwalke` — parses the Tile Studio binary, emits one PNG per tile (and the full strip), with the magenta transparency convention converted to proper alpha. We did this once; the extracted PNGs are gitignored (regenerable from the `.tsp` sources).
2. **Curate** — `tools/tsp-extract/contact-sheet.sh` generates an HTML viewer of all extracted tiles. You scroll, find a tile you want to use, label it with a game-side sprite key (e.g. `player`, `npc_quintus`, `wolf`, `grass`). Labels persist in browser localStorage; **Export RON** writes out the mapping.
3. **Add to curation** — paste the export into `data/tile_curation.ron`.
4. **Pack** — `cd tools/atlas-pack && cargo run --release` reads the curation file, loads each referenced PNG, stitches them into `assets/tiles.png` in a 16-column grid, and writes `data/sprites.ron` (the engine-side `key → atlas_index` lookup).
5. **Engine resolves at runtime** — entities in `data/monsters.ron` and `data/npcs.ron` carry a `sprite: "key"` field; terrain in `src/map.rs` returns sprite keys from `appearance()`. At spawn/render, `src/render.rs` resolves keys → atlas indices.

To **add new art** — drop a 16×16 PNG into the curation directory, add a line to `data/tile_curation.ron`, re-run `atlas-pack`, run the game. The whole loop is ~30 seconds.

### Sprite-key namespace

Lowercase, snake_case. Conventions in use:

- Player + NPCs: `player`, `npc_quintus`, `npc_cornelia`, `npc_priest`, …
- Monsters: matches the `key:` field in `data/monsters.ron` — `wolf`, `dire_wolf`, `skeleton`, `zombie`, `vespera`, `cornelia_villain`, `rax`.
- Terrain: matches the `TileType` variants — `grass`, `street`, `wall`, `door_closed`, `tree_bushy`, `well`, `stairs_down`, etc.
- Variants: `floor_inn`, `floor_armorer`, `floor_crypt`, `wall_brick`, `tree_evergreen`, `tree_flowering`, `tree_spooky`.

Many keys remain *labeled but not yet game-wired* — Mike drew more than we currently consume. They're sitting in the atlas waiting for content that uses them (a future priest NPC, future shop-floor variants, etc.).

## Roadmap

### Done

- [x] Phase 0 — Walking `@` in a walled room
- [x] Phase 1.0 — Roman hamlet with buildings
- [x] Phase 1.1 — Door triggers + interior maps
- [x] Phase 1.2 — NPCs and dialogue
- [x] Phase 1.3 — Inn (rest, gold, save game)
- [x] Phase 1.4 — Inventory + shops (weaponer, armorer)
- [x] Phase 2 — Turn-based combat + first dungeon
- [x] Phase 3 — Random magic items (Diablo-II-style prefix/suffix)
- [x] Phase 4 — First magic sphere (Healing) end-to-end
- [x] Phase 5 — Magicsmith + material components (Mike's [6-16.rtf](design/6-16.rtf))
- [x] Phase 5.5 — Rumgagger (two-step: hear the tale, walk to the spot to discover truth or nothing)
- [x] Phase 5.6 — Unique monsters as Rumgagger ambushes (Rax the Hollow-Eyed + minions)
- [x] Phase 6 — Crypts of Vicus (urban dungeon, undead, Vespera the Pale)
- [x] Phase 6.1 — Necromancer plot (Vespera's clue points at Cornelia; expose and destroy her)
- [x] Phase 7 — Drusus the Trader (sell loot) + calendar (Mike's [5-23.rtf](design/5-23.rtf), [6-09.rtf](design/6-09.rtf))
- [x] Phase 8 — Seasonal events (Theft, Plague, Harvest, Merchant, Wolves Migrate)
- [x] Phase 9a — Codebase refactor: split main.rs into focused modules
- [x] Phase 9b — Data-driven monster extraction (`data/monsters.ron`)
- [x] Phase 9b.1 — NPCs as data (`data/npcs.ron`)
- [x] Phase 9b.2 — Items keyed (`data/items.ron`); affixes (`data/affixes.ron`); tales (`data/tales.ron`); monsters/npcs reference items by key
- [x] Phase 10 — Visual tiles. `bracket-lib` swapped to dual-console tile mode; sprite registry; `tools/tsp-extract` + `tools/atlas-pack`; ~40 of Mike's tiles wired in; building rooftop labels
- [x] Phase 11 — Overworld + Ostia. Scrolling camera (renders a window into maps larger than the screen); a 160×100 overworld road between Vicus and Ostia; **Ostia**, a port town with a church (Father Tiberius) and a portmaster trader; a quest-gated frontier wall — the first season change deterministically brings migrating wolves, and clearing them opens the road to Ostia. F12 atlas viewer + atlas-pack auto-discovery of `assets/handmade/` tiles.
- [x] Phase 12 — Ostia built out. `NpcInteraction::Temple` (Father Tiberius's blessing: full HP+MP, no calendar advance, survives Plague); **Helvia the herbalist** fills the west stub building; **Cassia the dockhand** seeds the Tarraco hook for a future port town; **the Cloaca**, a one-floor sewer dungeon under Ostia with `sewer_rat` / `smuggler` / `harbor_brute`. First content ported back from the abandoned C++ branch. Adds a test layer over map geometry — spawn walkability, exit round-trips, and a flood-fill connectivity check — so a new city can't ship with an NPC inside a wall or a boss room walled off.
- [x] Phase 12.1 — Getting to Ostia. Fixed a circular dependency that made the port effectively undiscoverable: **Marcellus** was the only NPC who said the word "Ostia", and he only arrives on the `TravellingMerchant` event, which couldn't fire until the gate was already open. Adds **Titus the carter** stranded at the gate, an **EAST GATE - OSTIA** sign, a Gate Sentry who names the actual task, and a Quintus line telling you nights are how seasons turn. The first task now fires on a rolled night **3-5** instead of after a full 7-day season — decoupled from the season boundary so the date display stays honest. Vicus gains a **western treeline** and the migrating wolves now come out of it instead of appearing mid-street. Map tests extended to Vicus with a flood-fill that proves the treeline walled nothing off.
- [x] Phase 33 — **The Undercliff**, and a boss twice the size of everything else. A fissure at the foot of the cliff below Augusta, off to one side of the lookout. Nothing marks it and nothing mentions it, and nothing in it is scaled to the player — every chamber holds something that would be a boss elsewhere, and the **undercroft** is at the far end. It gives exactly one warning, the first time you step on it, and then it is just a hole in a cliff: the game will let you walk into something that kills you, but it won't do it behind your back. The undercroft is the first thing in the game **drawn larger than one tile** — `tools/atlas-pack` now doubles any sprite whose curation key begins `huge_` and slices it into four quadrants, and the render pass draws those as a 2x2 block, so you can see what you've walked into from across the hall. (It still stands on one tile; the bulk is visual.) The bear remains the hardest thing you can meet *above ground*, which the balance test now says explicitly.
- [x] Phase 33.1 — A grey floor. The lighter tile fixed the visibility but was a blue-lavender weave that was worse to look at than the dark speckle it replaced. Every near-neutral tile in Mike's trove measures a standard deviation over 100 — they're high-contrast black-and-white patterns, not stone — so the floor is now his one flat tile, tinted plain grey. The colour is the floor; nothing competes with what's standing on it.
- [x] Phase 32 — The Crypts were unfinishable, and two of the reasons were bugs. **Resting brought every dungeon monster back to full health.** That was survivable when the Crypts held eight things; at thirty-one it meant the only full heal in the game undid all the progress you had made toward needing it. What replaced it is not "nothing comes back": rank and file **fill in behind you**, about a third of the cleared ones by morning, so a dungeon can never be stripped bare and strolled through — while anything **named or holding a chamber stays dead for good**, because that is the progress a dungeon exists to give you. A cleared Crypts settles at roughly nine wanderers and no wights. **The inventory only ever showed nine items**, and the number keys addressed the raw index — so item ten onward was invisible *and* unusable, and a player carrying a dozen crafting components had a healing draught in their pack the game would not let them drink. It pages now (`[` and `]`). And common dungeon monsters drop **field salves**, so a long dungeon is survivable on what it gives you rather than only on what you carried in.
- [x] Phase 32.1 — **A life, not a ladder.** Max health now climbs for thirty seasons and then starts going the other way; magic never diminishes, so an old character is frail and terrifying at once. The two spheres bend the curve differently, because making one of them simply better at not dying would break the pairing the rest of the game enforces: **Holy** holds the line longer (a season of prime per rank), **Shadow** loses less when it finally goes. Health never falls below a third of its peak — old is not the same as unplayable. Permanent grants from sphere ranks and roadside offers are tracked separately so the curve can't overwrite what you earned.
- [x] Phase 31 — Dungeons you can see, and dungeons worth walking into. Only the Tumulus had been enlarged; the **Wolf Den** and the **Crypts** — the two you can actually reach from Vicus — were still 80x50 with three rooms each. Both are now **180x112, five times their old footprint and scrolling**: the den has three ranks of chambers, two dead-end dens off the tunnels, and a new **wolf matriarch** in the lair at the east end (pale where her pack is brown, so she reads apart by brightness rather than hue); the Crypts run six chambers along the top and three ranks below, with wights in the deep rooms and Vespera at the bottom. Both are generated and flood-filled before they ship, and the Rust-to-data migration oracle has been retired in favour of that check — the builders it compared against are no longer the answer for anything that has since been redesigned. **The floor is genuinely lighter now.** The previous attempt only changed the tint, which achieved nothing: a tint *multiplies*, so no floor can be brighter than its source art — and bracket-lib's `DARKGRAY` turns out to be (169,169,169), brighter than the value that replaced it. The real cause was the tile: 67 mean luminance with **31% of its pixels transparent**, so a third of every floor cell rendered as pure black. Swapped for a fully-opaque tile at 146 and tinted near-white.
- [x] Phase 30 — One bear. The wood used to spawn a fresh bear every time the pressure clock came round, so walking west meant fighting four or five in a row and each one only had to be survivable — the opposite of a boundary. Now there is exactly one, she never respawns, and she is out of scale with everything else alive (120 hp against the barrow lord's 70, enforced by a test). The concession that lets her be escaped is deliberately narrow: **east, nearly out, unprovoked, and only while the shovel is still in the wood** — the mercy exists so that one errand is survivable, and when there's nothing in there to fetch she is simply the edge of the map with teeth. And she doesn't vanish when she relents; she stops, stands where she stopped, and walking back inside her line wakes her (`Dormant`, skipped by the monster turn). Her kill now pays in forge material rather than a purse she'd never carry.
- [x] Phase 29 — The port makes geographic sense, and the barrow is five times bigger. **Ostia was rebuilt**: you now arrive **by land from the west** through the town's own landward gate, with the **sea to the east** past the town and the quay and its three jetties running along that edge. The previous layout walked you in across the water from the south — arriving at a seaport by crossing the sea to reach it. The town has a proper wall around its landward side (the water closes the east; you don't wall off your own docks), and **every building door now opens into an interior** exactly as Vicus's do — the two towns were handling "walk up to a shop" in two different ways. The overworld wall is gone entirely: two attempts at one both read as brickwork standing in a field, so the season's task is enforced at Ostia's own gate and the sentry just stands on the road. Vicus's "EAST GATE" sign is gone too.
- [x] Phase 29.1 — **The Tumulus, five-fold.** 180x112, the first dungeon that scrolls: twenty chambers on three descending ranks, threaded with single-tile tunnels rather than corridors, two loops that leave a rank and rejoin it further along, and two cells that only open off a tunnel. Layout is generated and flood-filled before it ships — a test walks every floor tile from the stairs, because an orphaned chamber at this size is invisible until somebody spends twenty minutes hunting for a way in that doesn't exist. Two bosses: the **barrow wight** holds the hall at the east end of the top rank (reachable early, not survivable early), and the **barrow lord** is at the bottom of the map behind the deepest tunnels. Three new monsters from Mike's art, picked for silhouette rather than colour — a sheet-white ghost, a crowned figure in black, a low green mass.
- [x] Phase 29.2 — Consumables, and floors you can see. **Healing items** are the first thing in the game that is neither equipment nor a component: used from the inventory by number, then gone. Every boss guarantees one, so a hard fight leaves you able to take the next — before this a dungeon was a one-way trip whose only healing was the walk back to a bed. Dungeon floors were tinted `DARKGRAY`, which multiplied Mike's already-dim floor tiles down until a skeleton standing on one was genuinely hard to pick out; they're lit now.
- [x] Phase 28 — Ostia becomes a port, and the frontier stops being a fence. Ostia grew from 80x50 to **110x66** — bigger than Vicus, and the first town that scrolls. Two streets: the upper one carries the temple and the trades that need fire, the main one carries the money and runs down to the water. **Seven buildings and ten people**, none of them alone in an empty room: a port weaponer and a port armorer selling gear a frontier village structurally cannot stock, **Nikias the magicsmith** whose recipes are the only things that beat them, **an inn** (before this the only bed in the game was in Vicus, so every night at the port cost a two-day round trip), the portmaster and his clerk, and the herbalist. Every door is labelled — Ostia had no plaques at all. The frontier wall no longer runs the full height of the map; it's a short fortified stretch near the port, so you can walk around it, and the first season's task is enforced at Ostia's own **harbour gate** instead. The forge invariant is now per-slot rather than per-recipe, so a village smith and a port smith can both exist without Sextus having to out-craft goods off a ship.
- [x] Phase 28.1 — Ambushes pay. Brigands dropped a purse and somebody's old club, so a fight was worth less than the cold camp beside it. Their **takings are now on the ground at the camp** — in the middle of the fight, so taking them is a decision you make while being hit — and their own kit was pitched up from starter-tier. The south road's camps were thinned out: it was seeded at the same density as the road half its length, which made it a continuous line of fires rather than a road with people on it.
- [x] Phase 28.2 — **Escape asks first.** It used to end the run instantly from anywhere, including inside a dialogue box, where it is the one key everybody expects to mean "close this". Escape now dismisses dialogue, and quitting goes through a confirmation. Fixed alongside it: `save_game` and `load_game` are no-ops under `cfg(test)`. Several State methods autosave as part of doing their job, and the tests covering them were writing a throwaway test character over the player's real save on every `cargo test`.
- [x] Phase 27 — The south road, the cliff, and Augusta. The overworld grew from 160x100 to 160x154: a second road leaves the Ostia road at a crossroads west of the frontier wall and runs **two full screens south** through open field to a cliff. Standing at its end you look down on **Augusta** — the capital, a river with bridges through it, a castle on a shoulder of the same rock — with no way down from anywhere you can see. That view is the tunnel arc's motivation: Titus can tell you a city exists, but only the cliff can show you one you can't reach. `TileType::Cliff` is the first impassable terrain that isn't a wall or a tree, drawn with the grey rock tile from Mike's art (his terrain doc lists Mountains: *impassible / gray rocks*). Roadside encounters seed along the new road in the same two tiers, roughly tripling how many are on the map, and `road_clearance` now measures from *both* roads — with a north-south road on the map, a fire eight rows off the east-west one could sit in plain view of someone walking south. The smoke's direction is reported on the dominant axis (east/west as well as north/south), and the smell reads differently depending on whether you're on a road or already out in the grass.
- [x] Phase 27.1 — **The Tumulus**, a barrow out in the southern fields. The first dungeon in the game whose entrance is in the world rather than inside Vicus — nothing sends you there, and you find it by leaving the road. Entrance chamber, a long thin passage that is also the way out, a middle room with a side cell, and a chamber at the end you should decide to enter. Uses the `dungeon_entrance` tile that had been curated and unused since Phase 10.
- [x] Phase 27.2 — The bear lets go. Once loose she chased at exactly the player's speed forever, so the map edge was the only escape — a wall with legs rather than an animal, and it punished the wandering the wood exists to encourage. Now backing away and *keeping* backing away wears her out: turns that end further from her build her disinterest, turns spent closing or dithering take it back, and once she disengages the pressure clock restarts from zero. Hitting her switches all of that off permanently.
- [x] Phase 26 — Where the shovel is, and who owns the bottom row. The shovel's site is now **rolled per run** from seven candidates — two shallow Western Wood glades and five spots out in the fields west of the wall, each within a dozen rows of the road so it passes under the player's eye on the way to Ostia rather than hiding in a 160x100 grid. Site and found-state are saved, which also fixes a real bug: the shovel is a world entity re-laid on every launch, so picking it up and reloading used to leave a second one on the ground. Old saves are migrated by checking the pack. Separately, the map console painted all 50 rows and so drew terrain underneath the status bar; the viewport is now 49 rows and the camera clamps to `map_h - VIEW_HEIGHT`, so screen-sized Vicus scrolls the one row it needs and nothing — dig site, spoil heaps — goes out of reach. Building plaques moved onto world coordinates to travel with that scroll.
- [x] Phase 25 — Slowing the tunnel down. Digging is now **one pace a day**, so the arc runs on the calendar rather than on keypresses — days pass at the inn, which puts the hole on the same clock as seasons, cargo and commissions. Beats are keyed to depth: at three paces you're under the wall and the roof is stone too thick to be a wall. The spoil is the real obstacle — three paces fills the corner and stops the work until **Titus** carts it off at night for 35g, each load buying three more paces. Full arc recorded in [design/TUNNEL_ARC.md](design/TUNNEL_ARC.md): the bunker, the attention it draws, digging *up*, the older tunnel with worn wheel ruts, the capital at the far end, and the princess running the other side of it.
- [x] Phase 24 — Twelve ranks. Both spheres become full twelve-rank ladders in `data/spheres.ron`. Devotion accrues from the acts that already move standing, so the alignment economy stays load-bearing all game instead of going inert at the 25 threshold — and only your own sphere's acts count. Grants cover spells, permanent stats, and two new mechanics: **Sneak** shrinks the radius at which hostiles notice you (10 → 4 at max), **Influence** improves terms from anyone whose books you're in. Both *set* rather than add, so a later rank upgrades the same ability instead of stacking a duplicate — pinned by a test, since that distinction is what makes a twelve-rank ladder interesting rather than twelve separate trinkets. Rank 12 on both ladders is the Ambivalent Disguise. Pacing is tested too: 72 qualifying acts to reach the top, which is most of a long run.
- [x] Phase 23 — The shovel (arc opening). A tool hidden in the Western Wood with **nothing pointing at it** — placement chosen against the bear's pressure timer so the trip is survivable if you move, with a test asserting it stays inside her arrival threshold. Vicus's south-west corner has soft ground; digging opens a hole under the wall that comes up nowhere, and heaps spoil beside the entrance that accumulates with depth. Persistent world mutation on the granary pattern, so the hole survives a reload. Discovery has a safety net: after three contraband sales, Cassia passes on a dock rumour about the south side — a player who never wanders still finds the thread. This is the opening beat of a longer arc (nowhere to put the dirt, supplies Vicus doesn't sell, a bunker, and eventually digging *up*).
- [x] Phase 22 — Two doors to every sphere. Shadow was reachable only through the witches (10 weight of 112, under 9% of roadside fires) while Holy was seven cheap temple visits — one half of the paired axis was a shop transaction and the other a lottery. **Selling contraband to Drusus** is now the reliable Sinister path: he asks what you've got, not where it came from, pays a 60% premium over his usual rate and costs 5 standing a sale. Contraband is now identified against the fixed pool in `cargo.ron` rather than the season's manifest (goods don't become legitimate because the ship sailed), while *purchases* are judged by counterparty instead — the same pearl is above board from Galenus and off the books from the man by the crates. Also fixes something the audit turned up: **40% of roadside encounters were flavour-only.** The pilgrim and the drover, the two commonest fires on the road, are now offers that pull Righteous — share your food, or go into the ditch after the goat. Doing right costs you something where the secret offers all give you something, which is the moral texture of the axis. Flavour-only encounters: 0%. Also caught a data bug in passing: `pearl_of_the_deep` sat in both Galenus's legitimate stock *and* the contraband pool, so buying one honestly and reselling it cost the player standing for a transaction nobody could object to — removed, with a test asserting nothing is ever both stocked openly and contraband.
- [x] Phase 21 — Mike's art, and colourblind-safe tints. Re-ran `tools/tsp-extract` across both `.tsp` projects and built a contact sheet of the result: **305 tiles extracted, ~42 ever curated.** A bear, a campfire, a hooded fence and a headscarfed woman were all sitting in Mike's art while the game rendered palette-swapped stand-ins for them. Now wired: `great_bear`, `campfire`, `brigand`, `npc_fence`, `npc_aemilia` — all through `data/tile_curation.ron` + `atlas-pack`, which is what that pipeline was built for. Also adds an accessibility invariant: **monsters sharing a sprite must differ in brightness, not hue**, since luminance survives every kind of colour blindness and hue does not. A brown wolf and a brown rat were the same animal to a colourblind player. Notably Mike's own palette-swap for Rax passes comfortably — he picked a pale tint rather than a different hue at the same value, which is exactly the instinct the test now enforces.
- [x] Phase 20 — The first sphere pair. The gods come in paired Righteous/Sinister aspects, twelve of each, so magic and alignment aren't two systems, they're one. **Holy** and **Shadow** are the first pair, taught by Father Tiberius and the roadside witches respectively, each gated on standing at its end of the axis, and **learning either bars the other permanently** — a character who could learn both would collapse the pairing into a shopping list, so that exclusivity is pinned by a test from both directions. Adds `SpellEffect::Strike`, which reaches (Chebyshev, matching movement) and ignores armour, giving magic a role melee can't fill; casting with nothing in range refunds the MP rather than punishing a misread. Spells moved from a hardcoded function to `data/spells.ron`. Melee and spell kills now share one `award_loot`.
- [x] Phase 19 — Price arbitrage. Items carry an `Origin` (`Imported` / `Local` / `Neutral`) and fetch 150% of base where they're scarce, making the two towns genuinely different markets rather than two shops with the same stock. Deliberately tuned against the existing pawn rates so a haul loses ~30g at Drusus's 50% and clears ~24g at Aemilia's 80% — **town growth is what unlocks the trade route**, a numeric relationship pinned by a test so it can't drift apart. Helvia turns buyer at the port to give inland loot an outlet, so the route runs in both directions. Prices are marked in the shop and pawn UI, because arbitrage the player can't see isn't a mechanic. Tests also assert no buy-and-resell-on-the-spot turns a profit, which would collapse the whole thing into a money loop with no travel in it.
- [x] Phase 18 — Town growth. Vicus answers the player: three filled commissions and a crew from Ostia raises a **horreum** on a lot `build_town` deliberately leaves empty, complete with a rooftop plaque that only appears once the building does. Persistent world mutation on the `ostia_gate_open` pattern — a save flag, replayed by re-cutting the tiles on load, since maps are rebuilt fresh each launch. Its interior is the first content authored in the Phase 17 map DSL rather than migrated into it. **Aemilia the horrearia** buys at 80% against Drusus's 50%, so the building is a standing economic upgrade rather than a one-off cutscene. Tests cover the tile mutation, the door wiring at both ends, the keeper actually being inside, and survival across a save round-trip — which caught the replay silently not applying.
- [x] Phase 17 — Data-defined maps. Map geometry moved out of Rust and into [`data/maps.ron`](data/maps.ron) behind an eight-op DSL (`Fill`/`Rect`/`RectOutline`/`HLine`/`VLine`/`Set`/`Scatter`/`Path`) derived from what the hand-written builders actually did — they only ever used three `Map` methods plus loops. Adding a city is now one enum variant and a data entry instead of ~60 lines of Rust. Ostia, the Cloaca, the Wolf Den and the Crypts are migrated; a test asserts each data version is **byte-identical** to the builder it replaced, and those builders are kept `#[cfg(test)]` as that test's reference oracle. Vicus, the Overworld and the Western Wood generate terrain procedurally and stay in Rust. See "Adding a city" above.
- [x] Phase 16 — Combat curve + balance pass. The damage formula was `max(1, atk - def)`, which had a cliff in it: the highest attack in the game is 9 and defense across six slots reached 21, so past that threshold **every** attack dealt exactly 1 and bosses became formalities the moment a player finished kitting out. Replaced with `atk² / (atk + def)` — never zero, diminishing returns, and scaled against the attacker so heavy armour that shrugs off a wolf still gives ground to a bear. Chosen to agree with the old formula across the already-tuned early game (6 of 8 sampled matchups unchanged), so it only diverges where things were broken. The Phase 15 cargo imports were also mispriced badly enough to obsolete Sextus's entire forge — every crafted unique was beaten by something purchasable — so imports were retuned below the forge tier and the forge raised above them, with a test asserting forged uniques top their slot so it can't silently regress. Result: the great bear now kills an under-equipped player and costs a fully-forged one 40% of their health.
- [x] Phase 15.1 — The demand side. Cargo used to flow into Ostia and stop; you could buy imports but only to use yourself, so the road between the towns was still a corridor. **Titus** now carries a standing commission — Vicus wants some import, he pays ~1.7x shelf plus a margin, and filling it rolls the next ask immediately so the road never runs dry. Commissions draw from *every* port rather than the hull currently alongside, so sometimes the right ship is in and sometimes you wait a season or buy ahead — timing is what makes a supply chain feel like one. The ask persists until filled rather than expiring on a season turn, since an ask you can miss by being away punishes the one activity the system exists to reward. Honest haulage pulls **Righteous**, the exact counterweight to the fence, which makes both ends of the axis reachable through commerce alone. Titus's pre-gate "stuck at the gate" line survives intact — it's still the only thing in Vicus that names Ostia — with a test pinning both halves of his arc.
- [x] Phase 15 — Track B, the trade economy. A ship docks at Ostia each season from one of four ports (`data/cargo.ron`), rotating Galenus's stock and giving Cassia something new to say — which is what turns Ostia from a place you clear once into a place worth returning to. Ten new goods carry their ports' cultures (Mike's `6-09.rtf` variety arriving as exports before there's ever a road). ~40% of runs come in dirty, putting **a fence** on the dock who sells what never cleared inspection — gated on `is_notably_sinister`, so the alignment axis from Phase 14 is what unlocks him. Buying contraband costs standing; the same item bought legally doesn't, because the goods aren't dirty, the transaction is. Tests cover manifest reference integrity, that every port comes up and dirty runs actually occur, that the shelves rotate, and that the fence's gate holds.
- [x] Phase 14 — Righteous / Sinister. An alignment axis built on the idea that sinister isn't necessarily evil, just secret, rather than a good/evil bar — which is what makes it fit Track B's contraband directly: legal cargo through Galenus, secret cargo through a fence, one axis, no retrofit. New `EncounterOutcome::Offer` gives roadside encounters a real y/n decision with an `OfferEffect` payout, so the axis moves through play rather than bookkeeping. Three offers ship: the sect's mark (-20, +3 max HP), the witches' horn (-12, a moonstone), and a shrine keeper's fire (+15, -12g) so the road pulls both ways — pinned by a test, since a one-directional axis is just a counter. Standing renders on the inventory screen; Father Tiberius and the Gate Sentry both react without gating anything.
- [x] Phase 13.3 — Bear pacing. Blocked moves in the Western Wood now cost patience: the map is mostly trees, so a large share of keypresses never completed a move and the pressure timer effectively stalled — a player could wander a long time and never meet her. Thresholds retuned 12/24/36 → 8/16/26, with a test asserting she arrives inside a plausible wander rather than an endurance test.
- [x] Phase 13.2 — Naming the thing that killed you. Monsters gained a `MonsterName` component (they previously carried no identity past their stats), so the death screen names its killer instead of the hardcoded "The wolves drag your bones into the dark" it had shown since wolves were the only threat. Extracted `new_game_state()` out of `run()` so the game is constructible without a render context — everything above the data layer (spawn placement, the encounter state machine, the wood's pressure timer) was previously only reachable by launching the game and playing it. The bear now despawns when you leave her wood rather than staying parked, which also stops a second one spawning on a return trip.
- [x] Phase 13.1 — The Western Wood. Vicus's west road opens into a trackless 120x60 forest with no objective, bounded by a **great bear** on an escalating pressure timer (three times faster past `WILDS_DEEP_X`) that gives two warnings before she appears and forgets everything the moment you leave. Roadside fires now seed in **two tiers** — near the road where a traveller smells them in passing, and deep in the north/south expanse where only someone who goes wandering will ever find them. Tests: flood-fill traversability of the wood (which immediately caught the entrance sealed off from its own forest by two tiles), both-tier seeding coverage, and the invariant that no fire is ever visible from the road.
- [x] Phase 13 — The living road. Roadside **encounter sites** on a four-beat detection cycle: **smell** woodsmoke from the road (once per site, with which side it's on), **sight** the fire only after leaving the road to search, **approach** to resolve it, or **abandon** it and lose it for good. Fires are seeded 8-13 tiles off the road — past sighting range so they can never be spotted from the track, inside smelling range so they're always findable; a test pins that window against the detection radii so the two can't drift apart and silently break the mechanic. Six types in `data/encounters.ron` across three outcome shapes — `Talk` (pilgrim, drover, witches, a sect recruiter), `Ambush` (brigands, a new humanoid monster), `Loot` (a wrecked cart). Weighted seeding lays ~4 per journey across six bands of the road, never on the road itself, on an exit, or within 4 tiles of the frontier gate; re-laid on every season turn so travel stays worth repeating. Tests cover reference integrity, 200 randomised placement runs against all four siting rules, and the average fire count so the rules can't silently drift to an empty road.

### Candidates discussed (not committed)

These are topics from project conversations that haven't been scheduled or scoped. Listed for reference, not as a queue.

- Fill Ostia's remaining east-side space; more Vicus/Ostia NPCs using unused atlas sprites (`npc_child`, `npc_child_2`).
- Bespoke tiles for the Cloaca's `sewer_rat` / `smuggler` / `harbor_brute` (currently palette-swapped placeholders).
- **Data-driven maps.** NPCs, monsters, items and tales are all `.ron`; maps are still hand-written Rust in `map.rs` with a hardcoded `MapId` enum. Making maps data too is the unlock for "add a new city quickly" — see the note under Graphics pipeline.
- Disturbable rubbish/stumps with treasure-or-ambush rolls (Mike's idea from `terrain types.rtf`) — the roadside encounter system in Phase 13 is the same shape and could absorb it.
- A **Righteous/Sinister alignment** axis. The sect recruiter on the road is written to want it; right now the offer is flavor with nowhere to land.
- A real campfire tile — roadside fires currently borrow a tinted `well` sprite.
- Additional magic spheres beyond Healing.
- Forger progression for Sextus.
- More Rumgagger tales.
- Per-shop floor variants (`floor_inn`, `floor_armorer`, `floor_weaponer`, `floor_crypt` are in the atlas; need a `TileType::Floor` split to surface them).
- A bespoke `rax` tile (currently a `dire_wolf` palette-swap).
- Further towns beyond Ostia — Mike's `6-09.rtf` outlines cultural variety (Aztec/Egyptian/Dwarf), each its own tile theming.
- The longer-range design: 12-class system, 12-dimension cosmology, karma/avatar endgame, kingdom layer, story engine, sprite animation, equipment-visible-on-player.

## Adding a city

Map geometry is data. A new city is a `MapId` variant and an entry in
[`data/maps.ron`](data/maps.ron) — no Rust map code.

**1. Add the variant** in [`src/map.rs`](src/map.rs):

```rust
pub enum MapId {
    // ...
    Tarraco,
}
```

**2. Draw it** in `data/maps.ron`. Ops run in order and paint over each other,
so a door is punched through a wall drawn earlier:

```ron
Tarraco: (
    label: "Tarraco (port)",
    width: 80, height: 50,
    ops: [
        Fill(tile: Grass),
        RectOutline(x1: 0, y1: 0, x2: 79, y2: 49, tile: Wall),
        HLine(y: 25, x1: 1, x2: 78, tile: Street),
        RectOutline(x1: 30, y1: 8, x2: 46, y2: 18, tile: Wall),
        Rect(x1: 31, y1: 9, x2: 45, y2: 17, tile: Floor),
        Set(x: 38, y: 18, tile: Door),
        Scatter(points: [(6, 5), (70, 40)], tile: Tree),
    ],
    exits: [
        (at: (0, 25), to: Overworld, pos: (152, 50)),
    ],
),
```

The full op vocabulary is `Fill`, `Rect`, `RectOutline`, `HLine`, `VLine`,
`Set`, `Scatter`, `Path` (an L-shaped corridor). That's everything the eight
hand-written builders ever needed.

**3. Populate it** — NPCs in [`data/npcs.ron`](data/npcs.ron) with
`map: Tarraco`, monsters spawned in `lib.rs` next to the existing ones.

**4. Add its placements to the map tests** in `src/map.rs`. Ten lines, and it
rules out the mistake this codebase makes most: a coordinate that lands inside
a wall, or a region flood-fill can't reach. The Western Wood shipped sealed off
from its own entrance until that test caught it.

Maps that scroll (larger than 80x50) work the same way — set `width`/`height`
past the screen and the camera follows the player, clamped to the edges.

**Still in Rust:** Vicus, the Overworld and the Western Wood build their
terrain procedurally (a thinning treeline, a threaded forest) rather than
declaratively, so they stay as builders for now. The four maps that were pure
geometry — Ostia, the Cloaca, the Wolf Den and the Crypts — have moved, and a
test asserts the data versions are byte-identical to the builders they replaced.

## Build & Run

Once Rust is installed:

```sh
git clone <repo-url>
cd hostel
cargo run
```

First build takes a few minutes (dependencies compile). After that, `cargo run` rebuilds incrementally in seconds.

### Command-line options

Everything is a flag on `cargo run`, after a `--`. There are no in-game
settings menus; `--zoom` and `--scale` in particular *cannot* be toggled while
playing, because bracket-lib fixes the console dimensions when it builds the
window.

| Option | Default | What it does |
|---|---|---|
| `--new` | off | Deletes `~/.hostel-save.json` and starts a fresh character. The game autosaves and reloads on launch, so this is the only way to start again. |
| `--zoom 1\|2` | `1` | `2` draws a quarter as many tiles at twice the size, in the same window; the camera scrolls to cover the difference. **This is the one to use if things look small.** Only 1 and 2 exist — anything else silently falls back to 1. |
| `--scale 1..4` | `1` | Keeps the view and multiplies the *window* size instead. `--scale 2` is a 2560x1600 window, so it's only useful on a display at least that big — a window larger than the screen doesn't scroll, it just hangs off the edge. Values outside 1–4 are clamped. |

```sh
cargo run -- --new
cargo run -- --zoom 2
cargo run -- --zoom 2 --new
```

`--zoom` and `--scale` also read `HOSTEL_ZOOM` and `HOSTEL_SCALE` from the
environment, if a shell alias suits you better. Both take whole numbers only:
the art is 16x16 pixels, and any other factor lands sprite pixels on fractions
of screen pixels and the whole game goes soft.

Neither affects the text layer — it stays 80x50 and always fills the window, so
menus, dialogue boxes and the status bar look identical at any setting.

### Controls

| Key | Does |
|---|---|
| arrows, or `h` `j` `k` `l` | Move. Walking into something is how you talk to it, fight it, or open it. |
| `i` | Inventory. `1`–`9` equips or uses the item on that row; `[` and `]` turn the page. |
| `a` | At a buyer: sell **every crafting component** you're carrying at once. Leaves equipment, draughts and contraband alone. |
| `c` | Cast. `1`–`9` picks the spell. |
| `1`–`9` | In a shop, forge or pawnbroker: buy, craft or sell that line. |
| `m` | Mute or unmute. |
| `y` | Confirm — accepting a roadside offer, digging, quitting. Any other key declines. |
| `Esc` | Close whatever is open. From the map it asks whether to quit. |
| `F12` | Atlas viewer: every sprite in `assets/tiles.png` with its key. For contributors adding art. |

### Installing Rust

[rustup.rs](https://rustup.rs/) is the install method on every supported platform. Run their one-liner; it sets up `cargo`, `rustc`, and `rustup` in your PATH. You'll need Rust **1.95 or newer**.

After install, restart your terminal (or `source ~/.cargo/env`) before running `cargo`.

### Per-platform setup

#### macOS (tested — what Mark builds on)

Install Xcode Command Line Tools if you don't have them:

```sh
xcode-select --install
```

Then rustup, then `cargo run`. Works on Intel and Apple Silicon.

#### Linux

System libraries needed for `bracket-lib`'s OpenGL backend. Install before running `cargo`:

| Distro | Command |
|---|---|
| Debian/Ubuntu | `sudo apt install build-essential libgl1-mesa-dev` |
| Fedora | `sudo dnf install @development-tools mesa-libGL-devel` |
| Arch | `sudo pacman -S base-devel mesa` |

Not currently exercised by the project — report back if a step is missing.

#### ChromeOS (Chromebook, via Crostini Linux)

Modern Chromebooks run Linux apps in a built-in Debian container (Crostini). Hostel builds and runs there like any Linux box. This is the intended path for contributors on a Chromebook.

**1. Enable the Linux container.** Settings → **Advanced** → **Developers** → **Linux development environment** → **Turn on**. ChromeOS provisions Debian (a few minutes), then opens a **Terminal** app.

> If that toggle isn't present, your Chromebook model doesn't support Linux apps — there's no workaround on those.

**2. Install system dependencies** in the Terminal:

```sh
sudo apt update
sudo apt install -y build-essential libgl1-mesa-dev git
```

**3. Install Rust:**

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source ~/.cargo/env
```

**4. Authenticate to GitHub.** The repo is private, so cloning needs auth. The GitHub CLI is the smoothest route — browser-based, no token handling:

```sh
sudo apt install -y gh
gh auth login        # GitHub.com → HTTPS → Login with a web browser
gh repo clone markpernotto/hostel
```

Fallback if you'd rather use git directly: `git clone https://github.com/markpernotto/hostel.git`, and when prompted for a password paste a [Personal Access Token](https://github.com/settings/tokens) (your account password won't work for HTTPS git).

**5. Build and run:**

```sh
cd hostel
cargo run
```

First build is 3-5 minutes; rebuilds are seconds after that.

**Getting a built binary back into ChromeOS proper** (e.g. to keep a playable copy outside the container):

```sh
cargo build --release
cp target/release/hostel /mnt/chromeos/MyFiles/
```

The binary is self-contained (data files and tile atlas are baked in at compile time), so that single copied file runs on its own.

**If the window doesn't appear:** ChromeOS routes Linux GUI apps through Wayland/Sommelier; bracket-lib's OpenGL window normally works. To sanity-check GL in the container: `sudo apt install -y mesa-utils && glxinfo | head`. Low-end Chromebooks with weak GPU passthrough can struggle.

#### Windows

Two routes:

- **Native (recommended)**: install [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) and select **"Desktop development with C++"**. This gets you the MSVC toolchain that rustup expects by default. Then rustup, then `cargo run` from PowerShell or cmd.
- **WSL2**: works like the Linux setup. Requires WSLg (Windows 11) for the game window to appear.

Not currently exercised by the project.

#### Other Unixes (FreeBSD, etc.)

If `bracket-lib` builds on the platform, Hostel should follow. Not tested.

### Keys

| Key | Action |
|---|---|
| `hjkl` / arrows | Move; into a hostile = attack |
| Bump NPC | Talk / open shop |
| `i` | Open inventory |
| `c` | Open cast-spell menu |
| `1`–`9` | In shop: buy; in inventory: equip; in cast menu: cast spell |
| `y` / Enter | Accept dialogue offer (e.g. inn rest) |
| `m` | Mute / unmute sound effects (works in every mode) |
| Any other key | Dismiss dialogue / close death screen |
| `Esc` | Close menu, or quit from walking mode |

## For new contributors

Most game content lives in [`data/`](data/) as RON files — items, monsters, NPCs, affixes, tales, sprite mapping, sound-effect bindings. Editing those is content authoring, not Rust programming. Adding a new monster, NPC, item, or Rumgagger tale is a data-file edit.

Sound effects work the same way: [`data/sfx.ron`](data/sfx.ron) maps a game-event name to a file in `assets/sfx/` and a volume, so re-pointing an event at a different sound is a one-line data edit. Because assets are embedded at compile time, a brand-new `.wav` also needs one line in the `EMBEDDED` table in [`src/audio.rs`](src/audio.rs). Sounds must be PCM wav (ADPCM and mu-law aren't supported); anything undecodable is reported at startup and that one event stays silent rather than breaking the game.

The Rust source in [`src/`](src/) handles the engine itself.

### Where to start reading

1. [`design/MIKE_TILE_VISION.md`](design/MIKE_TILE_VISION.md) — consolidated visual design reference.
2. [`data/`](data/) — the content files. Open one and the shape is immediately clear.
3. [`src/components.rs`](src/components.rs) — ECS components: `Position`, `Renderable`, `Stats`, `Inventory`, etc.
4. [`src/map.rs`](src/map.rs) — tile types, map layouts.
5. [`src/main.rs`](src/main.rs) — entry point, game state, `tick` loop.

### Branches

- `main` — stable, playable, what new collaborators land on.
- `phase-10-sprites` — the active sprite-rendering branch (will merge into main when Mark and James have both played-through).
- Future work happens on `phase-N-feature-name` branches.

## Tech

- [bracket-lib](https://crates.io/crates/bracket-lib) — windowing, input, tile-mode rendering, FOV/pathfinding helpers
- [hecs](https://crates.io/crates/hecs) — entity-component system
- [serde](https://crates.io/crates/serde) + [serde_json](https://crates.io/crates/serde_json) — save-game serialization
- [ron](https://crates.io/crates/ron) — data-file format (`data/*.ron`)
- [rodio](https://crates.io/crates/rodio) — sound-effect playback (bracket-lib has no audio API)
- [png](https://crates.io/crates/png) — atlas read/write in `tools/atlas-pack` and `tools/tsp-extract`

## Authors & contributors

- **Mark Pernotto** — driver of the 2026 revival, Rust implementation
- **Mike Schwalke** (in memoriam) — creative lead 1999–2003; original tile art and the visual pillars
- **James** — architect, 1999–2003; returning 2026
- **Levi** — lead pixel-art contributor, 2026–. Curated Phase 10's tile selections (picked the player, the Cornelia / Cornelia-villain palette-swap pair, the named-NPC faces); going forward, drawing new tiles for content that lands.

## Credits

- Mike Schwalke's tiles are the project's central art and the reason Phase 10 looks the way it does.
- bracket-lib's stock `terminal8x8.png` font is bundled in [`assets/`](assets/) under bracket-lib's license.
