use bracket_lib::prelude::RandomNumberGenerator;
use serde::Deserialize;
use std::collections::HashMap;

use crate::items::Item;
use crate::save::{RumgaggerReward, SeasonalEvent};

/// Tuned for fast event cadence at this scale. A "season" is a week's vibe.
/// Bump higher when the world has more content per season to absorb attention.
pub const SEASON_LENGTH: i32 = 7;
pub const YEAR_LENGTH: i32 = SEASON_LENGTH * 4;

#[derive(Clone, Deserialize)]
pub struct Tale {
    pub pitch: String,
    pub cache_pos: (i32, i32),
    pub truth: String,
    pub lie: String,
}

pub fn load_tales() -> Vec<Tale> {
    let s = include_str!("../data/tales.ron");
    ron::from_str(s).expect("failed to parse data/tales.ron")
}

pub fn pick_rumgagger_reward(
    rng: &mut RandomNumberGenerator,
    items: &HashMap<String, Item>,
) -> RumgaggerReward {
    let roll = rng.range(0, 100);
    let pick = |pool: &[&str], rng: &mut RandomNumberGenerator| -> Item {
        let key = pool[rng.range(0, pool.len() as i32) as usize];
        items
            .get(key)
            .cloned()
            .unwrap_or_else(|| panic!("rumgagger reward: unknown item key {}", key))
    };
    if roll < 50 {
        RumgaggerReward::Component(pick(&["wolf_fang", "brimstone"], rng))
    } else if roll < 85 {
        let amount = rng.range(10, 31);
        RumgaggerReward::Gold(amount)
    } else {
        RumgaggerReward::Component(pick(
            &["cut_ruby", "moonstone", "rune_of_strength"],
            rng,
        ))
    }
}

pub fn season_for_day(day: i32) -> &'static str {
    let seasonal = ((day.rem_euclid(YEAR_LENGTH)) / SEASON_LENGTH).max(0);
    match seasonal {
        0 => "Spring",
        1 => "Summer",
        2 => "Autumn",
        _ => "Winter",
    }
}

pub fn year_for_day(day: i32) -> i32 {
    100 + day.div_euclid(YEAR_LENGTH)
}

pub fn event_tag(event: SeasonalEvent) -> &'static str {
    match event {
        SeasonalEvent::None => "",
        SeasonalEvent::Theft => " [thief]",
        SeasonalEvent::Plague => " [plague]",
        SeasonalEvent::BountifulHarvest => " [bounty]",
        SeasonalEvent::TravellingMerchant => " [merchant]",
        SeasonalEvent::WolvesMigrate => " [wolves]",
    }
}

pub fn event_description(event: SeasonalEvent) -> &'static str {
    match event {
        SeasonalEvent::None => "",
        SeasonalEvent::Theft => "thieves work the streets",
        SeasonalEvent::Plague => "a plague closes the shops",
        SeasonalEvent::BountifulHarvest => "a bountiful harvest brings good prices",
        SeasonalEvent::TravellingMerchant => "a travelling merchant comes from Ostia",
        SeasonalEvent::WolvesMigrate => "wolves wander the streets",
    }
}

/// How many nights before the first season task (the migrating wolves that
/// open the road to Ostia) comes down on Vicus.
///
/// Deliberately *not* a full season. A new player has no way to know that
/// resting is progression, so making them sleep seven nights on a hunch is a
/// dead end — most will never find Ostia at all. Three to five nights is long
/// enough to feel like time passing and short enough that a player poking at
/// the inn stumbles into it.
///
/// Weighted toward four so the pacing is predictable without being fixed.
/// Where the player sits on the Righteous/Sinister axis.
///
/// Sinister isn't necessarily evil, just secret. This is deliberately **not** a morality meter. It
/// tracks whether you operate in the open, under the sanction of temple and
/// magistrate, or in the parts of the world that don't keep records.
///
/// Clamped to [-100, 100]. Starts at 0: you arrive in Vicus owing nobody an
/// explanation.
pub const ALIGNMENT_MIN: i32 = -100;
pub const ALIGNMENT_MAX: i32 = 100;

/// How the world reads you at a glance. Shown in the status bar.
pub fn standing_name(alignment: i32) -> &'static str {
    match alignment {
        a if a >= 60 => "Consecrated",
        a if a >= 25 => "Righteous",
        a if a > -25 => "Unsworn",
        a if a > -60 => "Sinister",
        _ => "Hidden",
    }
}

/// True once the player is far enough into secrecy that people who deal in it
/// will recognise their own. Track B's fence will gate on this.
pub fn is_notably_sinister(alignment: i32) -> bool {
    alignment <= -25
}

/// True once the player is publicly, visibly pious — the temple's kind of
/// person, and the magistrate's.
pub fn is_notably_righteous(alignment: i32) -> bool {
    alignment >= 25
}

pub fn roll_first_task_day(rng: &mut RandomNumberGenerator) -> i32 {
    match rng.range(0, 100) {
        0..=29 => 3,
        30..=79 => 4,
        _ => 5,
    }
}

pub fn roll_seasonal_event(rng: &mut RandomNumberGenerator) -> SeasonalEvent {
    let r = rng.range(0, 100);
    match r {
        0..=9 => SeasonalEvent::Theft,
        10..=19 => SeasonalEvent::Plague,
        20..=29 => SeasonalEvent::BountifulHarvest,
        30..=39 => SeasonalEvent::TravellingMerchant,
        40..=49 => SeasonalEvent::WolvesMigrate,
        _ => SeasonalEvent::None,
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    /// The first-task day gates the entire road to Ostia. If it ever rolls
    /// outside 3-5 the opening pacing breaks — 0 would fire the wolves on the
    /// first night before the player has met anyone, and a large value puts us
    /// back in the "seven unprompted rests" hole this replaced.
    #[test]
    fn first_task_day_stays_in_the_intended_window() {
        let mut rng = RandomNumberGenerator::new();
        let mut seen = [0u32; 6];
        for _ in 0..2000 {
            let d = roll_first_task_day(&mut rng);
            assert!((3..=5).contains(&d), "rolled {d}, outside 3..=5");
            seen[d as usize] += 1;
        }
        // All three outcomes should actually occur, and 4 should dominate.
        assert!(seen[3] > 0 && seen[4] > 0 && seen[5] > 0, "a bucket never hit");
        assert!(
            seen[4] > seen[3] && seen[4] > seen[5],
            "4 should be the most common: {seen:?}"
        );
    }

    /// Seasons stay seven days regardless of the first-task roll — the two are
    /// decoupled on purpose so the date in the status bar stays honest.
    #[test]
    fn season_boundaries_are_unaffected_by_the_first_task() {
        assert_eq!(season_for_day(0), "Spring");
        assert_eq!(season_for_day(6), "Spring");
        assert_eq!(season_for_day(7), "Summer");
        assert_eq!(season_for_day(14), "Autumn");
        assert_eq!(season_for_day(21), "Winter");
        assert_eq!(season_for_day(28), "Spring");
    }
}
