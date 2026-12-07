//! Sound-effect playback.
//!
//! bracket-lib has no audio API at all, so this is the one subsystem the engine
//! doesn't provide — it's built on `rodio` instead.
//!
//! The design goal is that *data* decides which sound plays for which event.
//! `data/sfx.ron` maps an event key (`"enemy_defeated"`) to a file and volume;
//! game code just calls `audio::play(audio::ENEMY_DEFEATED)` and never names a
//! filename. Adding a sound to an event that's already hooked is a one-line RON
//! edit. Adding a *new* event is a one-line RON edit plus a one-line call.
//!
//! `play` is a free function taking `&str` — deliberately not a method on
//! `State`. That means it borrows nothing and can be dropped anywhere,
//! including inside a `hecs` query borrow, without fighting the borrow checker.
//!
//! Nothing here ever panics at runtime: no audio device, an unmapped event key,
//! or an undecodable file all degrade to silence. The one exception is a
//! malformed `data/sfx.ron`, which panics like every other content file
//! (see `entities.rs`) because that's a genuine authoring bug, not an
//! environmental one.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use rodio::Source;
use serde::Deserialize;

// --- Canonical event keys ---
//
// Call sites use these constants rather than bare string literals, so a typo is
// a compile error and a rename has one home. The *binding* (which file, at what
// volume) still lives entirely in data/sfx.ron.
//
// A const with no entry in sfx.ron is harmless — play() just does nothing. So
// these can be declared ahead of the sounds actually existing, as a target list
// for whoever is making them.

/// Player killed a hostile.
pub const ENEMY_DEFEATED: &str = "enemy_defeated";
/// Player's HP hit zero. Takes priority over `ENEMY_DEFEATED` when the player
/// and the enemy kill each other in the same turn — see `State::resolve_turn_audio`.
pub const PLAYER_DEFEATED: &str = "player_defeated";
/// A major story milestone landed: the Ostia gate opened, or Cornelia fell.
/// Both happen on a kill turn, so this also outranks `ENEMY_DEFEATED`.
pub const TRIUMPH: &str = "triumph";
/// A forge recipe completed.
pub const FORGE_SUCCESS: &str = "forge_success";
/// The Heal spell was cast. Per-spell rather than one generic cast cue.
pub const CAST_HEAL: &str = "cast_heal";
/// The full-heal spell was cast.
pub const CAST_HEAL_FULL: &str = "cast_heal_full";
/// Player collected an item from a Rumgagger tale cache — the game's only
/// "walk onto a spot and find something" moment. Deliberately not fired for
/// monster loot, which would collide with `ENEMY_DEFEATED` on the same turn.
pub const ITEM_ACQUIRED: &str = "item_acquired";
/// A dialogue box was advanced or dismissed.
pub const MENU_SELECT: &str = "menu_select";
/// A deliberate action was refused: can't afford it, not enough MP, missing
/// forge components, an unequippable item, or an out-of-range menu number.
/// Without this, a refusal is indistinguishable from a dead key.
pub const ACTION_REFUSED: &str = "action_refused";
/// Gold changed hands — a shop purchase, a pawnbroker sale, or a drink bought.
pub const COIN: &str = "coin";
/// Player's HP crossed below a quarter of maximum. Fires once per crossing and
/// re-arms once they heal back above it, so it warns rather than nags.
pub const LOW_HEALTH: &str = "low_health";
/// A Rumgagger tale turned out to be bait and an ambush sprang.
pub const AMBUSH: &str = "ambush";
/// Slept at the inn: HP and MP restored, a day passes.
pub const INN_REST: &str = "inn_rest";
/// Player crossed between maps.
pub const MAP_TRANSITION: &str = "map_transition";
/// Player equipped or swapped a piece of gear.
pub const EQUIP: &str = "equip";
/// A blow landed and the fight goes on — nobody died, no warning fired. Lowest
/// priority of all, so it's the sound of an ordinary exchange and never masks
/// a kill, a death, or a low-health warning.
pub const FIGHT: &str = "fight";

// --- Embedded sound bytes ---
//
// Sounds are embedded at compile time, matching the tile atlas (lib.rs) and the
// RON content files (entities.rs): one binary, no filesystem, no working-directory
// assumptions, and content can never drift out of sync with the build.
//
// The trade-off is that a *new file* needs a line here as well as one in
// data/sfx.ron. Swapping the audio for an already-listed file is just a rebuild.

/// Pairs each filename with its bytes so adding a sound is one line instead of
/// repeating the path twice. `include_bytes!` resolves relative to this file, so
/// a name listed here with no matching file is a compile error rather than a
/// runtime surprise. The `as &[u8]` unsizes each fixed-length array so the
/// entries share one type.
macro_rules! embed_sfx {
    ($($file:literal),* $(,)?) => {
        &[$(($file, include_bytes!(concat!("../assets/sfx/", $file)) as &[u8])),*]
    };
}

static EMBEDDED: &[(&str, &[u8])] = embed_sfx![
    "enemy_defeated.wav",
    "player_defeated.wav",
    "triumph.wav",
    "forge_success.wav",
    "cast_heal.wav",
    "cast_heal_full.wav",
    "item_acquired.wav",
    "menu_select.wav",
    "action_refused.wav",
    "coin.wav",
    "low_health.wav",
    "ambush.wav",
    "inn_rest.wav",
    "map_transition.wav",
    "equip.wav",
    "fight.wav",
];

/// One playable sound, ready to hand to the mixer.
struct Clip {
    /// The whole undecoded file. Decoding happens lazily on rodio's mixer thread
    /// at play time, so cloning this Arc costs a refcount bump, not a memcpy.
    bytes: Arc<[u8]>,
    volume: f32,
}

