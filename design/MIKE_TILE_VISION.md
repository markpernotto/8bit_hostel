# Mike's Tile Vision

A distillation of Mike Schwalke's 1999–2003 visual design for Hostel, preserved here so that future phases of the revival can return to it after Phase 10 ships its first sprite pass.

Mike died around 2008. This document is the working record of what he was building toward. Where possible, passages are quoted verbatim from the original design correspondence in [design/](.) with file attribution. The point is that nothing material is lost to a future re-reading of the RTFs.

This is **Mike's full vision**, not the Phase 10 scope. Phase 10 lands the engine swap with one hand-rolled sprite per named character and placeholder art for everything else. The rest — directional animation, environmental loops, equipment layering, cultural theming for new towns — is documented here for the phases that come after.

---

## The 8-bit aesthetic (NES anchor)

The visual target is the 1985 Nintendo Entertainment System specifically, not generic "retro." The quality bar: NES-era sprite work, **not** SNES, **not** modern "hi-bit" pixel art. Screen target 256×224 (NTSC), 16 simultaneous colors per scene from a constrained ~52-color master palette, 64 sprites maximum on screen at once. Hostel's bracket-lib console will not enforce these limits in code, but our atlas and palette choices should respect them.

## Tile dimensions

16×16 BMP-era pixel tiles. From Mark's 2003 tile-editor notes:

> "We would have to blow up the image anyway to be able to work with it (an 8 bit pixel is fucking SMALL), or at least an option to."
> — [pernotto-the620.rtf](pernotto-the620.rtf)

The 16×16 cell is the unit of everything — characters, monsters, terrain, items, walls. The font is the only thing meant to differ in cell shape (smaller cells, fit more text on screen).

Portals (castles, keeps, town markers on a future overland map) are noted as the one category that "may break the mold of 16×16" — see §Tile categories below.

---

## The tile budget

Mike's headline number, from his "TILES TILES TILES" letter:

> "DOING THE MATH:
> The thing that scares James most is the sheer number of tiles we'll need. So let's get a breakdown:
> Heroes/Bosses/Townspeople will need at least 8 tiles
> Monsters/Animals will need at least 2 tiles
> We can use animations to convey rippling water or a windy forest or a flickering lantern, so those types get 2 tiles
> Terrain & Scenery can be static and would only need 1 tile
> Most Items would need only one tile, though it might be necessary to have an open treasure chest or something like that.
> All walls and borders would need at least 6 tiles
> The font will comprise about 102 tiles
>
> Alright—that means about 3000 tiles and we'll have a playable game!"
> — [5-23.rtf](5-23.rtf)

| Category | Tiles per entity | Notes |
|---|---|---|
| Heroes / bosses / townspeople | 8 each | Direction + walk-cycle frames |
| Monsters / animals | 2 each | Idle + alt (or direction pair) |
| Animated environment | 2 each | Water ripple, wind in trees, flickering lanterns |
| Static terrain & scenery | 1 each | Grass, road, columns, etc. |
| Items | 1 each (2 for chests: open/closed) | Inventory icons + world drops |
| Walls & borders | 6 each | Corners, edges, junctions |
| Font | 102 total | Full ASCII set as a tile font |
| **Headline total** | **~3000** | "A playable game" |

The 3000-tile number is the *whole game's* target, not the v1 milestone. The first town (Vicus, Roman, ~100 AD) needs maybe 80–120 tiles to look right. Mike planned for the long arc.

---

## Tile categories (Mike's seven)

