# The Tunnel — a long arc

Mark's design, recorded 2026-09. The opening beats are built; everything past
"the bunker" is specification, not code.

The shape of it: a man finds a shovel, digs a hole to get out of his town, and
ends up running contraband to a capital he could not otherwise reach — for a
ringleader who turns out to be a princess. It should take a very long time.

## The pacing rule

**One day's digging per day.** Days pass at the inn, so the tunnel runs on the
same clock as seasons, cargo and commissions. This is the point: the arc should
be measured in seasons, not in clicks. Any stage that can be rushed by pressing
a key repeatedly is wrong.

Rough intended spacing (Mark's numbers):

| Beat | Days |
|---|---|
| Realise you can't reach the far side of the wall | ~3 |
| Keep digging, still no way through, start considering a bunker | ~5 |
| Plan the bunker; find people who can get supplies Vicus doesn't sell | ~1 |
| Build it | ~2–3 |
| Boredom; want to dig again | ~5–6 |

## Built

- **The shovel.** Unmarked, and in a different place each run: two Western Wood
  glades (inside the bear's tolerance if you don't dawdle) or one of five spots
  out in the fields, off the road but within sight of it. Once found it stays
  found — site and found-state are both saved.
- **The dig site.** Vicus's south-west corner, behind the Weaponer, unmarked.
- **Day-gated digging.** One pace a day.
- **The roof.** At three paces you're under the wall and the roof doesn't give.
  It's stone, it's too thick to be a wall, and there is something above it that
  nobody in Vicus has ever mentioned.
- **The spoil.** Three paces fills the corner. Titus carts it away at night for
  35g a load, past the third milestone, tipped in the river cut — and tells you
  he has had a cart on that road eleven years and knows exactly what a heap of
  fresh spoil means, and has not said so out loud. Each load buys three more
  paces.
- **The cliff.** Two screens south of the crossroads, the fields stop at a rock
  face with Augusta laid out a long way below it and no path down. This is what
  makes the hole under Vicus worth digging — the player has to want the capital
  before the tunnel means anything, and wanting it is much stronger than being
  told about it.
- **The safety net.** Three contraband sales and Cassia repeats a dock rumour
  about the south side, for players who never wander.

## Specified, not built

**The bunker.** After enough days of roof, cut losses and build a room instead
of a passage. Needs supplies Vicus doesn't sell — a reason to go shopping
somewhere that isn't Vicus, and to meet people who can get things. Proof of
work, and a place to stand.

**Attention.** Building draws it. Open threads Mark flagged:
- a substitute driver one day, instead of Titus
- strangers walking past the corner
- whether deliveries can be scheduled at night

**Digging up.** After the bunker, the realisation that the answer was never
sideways. Dig *up* and reach sunlight.

**The other tunnel.** On the way, you break into something that was already
there: a worn path, torch brackets, wheel ruts. Somebody has been using this for
a long time.

**The capital.** The old tunnel runs to **Augusta** — closer through the ground
than over it, which is the whole reason the route exists. Establish contraband
trade at the far end.

Augusta is already visible: the south road runs two screens down from the
crossroads to a cliff, and from the lip of it you can see the whole city and no
way to reach it. The name follows Vicus and Ostia — both real Roman place names,
both descriptive (a village, a river mouth); *Augusta* is what Rome actually
named its imperial seats. Village, port, capital. It's a label and an enum
variant, so it's cheap to change if you'd rather it were something else.

**The princess.** The ringleader on the capital side is a princess of the
castle. The player does not learn this for a long time.

**People in the tunnel.** Encounters like the roadside fires, but underground
and weighted differently: *most* are contraband dealers, a few are not. The
proportion is the characterisation — this is a smugglers' road that other people
occasionally have to use.

## Notes for whoever builds the rest

- The roadside encounter system (smell → search → approach → abandon, in
  `entities.rs` and `lib.rs::check_encounter_reveal`) is the right machinery for
  tunnel encounters. Weighting is already data (`data/encounters.ron`).
- Contraband, the fence, and the Righteous/Sinister axis all exist. The capital
  should extend that economy rather than start a second one.
- Adding the capital as a map is a `data/maps.ron` entry plus a `MapId` variant.
- Persistent world mutation (the hole, the spoil, the granary) all follow one
  pattern: a flag in the save, replayed by re-cutting tiles in `State::restore`.