struct Bank {
    /// `Mixer` is `Clone` over an `Arc` and is `Send + Sync`, which is the whole
    /// reason this struct can live in a `static`. The device handle it came from
    /// is neither — see `init`.
    mixer: rodio::mixer::Mixer,
    clips: HashMap<String, Clip>,
}

/// Mirrors `render::REGISTRY`. The inner `Option` distinguishes "not initialized
/// yet" (`None` from `get()`) from "initialized, but this machine has no audio
/// device" (`Some(None)`) — the latter is a perfectly playable game, just silent.
static BANK: OnceLock<Option<Bank>> = OnceLock::new();

/// Kept out of `Bank` so that mute still works (and still renders its indicator)
/// on a machine with no audio device at all.
static MUTED: AtomicBool = AtomicBool::new(false);

/// One entry in data/sfx.ron.
#[derive(Deserialize)]
struct SfxDef {
    file: String,
    // NOT a bare #[serde(default)] like the rest of the codebase uses: for f32
    // that yields 0.0, which is silence. Every clip omitting `volume` would
    // load fine and play nothing.
    #[serde(default = "default_volume")]
    volume: f32,
}

fn default_volume() -> f32 {
    1.0
}

/// Open the default audio device and load the sound bank. Call once at startup,
/// next to `render::load()`.
///
/// Never panics on device trouble: with no output device (headless, CI, a
/// stripped remote session) every later `play` is a no-op and the game is
/// entirely playable.
pub fn init() {
    let bank = match rodio::DeviceSinkBuilder::open_default_sink() {
        Ok(device) => {
            // Deliberate leak — do NOT "fix" this.
            //
            // This handle owns the OS audio callback; dropping it stops all
            // playback instantly and *silently*, with every subsequent call
            // still returning Ok. Its correct lifetime is the whole process,
            // and it's !Send/!Sync so it can't be stored in a static. Leaking
            // it is the honest expression of "this lives until exit".
            let device: &'static rodio::MixerDeviceSink = Box::leak(Box::new(device));
            let mixer = device.mixer().clone();
            Some(Bank {
                mixer,
                clips: load_clips(),
            })
        }
        Err(e) => {
            eprintln!("audio: no output device ({e}) — running silent");
            None
        }
    };

    // Not `.expect(...)` as render::load does: a panic in *audio* setup would be
    // an absurd way to lose a game session, and this keeps init idempotent.
    let _ = BANK.set(bank);
}

/// Parse data/sfx.ron, resolve each entry against the embedded bytes, and
/// verify every clip actually decodes.
fn load_clips() -> HashMap<String, Clip> {
    let s = include_str!("../data/sfx.ron");
    let defs: HashMap<String, SfxDef> =
        ron::from_str(s).expect("failed to parse data/sfx.ron");

    let mut clips = HashMap::new();
    for (key, def) in defs {
        let Some(bytes) = embedded_bytes(&def.file) else {
            eprintln!(
                "audio: '{}' is mapped to '{}', which isn't in audio::EMBEDDED \
                 — that event will be silent",
                key, def.file
            );
            continue;
        };

        // Probe-decode now rather than discovering the problem as mysterious
        // silence mid-game. Costs one sample per clip at startup.
        match rodio::Decoder::new(Cursor::new(bytes.clone())) {
            Ok(mut decoder) => {
                if decoder.next().is_none() {
                    eprintln!(
                        "audio: '{}' decoded but produced no samples — '{}' will be silent",
                        def.file, key
                    );
                    continue;
                }
            }
            Err(e) => {
                eprintln!(
                    "audio: '{}' is not decodable ({e}) — '{}' will be silent. \
                     Expected PCM wav; ADPCM and mu-law aren't supported.",
                    def.file, key
                );
                continue;
            }
        }

        clips.insert(
            key,
            Clip {
                bytes,
                volume: def.volume,
            },
        );
    }

    let mut loaded: Vec<&str> = clips.keys().map(String::as_str).collect();
    loaded.sort_unstable();
    eprintln!(
        "audio: loaded {} sfx clip(s): {}",
        loaded.len(),
        loaded.join(", ")
    );

    clips
}

fn embedded_bytes(file: &str) -> Option<Arc<[u8]>> {
    EMBEDDED
        .iter()
        .find(|(name, _)| *name == file)
        .map(|(_, bytes)| Arc::from(*bytes))
}

/// Play the sound bound to `key` in data/sfx.ron.
///
/// Fire and forget: non-blocking, returns nothing, takes no `self`, and never
/// panics. An unknown key, a missing file, being muted, or having no audio
/// device all mean "do nothing" — so this is safe to drop into any call site,
/// including inside an ECS query borrow.
pub fn play(key: &str) {
    if MUTED.load(Ordering::Relaxed) {
        return;
    }
    let Some(Some(bank)) = BANK.get() else { return };
    let Some(clip) = bank.clips.get(key) else { return };

    // Cursor<Arc<[u8]>> satisfies Decoder's `Read + Seek + Send + Sync + 'static`.
    // This only parses the header; the samples are decoded on the mixer thread
    // as it pulls, so the cost here is microseconds on the render thread.
    if let Ok(source) = rodio::Decoder::new(Cursor::new(clip.bytes.clone())) {
        bank.mixer.add(source.amplify(clip.volume));
    }
}

/// Flip global mute. Returns the new state (`true` == muted).
pub fn toggle_mute() -> bool {
    !MUTED.fetch_xor(true, Ordering::Relaxed)
}

/// Whether sound effects are currently muted.
pub fn is_muted() -> bool {
    MUTED.load(Ordering::Relaxed)
}