> "TILES TILES TILES
> Here is a rough list of the types of tiles we'll need
> 	1. Peoples/beings - which will include
> 		a. Characters
> 		b. Monsters
> 		c. Bosses
> 		d. Townspeople
> 		e. Animals
> 	2. Terrain -
> 		a. Trees
> 		b. Turf
> 		c. Mountains
> 		d. Water
> 	3. Infrastructure - these tiles will help build towns/dungeons
> 		a. Floor tiles
> 		b. Walls
> 		c. Roads & Bridges
> 	4. Items - scattered bits to be placed on top of 2 & 3
> 		including, but not limited to:
> 		a. Treasure chests, money bags
> 		b. Tables & chairs
> 		c. Columns
> 		d. Scattered debris
> 		e. Special weapons/armor/whatever
> 	5. Portals - these are trigger-exclusive tiles and may break the mold of 16x16
> 		a. castles
> 		b. keeps
> 		c. towns
> 		d. dungeon entrances
> 		e. doorways
> 		f. stairs
> 	6. Special tiles - I include this category blindly. I figure that if we need some special tiles to convey magic being used (like a fireball starting from the square in front of the hero and stopping with a special explosion animation on top of the bad guy).
> 	7. Superstructure tiles
> 		a. fonts
> 		b. borders
> 		c. inventory icons (like in Final Fantasy you might have a copper sheild and a iron hammer indicated in your inventory by sheild & hammer icons followed by a description)"
> — [5-23.rtf](5-23.rtf)

The seven categories map cleanly onto `data/sprites.ron`'s row-based atlas zoning (people 0–3, terrain 4–5, infrastructure 5–6, monsters 6–7, NPCs 7–8, items in later rows, special/magic effects reserved for a high row).

---

## Animation

Mike's animation thinking is the same 2-frame loop for both ambient effects and character idle bobs. Three named environmental targets:

> "We can use animations to convey rippling water or a windy forest or a flickering lantern, so those types get 2 tiles"
> — [5-23.rtf](5-23.rtf)

Character animation is implicit in the 8-tile budget for heroes / bosses / townspeople — that's enough for a 4-direction walking sprite with 2 frames each, or a 2-direction set with idle bob.

When Phase 10's successor lands animation, the engine pattern is small:

```rust
// Future component in src/components.rs
pub struct AnimationState {
    pub frames: Vec<u16>,      // sprite atlas indices
    pub period: u32,           // ticks per frame
    pub offset: u32,           // global desync between entities
}

// Resolution at draw time
let frame = animation.frames[(global_tick + offset) / period % frames.len()];
ctx.set(x, y, fg, bg, frame);
```

Two-frame water/torch loops are the easy case; 8-frame character directional is harder. Both fit this pattern.

---

## Unique monsters via palette-swap

