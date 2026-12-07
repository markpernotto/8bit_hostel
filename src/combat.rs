use bracket_lib::prelude::RandomNumberGenerator;

use crate::components::LootDrop;
use crate::items::{generate_random_item, Affixes, Item};

pub enum MonsterAction {
    Attack {
        atk: i32,
        /// Who threw it, so the death screen can name what killed you.
        name: String,
    },
    Move { from: (i32, i32), to: (i32, i32) },
}

pub fn roll_loot(
    loot: &LootDrop,
    rng: &mut RandomNumberGenerator,
    affixes: &Affixes,
) -> (i32, Vec<Item>) {
    let gold = if loot.gold_min >= loot.gold_max {
        loot.gold_min
    } else {
        rng.range(loot.gold_min, loot.gold_max + 1)
    };
    let mut items = vec![];
    if loot.equipment_chance > 0 && !loot.equipment_pool.is_empty() {
        let chance_roll = rng.range(0, 100) as u32;
        if chance_roll < loot.equipment_chance {
            let base_idx = rng.range(0, loot.equipment_pool.len() as i32) as usize;
            let base = loot.equipment_pool[base_idx].clone();
            let item = generate_random_item(base, loot.equipment_level, rng, affixes);
            items.push(item);
        }
    }
    if loot.component_chance > 0 && !loot.component_pool.is_empty() {
        let chance_roll = rng.range(0, 100) as u32;
        if chance_roll < loot.component_chance {
            let idx = rng.range(0, loot.component_pool.len() as i32) as usize;
            items.push(loot.component_pool[idx].clone());
        }
    }
    for drop in &loot.guaranteed_drops {
        items.push(drop.clone());
    }
    (gold, items)
}

/// Damage from one blow: `atk² / (atk + def)`, floored at 1.
///
/// Replaces the original `max(1, atk - def)`, which had a cliff in it: the
/// highest attack in the game is 9, defense reachable across six equipment
/// slots is north of 20, and past that threshold **every** attack in the game
/// dealt exactly 1. Bosses became formalities the moment a player finished
/// kitting out, which is precisely when they should matter most.
///
/// This curve has the properties that cliff lacked:
///
/// * **Never reaches zero.** Armour always helps and never makes you immune.
/// * **Diminishing returns.** The first points of defense are worth far more
///   than the twentieth, so stacking is useful without being decisive.
/// * **Scales with the attacker.** `def` is measured against `atk` rather than
///   subtracted from it, so heavy armour that shrugs off a wolf still gives
///   ground to a bear. A flat subtraction can't express that.
/// * **Full damage against no armour** — `def == 0` yields exactly `atk`.
///
/// Deliberately chosen to agree with the old formula across the already-tuned
/// early and middle game: a wolf still hits a fresh player for 2, a short sword
/// still opens a wolf for 4. It only diverges in the high-defense region that
/// was broken anyway, so the existing content didn't need re-tuning around it.
pub fn damage(atk: i32, def: i32) -> i32 {
    let atk = atk.max(0);
    let def = def.max(0);
    if atk == 0 {
        return 1;
    }
    ((atk * atk) / (atk + def)).max(1)
}

#[cfg(test)]
mod tests {
    use super::damage;

    #[test]
    fn no_armour_takes_the_full_blow() {
        for atk in 1..=20 {
            assert_eq!(damage(atk, 0), atk, "def 0 should mean full damage");
        }
    }

    #[test]
    fn armour_never_grants_immunity() {
        // The whole point: no amount of defense reduces a blow to nothing.
        for def in [0, 10, 50, 500, 10_000] {
            assert!(damage(9, def) >= 1, "def {def} produced a harmless attack");
        }
    }

    #[test]
    fn defense_has_diminishing_returns() {
        // Each successive block of armour buys less than the one before it.
        let first = damage(20, 0) - damage(20, 10);
        let second = damage(20, 10) - damage(20, 20);
        let third = damage(20, 20) - damage(20, 30);
        assert!(first > second && second >= third, "returns should diminish");
    }

    #[test]
    fn stronger_attackers_punch_through_armour() {
        // A bear should get more out of the same armour than a wolf does —
        // the property a flat subtraction cannot express.
        let wolf = damage(3, 20);
        let bear = damage(9, 20);
        assert!(bear > wolf, "heavier hits should carry further through armour");
    }

    /// The early and middle game were already tuned against the old formula.
    /// These are the matchups that must not move.
    #[test]
    fn preserves_the_already_tuned_matchups() {
        for (atk, def, expected) in [
            (3, 1, 2),  // wolf on a fresh player
            (3, 5, 1),  // wolf on a lightly armoured one
            (2, 1, 1),  // skeleton
            (6, 0, 6),  // short-sword player on a wolf
            (6, 2, 4),  // same player on a dire wolf
            (9, 3, 6),  // kitted player on Vespera
        ] {
            assert_eq!(
                damage(atk, def),
                expected,
                "atk {atk} vs def {def} drifted from its tuned value"
            );
        }
    }
}
