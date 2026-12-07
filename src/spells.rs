use serde::{Deserialize, Serialize};

/// Spheres of magic.
///
/// The gods come in **paired Righteous/Sinister aspects**, twelve of each,
/// so magic and alignment aren't two systems, they're one. A
/// sphere is learned from somebody, and who will teach you depends on how you
/// carry yourself. `Holy` and `Shadow` are the first pair: the same reach into
/// the same power from opposite ends, and no character walks both roads.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Sphere {
    Healing,
    /// Taught at the temple, to those the temple recognises.
    Holy,
    /// Taught on the road, by women who don't keep a temple.
    Shadow,
}

impl Sphere {
    pub fn label(self) -> &'static str {
        match self {
            Sphere::Healing => "Healing",
            Sphere::Holy => "Holy",
            Sphere::Shadow => "Shadow",
        }
    }

    /// The opposing aspect, where one exists. Healing sits outside the pairing —
    /// mending a body is neither open nor secret, which is why everyone starts
    /// with it.
    pub fn opposed(self) -> Option<Sphere> {
        match self {
            Sphere::Holy => Some(Sphere::Shadow),
            Sphere::Shadow => Some(Sphere::Holy),
            Sphere::Healing => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum SpellEffect {
    Heal { amount: i32 },
    HealFull,
    /// Strike the nearest hostile within `range` tiles for `amount`.
    ///
    /// Reach is the whole point: combat is otherwise bump-only, so a spell that
    /// hits something you aren't standing next to is a genuinely different
    /// tactic rather than a more expensive sword.
    Strike { amount: i32, range: i32 },
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Spell {
    pub name: String,
    pub sphere: Sphere,
    pub mp_cost: i32,
    pub effect: SpellEffect,
}

impl Spell {
    pub fn description(&self) -> String {
        match self.effect {
            SpellEffect::Heal { amount } => format!("Restore {amount} HP"),
            SpellEffect::HealFull => "Restore full HP".to_string(),
            SpellEffect::Strike { amount, range } => {
                format!("{amount} damage at up to {range} tiles")
            }
        }
    }
}

/// What a rank in a sphere hands you.
#[derive(Clone, Deserialize)]
pub enum Grant {
    Spell(String),
    Attack(i32),
    Defense(i32),
    MaxHp(i32),
    MaxMp(i32),
    /// SETS the sneak rank rather than adding to it, so a later rank upgrades
    /// the same ability instead of stacking a second copy of it.
    Sneak(i32),
    /// SETS the influence rank. Same reasoning.
    Influence(i32),
    /// The capstone. At the far end of either road you can pass as the other.
    Disguise,
}

#[derive(Clone, Deserialize)]
pub struct SphereRank {
    pub rank: i32,
    pub title: String,
    pub grant: Grant,
    pub note: String,
}

#[derive(Deserialize)]
pub struct SphereLadders {
    pub holy: Vec<SphereRank>,
    pub shadow: Vec<SphereRank>,
    pub devotion_per_rank: i32,
}

impl SphereLadders {
    pub fn for_sphere(&self, sphere: Sphere) -> &[SphereRank] {
        match sphere {
            Sphere::Holy => &self.holy,
            Sphere::Shadow => &self.shadow,
            Sphere::Healing => &[],
        }
    }
}

pub fn load_spheres() -> SphereLadders {
    let s = include_str!("../data/spheres.ron");
    let l: SphereLadders = ron::from_str(s).expect("failed to parse data/spheres.ron");
    assert!(l.devotion_per_rank > 0, "devotion_per_rank must be positive");
    for (name, ladder) in [("holy", &l.holy), ("shadow", &l.shadow)] {
        assert_eq!(ladder.len(), 12, "{name} ladder should have 12 ranks");
        for (i, r) in ladder.iter().enumerate() {
            assert_eq!(r.rank, i as i32 + 1, "{name} ranks must be numbered 1..12 in order");
        }
    }
    l
}

/// Every spell in the game, loaded from data/spells.ron.
#[derive(Deserialize)]
pub struct SpellTable {
    /// What every character knows from the start.
    pub starting: Vec<Spell>,
    /// Taught by Father Tiberius to the visibly pious.
    pub holy: Vec<Spell>,
    /// Offered by the witches on the road to those who already keep secrets.
    pub shadow: Vec<Spell>,
}

pub fn load_spells() -> SpellTable {
    let s = include_str!("../data/spells.ron");
    let t: SpellTable = ron::from_str(s).expect("failed to parse data/spells.ron");
    assert!(!t.starting.is_empty(), "no starting spells defined");
    assert!(!t.holy.is_empty() && !t.shadow.is_empty(), "a sphere pair is empty");
    t
}

pub fn starting_spells() -> Vec<Spell> {
    load_spells().starting
}


#[cfg(test)]
mod tests {
    use super::*;

    /// Both ladders run twelve ranks, numbered in order, and every spell they
    /// hand out has to exist. A dangling name means a player reaches a rank and
    /// is told they learned "nothing you can put a name to".
    #[test]
    fn both_ladders_are_twelve_ranks_of_real_grants() {
        let ladders = load_spheres();
        let spells = load_spells();
        let known: Vec<&str> = spells
            .holy
            .iter()
            .chain(spells.shadow.iter())
            .chain(spells.starting.iter())
            .map(|s| s.name.as_str())
            .collect();

        for (name, ladder) in [("holy", &ladders.holy), ("shadow", &ladders.shadow)] {
            assert_eq!(ladder.len(), 12, "{name} is not twelve ranks");
            for (i, r) in ladder.iter().enumerate() {
                assert_eq!(r.rank, i as i32 + 1);
                assert!(!r.title.is_empty(), "{name} rank {} has no title", r.rank);
                assert!(!r.note.is_empty(), "{name} rank {} has no flavour", r.rank);
                if let Grant::Spell(sp) = &r.grant {
                    assert!(
                        known.contains(&sp.as_str()),
                        "{name} rank {} grants '{sp}', which is not in data/spells.ron",
                        r.rank
                    );
                }
            }
            // The capstone sits at the top of both, per Mike's paired design.
            assert!(
                matches!(ladder[11].grant, Grant::Disguise),
                "{name} rank 12 should be the Ambivalent Disguise"
            );
        }
    }

    /// Upgradable abilities must *set* their rank, not stack — otherwise
    /// Softfoot at 2 and Ghostfoot at 6 are two abilities rather than one that
    /// deepened, which is the thing that makes a twelve-rank ladder interesting.
    #[test]
    fn repeated_abilities_climb_rather_than_stack() {
        let ladders = load_spheres();
        let sneaks: Vec<i32> = ladders
            .shadow
            .iter()
            .filter_map(|r| match r.grant {
                Grant::Sneak(n) => Some(n),
                _ => None,
            })
            .collect();
        assert!(sneaks.len() >= 2, "Shadow should deepen Sneak more than once");
        assert!(
            sneaks.windows(2).all(|w| w[1] > w[0]),
            "Sneak ranks must increase down the ladder: {sneaks:?}"
        );

        let infl: Vec<i32> = ladders
            .shadow
            .iter()
            .filter_map(|r| match r.grant {
                Grant::Influence(n) => Some(n),
                _ => None,
            })
            .collect();
        assert!(infl.windows(2).all(|w| w[1] > w[0]), "Influence must climb: {infl:?}");
    }

    /// A rank every couple of seasons, not every couple of minutes. Twelve
    /// ranks should be most of a long run.
    #[test]
    fn the_ladder_is_paced_as_an_arc() {
        let l = load_spheres();
        let acts_to_max = l.devotion_per_rank * 12;
        assert!(
            (48..=200).contains(&acts_to_max),
            "{acts_to_max} qualifying acts to reach rank 12 — that's a grind or a giveaway"
        );
    }
}