This is one of Mike's most elegant tricks, and it slots directly into Hostel's existing unique-monster system (Rax, Vespera, Cornelia's evil form):

> "UNIQUE MONSTERS
> As a quick way to make bosses without having to render new character animations, those wacky folks at Blizzard decided that unique monsters would be the way to go. They don't do them randomly, though!
> The unique monster is just like another monster of it's type in look, but is normally surrounded by minions—stronger monsters of the same type with more Hit Points. The unique monster also has a special trait (or several) and a name.
> Perhaps we could develop some kind of engine that is similar to the random magic item generator that creates unique monsters (critical to beat for experience in higher levels). The appearance of a unique monster could be the same as the regular monster it's based on, but with a different color pallette & a different special attack. This would only require 2-4 extra tiles."
> — [6-09.rtf](6-09.rtf)

For Hostel today, this means:

- **Rax the Hollow-Eyed** is a palette-swap of the dire wolf — recolor 2-4 of the dire wolf's 2 frames into a darker, more sinister tone. New sprite key: `rax`. ~2 extra tiles.
- **Vespera the Pale** can either be a palette-swap of the wraith or get her own bespoke set, since she's a named boss with a defined arc. ~2-4 extra tiles either way.
- **Cornelia's evil form** is a palette-swap of regular Cornelia — same silhouette, dark-purple recolor, glowing eyes. ~2 extra tiles. This is the cleanest possible example of Mike's trick: same NPC, two forms.

The savings are real: 4 unique enemies for the cost of ~10 tiles instead of ~30.

---

## Equipment visible on the player

The design allows for as many as **12** wear locations (head, neck, arms, hands, torso, legs, feet, wrist, held left, held right, shoulders/back, and an aura or finger slot). Mike's [5-23.rtf](5-23.rtf) settles on 6 slots — Head, L Hand, R Hand, Body, Back, Wrists — and this is what current Hostel implements:

> "Just think: every PC would have these sectors: 1) Head 2) L Hand 3) R hand 4) Body 5) Back 6) wrists. One hand would have to be kept free for a weapon, but some classes (rangers) might use 2 weapons. Fighters might use a sheild. Gauntlets (on the wrists) could add a slight armor bonus but make it impossible to use ranged weapons."
> — [5-23.rtf](5-23.rtf)

The data model for the 6-slot version is already shipping. See [src/components.rs](../src/components.rs) `Equipment { head, l_hand, r_hand, body, back, wrists }` and the equip flow in [src/ui.rs](../src/ui.rs). Only the **renderer** is missing.

Implementation sketch for the post-Phase-10 layered-sprite system:

- Each equipment slot gets its own atlas section (e.g., `assets/equip_head.png`, `assets/equip_body.png`).
- Player rendering becomes a stack: base body sprite → body armor → head helm → hands → cloak overlay.
- Each `Item` gains an optional `sprite_overlay: Option<String>` field — items with no overlay render only their inventory icon.
- The player's atlas index becomes a function of equipment state, not a constant.

When (if) we expand to the full 12-slot vision later, the layering pattern extends naturally; the constraint will be how much detail fits in 16×16 with 12 stacked sprites.

This is a significant follow-on phase. Not Phase 10.

---

## The class roster (24 — the real townspeople tile budget)

The design calls for **24 character classes**, paired Righteous vs. Sinister. Every class is a hero a player can run AND a townsperson tile the world can render. At the canonical 8 tiles per character (5-23.rtf budget), this is **192 hero/class tiles alone**, before counting the named NPCs of any single town:

| # | Righteous | Sinister |
|--:|---|---|
| 1 | Paladin | Summoner |
| 2 | Falconer | Illusionist |
| 3 | Bard | Thief |
| 4 | Soldier | Assassin |
| 5 | Wizard | Sorceror |
| 6 | Archmage | Necromancer |
| 7 | Priest | Possessed |
| 8 | Druid | Psychic |
| 9 | Scholar | Planarist |
| 10 | Dragon Rider | Black Rider |
| 11 | Ranger | Barbarian |
| 12 | Monk | Prophet |
| 13 | Jester | Fae Queen |
| 14 | Mystic | Medium |
| 15 | Knight | Berserker |
| 16 | Samurai | Ninja |
| 17 | Valkyrie | Amazon |
| 18 | Archer | Gunslinger |
| 19 | Mechanic (suit) | Reaver |
| 20 | Avatar | Demoness |
| 21 | Witch Hunter | Witch |
| 22 | Sumo | Gladiator |
| 23 | Prince/Princess | The Count |
| 24 | Grenadier | Astrologer |
| (extra) | Kite Fighter | — |

Sinister isn't necessarily evil, just secret. The Righteous/Sinister pairing is also an aesthetic principle — paired classes likely share silhouette and equipment archetype, differing primarily in palette and a few signature details. That's **Mike's palette-swap-for-unique-monsters trick ([6-09.rtf](6-09.rtf)) scaled up to the entire class system**. Two classes for the tile cost of one, plus a few accents.

Phase 10 ships one player class implicitly (silent protagonist as `@`). When (if) classes ever land, this is the table.

## The 12-system cosmology (future cultural theming)

The cosmology is built around the number 12. For tile purposes, the consequential part is the **12 Dimensions**, each tied to a stat and a god, and each a candidate environment with its own visual signature:

1. Happy Hunting Grounds (infinite Prime-plane mappery)
2. Astral
3. Fight World
4. Heavenly Bureaucracy
5. Limbo
6. Dreamtime
7. Faerie
8. Valhalla
9. Monkey Jungle
10. Shadow Realm (mirror of Prime)
11. Vast Ocean
12. Abstract/Intellect

Plus Heaven, Heck, and Prime itself.

Hostel lives on the Prime plane. Each named Dimension would eventually need its own tile theming. Shadow Realm is a literal palette-inverse of Prime — another palette-swap-trick at scale. Faerie and Monkey Jungle are aesthetic categories with strong tile-set implications. Astral / Dreamtime / Abstract-Intellect are abstract palette experiments. Heaven and Heck need bespoke art.

This is all post-Phase-10. The point of recording it here is so future tile decisions slot into Hostel's geography rather than improvise.

## Cultural theming

Hostel starts in **Vicus, a Roman hamlet, ~100 AD**. Mike's design always assumed multiple cultures, each with its own visual signature:

> "CULTURAL DIFFERENCES
> As the adventuring party travels around, they'll presumably encounter a bunch of different civilization types — Medieval, Classical, Fantastic, what have you. A Roman-style town might have short swords (gladiuses) and banded armor. An Aztec-style town might have bronze/stone axes, cloth armor (of various magical properties useful to the magic users who will be excluded from heavier armors) and feathered headresses (various magical properties). An Egyptian-style town might have unique rods & staves for sale. A Dwarf-town would offer powerful warhammers and great helms. Whatever.
> Also, the city's location should have an effect on the merchants & townspeople within. A dessert community wouldn't have a fisherman. Glassblowers would be more common in coastal or other sandy areas."
> — [6-09.rtf](6-09.rtf)

The implication for the atlas: when a second town lands (Phase 8.x — Ostia is the leading candidate), it needs its own cultural tile zone. Egyptian and Aztec towns come later. The sprite-registry's data-driven shape (`data/sprites.ron`) handles this cleanly — new keys, new atlas rows.

---

## City shape by terrain

Tied to cultural theming but distinct: the *layout* of a town reflects where it sits geographically.

> "CITY SHAPE
> When we lay out cities, they should all have there own look (things can be similar of course). This should be based on location (ie. what's near the city). If we're going to do a set map, this should be no problem.
> 	Plains — low density sprawl
> 	Hills — Dense inner cloister w/ it's own set of walls
> 	Mountains — Dense along ridge
> 	Oceanside/Harbor — Town backs up to water on one side with docks
> 	River — Town separated by bridges over central water flow"
> — [6-09.rtf](6-09.rtf)

Vicus is a plains-style hamlet — sparse, road-organized. Ostia (Roman seaport, real history) would be the oceanside/harbor variant if it lands. River and mountain variants are future material.

---

## Buildings and portals

Mike rejected the Ultima-style "shop is part of the map" approach in favor of the Final Fantasy / Destiny of an Emperor approach:

> "WHAT DO THESE BUILDINGS LOOK/ACT LIKE?
> The ultima & dragon warrior series handles towns and buildings in a certain way. Final Fantasy and Destiny of an Emporer handle them in another. All of these series have trigger icons on the overland map that spawn the city map.
> 	DW & Ultima: The shops and buildings are actually part of the map.
> 	DofE & FF: Within the towns are building with heraldic symbols next to doorways. The doorways are active triggers that spawn a new map (ie. the inside of the building).
> How are we going to do this? I think the second method looks better. I also think it will be time-saving (have a set number of floorplans — 2 to 4 — for each shop type; this will give a little bit of variety)."
> — [5-23.rtf](5-23.rtf)

This is exactly the architecture Hostel already has — doors trigger map transitions to building interiors. The "2-4 floorplans per shop type" idea is a Phase 11+ content note: when more towns land, randomize from a small pool of interior templates per shop type so every inn isn't a literal copy.

---

## Townspeople: a person per profession

From the 7-15.rtf "what trades exist in a town" letter, this constraint appears almost in passing but defines the per-town tile cost:

> "This is important because everone on the short list will count as a townsperson and will need 8 tiles. I would like everybody to look at least a little different."
> — [7-15.rtf](7-15.rtf)

Each named NPC needs visual identity. For Vicus today: 8 named NPCs (Aulus, Cornelia, Quintus, Marcus, Lucius, Sextus, Drusus, Rumgagger) × 8 tiles each = 64 tiles when fully animated. Phase 10 ships **1 tile each** (static, facing down) — 56 tiles deferred.

---

## Game references

Reference points, mostly NES titles. **Note**: when Mark later (in [pernotto-the618.rtf](pernotto-the618.rtf)) describes FF3 graphics as "caramel rice crispie treats," he's praising NES-era pixel art weight, not SNES-era fidelity — FF3 on NES, not the US FF6/SNES.

Per-reference notes:

- **Casino Kid (1+2)** — character work; conversational mini-games.
- **Zelda 1** — overworld + dungeon split; tile-based map.
- **Ultima 1 & 2** — overland map, town-portal style. (Hostel explicitly chose the *other* approach — see §Buildings and portals.) [5-23.rtf]
- **Final Fantasy 1-3** — town interiors, party menus, inventory icons (shield + hammer style), elf-city + dwarf-city theming, "caramel rice crispie" graphics weight. [5-23.rtf, 6-09.rtf, pernotto-the618.rtf]
- **Destiny of an Emperor** — FF-style external town markers with doorway triggers. [5-23.rtf]
- **Dragon Warrior 1-4** — town/interior split, monster bestiary, sprite simplicity. [5-23.rtf]
- **Bomberman** — tile-based grid movement, simple character animation.
- **Startropics** — top-down overworld navigation.
- **Gargoyle's Quest** — "nice color!" — palette/atmosphere reference specifically.
- **Diablo II** — random magic items, prefix/suffix affixes, unique monsters as palette-swaps. The loot system already in Hostel descends from here. [5-23.rtf, 6-09.rtf, pernotto-the618.rtf]
- **Baldur's Gate / EverQuest** — equipment visible on character (Phase 10+ deferred). [5-23.rtf]
- **Roger Rabbit (NES)** — clever map graphics, smooth map-to-map transitions. [pernotto-the618.rtf]

The visual quality bar: NES-era pixel art weight. Caramel-rice-crispie.

---

## v1 (Phase 10) vs. the full vision

| Aspect | Phase 10 (this milestone) | Full vision |
|---|---|---|
| Cell size | 16×16 | 16×16 |
| Player frames | 1 (static facing down) | 8 (directional + walk-cycle) |
| Named NPC frames | 1 each | 8 each |
| Monster frames | 1 each (placeholder) | 2 each |
| Environmental animation | none | 2-frame loops (water, torches, wind) |
| Unique-monster recolors | regular sprite reused | dedicated palette-swap (2-4 extra tiles) |
| Equipment shown on player | no | yes — 6-slot layered now; 12-slot eventually |
| Class roster | 1 implicit | 24 (12 Righteous + 12 Sinister), each as palette-swap pair |
| Cultural variety | Roman only | Roman / Aztec / Egyptian / Dwarf / etc. |
| City-shape variety | plains only | plains / hills / mountains / oceanside / river |
| Dimensional variety | Prime only | 12 dimensions (Astral, Faerie, Shadow Realm, etc.) |
| Font | bracket-lib's CP437 8×8 | bespoke 102-tile font |
| Source tiles in hand | 305 extracted from Mike's `.tsp` files (May 2026) | ~3000 target |
| Total tile count | ~30 placeholder + Mike's curated subset | ~3000 |

The ratio is honest. Phase 10 ships well under 2% of Mike's full tile target. But it ships the *engine*, the *atlas convention*, the *data-driven sprite registry*, and — critically — **Mike's own 305 extracted tiles** rather than placeholder art. Every subsequent phase walks the rest of the budget down.

---

## What's deliberately *not* in this doc

Things Mike wrote about that are not visual/tile decisions:

- Magic spheres and spell mechanics ([6-16.rtf](6-16.rtf), some of [5-23.rtf](5-23.rtf))
- Random map generation algorithms ([pernotto-the618.rtf](pernotto-the618.rtf), [pernotto-the620.rtf](pernotto-the620.rtf))
- Economy, trade, town growth ([7-15.rtf](7-15.rtf))
- Wild animal behavior ([6-22.rtf](6-22.rtf))
- Adventuring NPCs and multiplayer ([pernotto-the620.rtf](pernotto-the620.rtf))

Those live in their respective phases or future docs. This document is scoped strictly to what a sprite needs to look like and how many of them we need.

---

*Compiled from [design/5-23.rtf](5-23.rtf), [design/6-09.rtf](6-09.rtf), [design/6-16.rtf](6-16.rtf), [design/6-22.rtf](6-22.rtf), [design/7-15.rtf](7-15.rtf), [design/pernotto-the618.rtf](pernotto-the618.rtf), [design/pernotto-the620.rtf](pernotto-the620.rtf). May 2026, during Phase 10 of the revival.*
