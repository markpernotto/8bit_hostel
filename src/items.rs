use bracket_lib::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum EquipSlot {
    Head,
    LHand,
    RHand,
    Body,
    Back,
    Wrists,
}

impl EquipSlot {
    pub fn label(self) -> &'static str {
        match self {
            EquipSlot::Head => "Head",
            EquipSlot::LHand => "L Hand",
            EquipSlot::RHand => "R Hand",
            EquipSlot::Body => "Body",
            EquipSlot::Back => "Back",
            EquipSlot::Wrists => "Wrists",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Rarity {
    #[default]
    Mundane,
    Uncommon,
    Rare,
    VeryRare,
}

impl Rarity {
    pub fn color(self) -> RGB {
        match self {
            Rarity::Mundane => RGB::named(WHITE),
            Rarity::Uncommon => RGB::from_u8(100, 150, 255),
            Rarity::Rare => RGB::named(YELLOW),
            Rarity::VeryRare => RGB::from_u8(255, 165, 0),
        }
    }
}

/// Where a good comes from, which is what makes it worth different amounts in
/// different places.
///
/// Goods are cheap where they're plentiful and dear where they're scarce. A
/// bolt of Gaulish mail is ordinary on Ostia's dock and remarkable two days
/// inland; a wolf fang is the opposite. That gap is the whole reason to carry
/// something rather than sell it where you found it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Origin {
    /// Arrives by ship. Common in Ostia, scarce in Vicus.
    Imported,
    /// Taken off the land and the things living on it around Vicus. Common
    /// inland, scarce at the port.
    Local,
    /// Made or traded everywhere; no regional premium either way.
    #[default]
    Neutral,
}

/// Percentage of base value a good fetches in a given region.
///
/// 100 is par. A good is worth half again as much away from where it's common,
/// and nothing less than par at home — a merchant who paid you *under* base for
/// local goods would just make selling anything at home feel bad.
///
/// The margin is deliberately narrow enough that it doesn't pay at Drusus's
/// 50%: hauling only turns a profit once the player has built the granary and
/// Aemilia's 80% is available. Growing the town is what opens the trade route,
/// which is the connection this whole economy was missing.
pub fn regional_pct(origin: Origin, at_port: bool) -> i32 {
    match (origin, at_port) {
        (Origin::Imported, false) => 150, // imports, inland: scarce
        (Origin::Local, true) => 150,     // local goods, at the port: scarce
        _ => 100,
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Item {
    pub name: String,
    pub slot: Option<EquipSlot>,
    pub price: i32,
    pub attack: i32,
    pub defense: i32,
    #[serde(default)]
    pub rarity: Rarity,
    #[serde(default)]
    pub prefix: Option<String>,
    #[serde(default)]
    pub suffix: Option<String>,
    #[serde(default)]
    pub origin: Origin,
    /// Hit points restored when the item is used, if it is that sort of item.
    ///
    /// Consumables are the first thing in the game that is neither equipment
    /// nor a crafting component: `slot` is None like a component, but it does
    /// something when you press its number in the inventory, and then it's
    /// gone. The shape is deliberately minimal — a number of hit points — so
    /// that smoke bombs, thumpers and the rest can be added as their own
    /// fields later without reworking the item model.
    #[serde(default)]
    pub restores: i32,
    /// Magic points restored when used. Separate from `restores` because the
    /// two are wanted at different moments and a dungeon that only ever drops
    /// health turns every spell into a resource you spend once and then walk
    /// home without.
    #[serde(default)]
    pub restores_mp: i32,
}

impl Item {
    // Factory functions (Item::weapon, Item::armor, Item::component) were removed in Phase 9b.2.
    // Items are now defined exclusively in `data/items.ron` and looked up by key.
    // To construct a custom Item programmatically, use the struct literal directly.

    pub fn is_component(&self) -> bool {
        self.slot.is_none() && !self.is_consumable()
    }

    /// Drinkable, edible, or otherwise used up.
    pub fn is_consumable(&self) -> bool {
        self.restores > 0 || self.restores_mp > 0
    }

    pub fn display_name(&self) -> String {
        let prefix = self.prefix.as_deref().map(|p| format!("{} ", p)).unwrap_or_default();
        let suffix = self.suffix.as_deref().map(|s| format!(" {}", s)).unwrap_or_default();
        format!("{}{}{}", prefix, self.name, suffix)
    }

    pub fn summary(&self) -> String {
        let mut bonuses = vec![];
        if self.attack > 0 {
            bonuses.push(format!("+{} atk", self.attack));
        }
        if self.defense > 0 {
            bonuses.push(format!("+{} def", self.defense));
        }
        if self.is_consumable() {
            return match (self.restores, self.restores_mp) {
                (hp, 0) => format!("restores {hp} hp, drink"),
                (0, mp) => format!("restores {mp} mp, drink"),
                (hp, mp) => format!("restores {hp} hp / {mp} mp, drink"),
            };
        }
        let slot = self.slot.map(|s| s.label()).unwrap_or("misc");
        if bonuses.is_empty() {
            slot.to_string()
        } else {
            format!("{}, {}", bonuses.join(", "), slot)
        }
    }

    pub fn bonuses_summary(&self) -> String {
        let mut bonuses = vec![];
        if self.attack > 0 {
            bonuses.push(format!("+{} atk", self.attack));
        }
        if self.defense > 0 {
            bonuses.push(format!("+{} def", self.defense));
        }
        bonuses.join(", ")
    }

    /// Sale value when sold to a vendor at the given rate (0-100).
    /// Scales with rarity so rare drops fetch genuinely more cash.
    /// What this fetches here, before the buyer's cut.
    pub fn regional_value(&self, at_port: bool) -> i32 {
        self.price * regional_pct(self.origin, at_port) / 100
    }

    /// Shelf price here. Imports are cheapest on the dock they landed at.
    pub fn regional_price(&self, at_port: bool) -> i32 {
        self.regional_value(at_port)
    }

    /// Sale value including the regional premium.
    pub fn regional_sale_value(&self, rate_pct: u32, at_port: bool) -> i32 {
        let value_pct: i32 = match self.rarity {
            Rarity::Mundane => 100,
            Rarity::Uncommon => 150,
            Rarity::Rare => 250,
            Rarity::VeryRare => 400,
        };
        self.regional_value(at_port) * value_pct * (rate_pct as i32) / 10000
    }

    pub fn sale_value(&self, rate_pct: u32) -> i32 {
        let value_pct: i32 = match self.rarity {
            Rarity::Mundane => 100,
            Rarity::Uncommon => 150,
            Rarity::Rare => 250,
            Rarity::VeryRare => 400,
        };
        self.price * value_pct * (rate_pct as i32) / 10000
    }
}

/// One entry in the prefix or suffix affix table.
#[derive(Clone, Deserialize, Serialize)]
pub struct AffixDef {
    pub name: String,
    pub attack: i32,
    pub defense: i32,
}

/// Loaded affix tables. Pass to `generate_random_item`.
#[derive(Clone, Deserialize, Serialize)]
pub struct Affixes {
    pub prefixes: Vec<AffixDef>,
    pub suffixes: Vec<AffixDef>,
}

pub fn load_affixes() -> Affixes {
    let s = include_str!("../data/affixes.ron");
    ron::from_str(s).expect("failed to parse data/affixes.ron")
}

fn roll_rarity(item_level: i32, rng: &mut RandomNumberGenerator) -> Rarity {
    // Weights shift toward higher rarities as item_level increases.
    let mundane = (75 - item_level * 7).max(20);
    let uncommon = (15 + item_level * 3).min(35);
    let rare = (8 + item_level * 3).min(30);
    let very_rare = (2 + item_level * 2).min(20);
    let total = mundane + uncommon + rare + very_rare;
    let roll = rng.range(0, total);
    if roll < mundane {
        Rarity::Mundane
    } else if roll < mundane + uncommon {
        Rarity::Uncommon
    } else if roll < mundane + uncommon + rare {
        Rarity::Rare
    } else {
        Rarity::VeryRare
    }
}

fn pick_affix<'a>(table: &'a [AffixDef], rng: &mut RandomNumberGenerator) -> &'a AffixDef {
    let idx = rng.range(0, table.len() as i32) as usize;
    &table[idx]
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Recipe {
    pub name: String,
    pub required_components: Vec<String>,
    pub output_slot: EquipSlot,
    pub output_atk: i32,
    pub output_def: i32,
    pub output_price: i32,
}

impl Recipe {
    pub fn forged_item(&self) -> Item {
        Item {
            name: self.name.clone(),
            slot: Some(self.output_slot),
            price: self.output_price,
            attack: self.output_atk,
            defense: self.output_def,
            rarity: Rarity::VeryRare,
            prefix: None,
            suffix: None,
            // Forged by hand, so it carries no regional premium anywhere — you
            // can't arbitrage something you made yourself.
            origin: Origin::Neutral,
            restores: 0,
            restores_mp: 0,
        }
    }
}

pub fn generate_random_item(
    mut base: Item,
    item_level: i32,
    rng: &mut RandomNumberGenerator,
    affixes: &Affixes,
) -> Item {
    let rarity = roll_rarity(item_level, rng);
    base.rarity = rarity;

    match rarity {
        Rarity::Mundane => {}
        Rarity::Uncommon => {
            if rng.range(0, 2) == 0 {
                let a = pick_affix(&affixes.prefixes, rng);
                base.prefix = Some(a.name.clone());
                base.attack += a.attack;
                base.defense += a.defense;
            } else {
                let a = pick_affix(&affixes.suffixes, rng);
                base.suffix = Some(a.name.clone());
                base.attack += a.attack;
                base.defense += a.defense;
            }
        }
        Rarity::Rare => {
            let p = pick_affix(&affixes.prefixes, rng);
            base.prefix = Some(p.name.clone());
            base.attack += p.attack;
            base.defense += p.defense;
            let s = pick_affix(&affixes.suffixes, rng);
            base.suffix = Some(s.name.clone());
            base.attack += s.attack;
            base.defense += s.defense;
        }
        Rarity::VeryRare => {
            let upper_pre = &affixes.prefixes[affixes.prefixes.len() / 2..];
            let upper_suf = &affixes.suffixes[affixes.suffixes.len() / 2..];
            let p = pick_affix(upper_pre, rng);
            base.prefix = Some(p.name.clone());
            base.attack += p.attack;
            base.defense += p.defense;
            let s = pick_affix(upper_suf, rng);
            base.suffix = Some(s.name.clone());
            base.attack += s.attack;
            base.defense += s.defense;
        }
    }

    base
}


#[cfg(test)]
mod tests {
    use super::*;

    /// Goods are worth more where they're scarce, and never less than base at
    /// home. A merchant paying under base for local goods would make selling
    /// anything where you found it feel like a punishment.
    #[test]
    fn goods_are_dearer_away_from_home() {
        assert_eq!(regional_pct(Origin::Imported, true), 100, "imports at the port are par");
        assert!(regional_pct(Origin::Imported, false) > 100, "imports should be dear inland");
        assert_eq!(regional_pct(Origin::Local, false), 100, "local goods inland are par");
        assert!(regional_pct(Origin::Local, true) > 100, "local goods should be dear at the port");
        for at_port in [true, false] {
            assert_eq!(regional_pct(Origin::Neutral, at_port), 100, "neutral goods never shift");
            assert!(regional_pct(Origin::Imported, at_port) >= 100);
            assert!(regional_pct(Origin::Local, at_port) >= 100);
        }
    }

    /// The margin is deliberately tuned so hauling loses money at Drusus's 50%
    /// and turns a profit at Aemilia's 80%. Building the granary is what opens
    /// the trade route — that link is the whole point, and it's a numeric
    /// relationship nothing else would catch if it drifted.
    #[test]
    fn hauling_pays_only_once_the_granary_is_built() {
        let mail = Item {
            name: "Gaulish mail".into(),
            slot: None,
            price: 120,
            attack: 0,
            defense: 0,
            rarity: Rarity::Mundane,
            prefix: None,
            suffix: None,
            origin: Origin::Imported,
            restores: 0,
            restores_mp: 0,
        };

        let bought_at_port = mail.regional_price(true);
        assert_eq!(bought_at_port, 120, "imports should be at par on the dock");

        let drusus = mail.regional_sale_value(50, false);
        let aemilia = mail.regional_sale_value(80, false);

        assert!(
            drusus < bought_at_port,
            "hauling turns a profit at Drusus's 50% ({drusus}g vs {bought_at_port}g) — \
             the granary stops being the thing that opens the trade route"
        );
        assert!(
            aemilia > bought_at_port,
            "hauling loses money even at Aemilia's 80% ({aemilia}g vs {bought_at_port}g) — \
             building the granary bought the player nothing"
        );
    }

    /// No buy-and-resell-in-place may ever turn a profit, or the optimal play
    /// is a loop with no travel in it and the trade route is decoration.
    ///
    /// Note the realistic path for local goods isn't buying them at all — they
    /// come off monsters. The guard here is against the degenerate case.
    #[test]
    fn buying_and_reselling_on_the_spot_always_loses() {
        let mk = |price, origin| Item {
            name: "test".into(),
            slot: None,
            price,
            attack: 0,
            defense: 0,
            rarity: Rarity::Mundane,
            prefix: None,
            suffix: None,
            origin,
            restores: 0,
            restores_mp: 0,
        };
        // (item, where you are, best buyer rate available there)
        let cases = [
            (mk(120, Origin::Imported), true, 60),   // import on the dock -> Helvia
            (mk(35, Origin::Neutral), false, 80),    // mundane inland -> Aemilia
            (mk(35, Origin::Local), false, 80),      // local inland -> Aemilia
            (mk(35, Origin::Local), true, 60),       // local at port -> Helvia
        ];
        for (item, at_port, rate) in cases {
            let paid = item.regional_price(at_port);
            let back = item.regional_sale_value(rate, at_port);
            assert!(
                back < paid,
                "buying at {paid}g and reselling on the spot returns {back}g — a money loop"
            );
        }
    }

    /// Carrying loot to the far market has to beat dumping it where you found
    /// it, or there's no reason to ever put anything in a pack.
    #[test]
    fn carrying_loot_to_the_far_market_beats_selling_it_where_it_dropped() {
        let rune = Item {
            name: "Rune of Strength".into(),
            slot: None,
            price: 35,
            attack: 0,
            defense: 0,
            rarity: Rarity::Mundane,
            prefix: None,
            suffix: None,
            origin: Origin::Local,
            restores: 0,
            restores_mp: 0,
        };
        let dumped_inland = rune.regional_sale_value(50, false); // Drusus, where it dropped
        let carried_to_port = rune.regional_sale_value(60, true); // Helvia, two days east
        assert!(
            carried_to_port > dumped_inland,
            "carrying it to the port pays {carried_to_port}g against {dumped_inland}g at home — \
             the walk has to be worth something"
        );
    }
}
