#!/usr/bin/env bash
# Generate an HTML contact sheet for the extracted .tsp tiles.
# Assumes ./extracted/{schwalke,newchars}/ contain the per-tile PNGs from tsp-extract.
# Writes ./curation.html (alongside this script). Open in a browser to curate.
#
# Usage: ./contact-sheet.sh
#        (run from this directory)
#
# To regenerate the extracted tiles first (if /tmp got wiped or you've never run it):
#   for f in schwalke newchars; do
#     ./target/release/tsp-extract ../../design/added_trove/tiles/${f}.tsp ./extracted/$(echo ${f} | tr A-Z a-z)
#   done

set -euo pipefail

cd "$(dirname "$0")"
OUT=curation.html

cat > "$OUT" <<'HTML_HEAD'
<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>Hostel — Mike's Tile Curation Sheet</title>
  <style>
    :root { color-scheme: dark; --bg: #1a1a1a; --fg: #e0e0e0; --muted: #888; --accent: #f0c060; --card: #252525; --border: #333; }
    * { box-sizing: border-box; }
    body { background: var(--bg); color: var(--fg); font: 14px/1.4 system-ui, sans-serif; margin: 0; padding: 24px; }
    h1 { color: var(--accent); margin: 0 0 4px; font-size: 22px; }
    .sub { color: var(--muted); margin-bottom: 24px; }
    h2 { color: var(--accent); border-bottom: 1px solid var(--border); padding-bottom: 6px; margin: 32px 0 4px; font-size: 18px; }
    h2 .meta { color: var(--muted); font-size: 13px; font-weight: normal; margin-left: 8px; }
    .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(140px, 1fr)); gap: 12px; margin-top: 12px; }
    .tile { background: var(--card); border: 1px solid var(--border); border-radius: 6px; padding: 8px; text-align: center; font-size: 11px; color: var(--muted); cursor: pointer; user-select: none; transition: border-color 120ms; }
    .tile:hover { border-color: var(--accent); }
    .tile.tagged { border-color: var(--accent); background: #2a2418; }
    .tile img { image-rendering: pixelated; image-rendering: crisp-edges; width: 128px; height: 128px; display: block; margin: 0 auto 6px; background: repeating-conic-gradient(#333 0% 25%, #2a2a2a 0% 50%) 50% / 16px 16px; }
    .tile .idx { color: var(--fg); font-family: ui-monospace, monospace; }
    .tile .ref { font-size: 10px; color: var(--muted); margin-top: 2px; }
    .tile .tag { display: block; margin-top: 6px; padding: 4px; font-size: 11px; background: #111; color: var(--accent); border: 1px solid var(--border); border-radius: 4px; width: 100%; text-align: center; font-family: ui-monospace, monospace; }
    .tile .tag:focus { outline: 1px solid var(--accent); }
    .toolbar { position: sticky; top: 0; background: var(--bg); padding: 12px 0; margin-bottom: 12px; border-bottom: 1px solid var(--border); z-index: 10; display: flex; gap: 12px; align-items: center; flex-wrap: wrap; }
    .toolbar button { background: var(--card); color: var(--fg); border: 1px solid var(--border); border-radius: 4px; padding: 6px 12px; font: inherit; cursor: pointer; }
    .toolbar button:hover { border-color: var(--accent); }
    .toolbar .count { color: var(--muted); }
    .toolbar .count strong { color: var(--accent); }
    textarea#export { width: 100%; min-height: 200px; background: #111; color: var(--fg); border: 1px solid var(--border); border-radius: 4px; padding: 12px; font: 12px/1.5 ui-monospace, monospace; }
    .legend { color: var(--muted); font-size: 13px; line-height: 1.6; max-width: 800px; margin-bottom: 16px; }
    .legend code { background: var(--card); padding: 1px 5px; border-radius: 3px; color: var(--accent); }
    .cheatsheet { background: var(--card); border: 1px solid var(--border); border-radius: 6px; padding: 12px 16px 16px; margin-bottom: 24px; }
    .cheatsheet summary { cursor: pointer; color: var(--accent); padding: 4px 0; font-size: 14px; }
    .cs-cols { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 16px; margin-top: 12px; }
    .cs-col h3 { margin: 0 0 8px; font-size: 13px; color: var(--fg); border-bottom: 1px dotted var(--border); padding-bottom: 4px; }
    .keys { display: flex; flex-wrap: wrap; gap: 4px; }
    .k { display: inline-block; padding: 2px 6px; background: #111; border: 1px solid var(--border); border-radius: 3px; font: 11px/1.4 ui-monospace, monospace; color: var(--accent); cursor: pointer; user-select: all; }
    .k:hover { background: #2a2418; border-color: var(--accent); }
    .cs-note { color: var(--muted); font-size: 12px; margin-top: 10px; font-style: italic; min-height: 1.4em; }
    .cs-note.flash { color: var(--accent); font-style: normal; }
  </style>
</head>
<body>
<h1>Mike's Tile Curation Sheet</h1>
<div class="sub">305 tiles extracted from <code>schwalke.tsp</code> and <code>newchars.tsp</code> via tools/tsp-extract.</div>

<div class="legend">
  <p><strong>How to use:</strong> click any label below to copy that key, then click into a tile's text box and paste. The cheat sheet below lists every canonical key the game knows about (matching <code>data/monsters.ron</code>, <code>data/npcs.ron</code>, and the <code>TileType</code> enum in <code>src/map.rs</code>). Labels persist in localStorage. When done, click <strong>Export RON</strong> — paste the output into <code>data/sprites.ron</code>.</p>
  <p>Skip anything you don't want. Only labeled tiles end up in the curated set. ~30-35 well-chosen labels is enough for Phase 10.</p>
</div>

<details open class="cheatsheet">
  <summary><strong>Cheat sheet</strong> &mdash; click a key to copy it to your clipboard</summary>
  <div class="cs-cols">
    <div class="cs-col">
      <h3>Player + NPCs</h3>
      <div class="keys" data-group="characters">
        <span class="k" data-label="The player character">player</span>
        <span class="k" data-label="Peasant on Vicus road">npc_aulus</span>
        <span class="k" data-label="Peasant, secret necromancer">npc_cornelia</span>
        <span class="k" data-label="Innkeeper">npc_quintus</span>
        <span class="k" data-label="Weaponer">npc_marcus</span>
        <span class="k" data-label="Armorer">npc_lucius</span>
        <span class="k" data-label="Magicsmith / Forger">npc_sextus</span>
        <span class="k" data-label="Trader (buys loot)">npc_drusus</span>
        <span class="k" data-label="Drunk, rumor-monger">npc_rumgagger</span>
        <span class="k" data-label="Travelling merchant (seasonal)">npc_marcellus</span>
      </div>
    </div>
    <div class="cs-col">
      <h3>Monsters &amp; Boss Uniques</h3>
      <div class="keys" data-group="monsters">
        <span class="k" data-label="Common wolf">wolf</span>
        <span class="k" data-label="Bigger wolf, Wolf Den boss-level">dire_wolf</span>
        <span class="k" data-label="Crypts undead">skeleton</span>
        <span class="k" data-label="Crypts undead">zombie</span>
        <span class="k" data-label="Wraith boss, deep Crypts">vespera</span>
        <span class="k" data-label="Unique, palette-swap of dire_wolf">rax</span>
        <span class="k" data-label="Cornelia's evil necromancer form">cornelia_villain</span>
      </div>
    </div>
    <div class="cs-col">
      <h3>Terrain</h3>
      <div class="keys" data-group="terrain">
        <span class="k" data-label="Outdoor base">grass</span>
        <span class="k" data-label="Dirt/cobble road">street</span>
        <span class="k" data-label="Water (enum supported, unused for now)">water</span>
        <span class="k" data-label="Vicus' central well">well</span>
        <span class="k" data-label="Closed door">door_closed</span>
        <span class="k" data-label="Open door (future state)">door_open</span>
        <span class="k" data-label="Interior downward stairs">stairs_down</span>
        <span class="k" data-label="Interior upward stairs">stairs_up</span>
        <span class="k" data-label="Cave mouth / hole / exterior dungeon entry">dungeon_entrance</span>
      </div>
    </div>
    <div class="cs-col">
      <h3>Trees</h3>
      <div class="keys" data-group="trees">
        <span class="k" data-label="Regular/bushy tree (terrain types.rtf)">tree_bushy</span>
        <span class="k" data-label="Thin/flowering, cherry-blossom style (terrain types.rtf)">tree_flowering</span>
        <span class="k" data-label="Evergreen, spiky/Christmas-y (terrain types.rtf)">tree_evergreen</span>
        <span class="k" data-label="Dead / spooky, good near Crypts (terrain types.rtf)">tree_spooky</span>
      </div>
    </div>
    <div class="cs-col">
      <h3>Walls &mdash; materials</h3>
      <div class="keys" data-group="wall-materials">
        <span class="k" data-label="Generic wall (fallback)">wall</span>
        <span class="k" data-label="Wooden wall (the Inn)">wall_wood</span>
        <span class="k" data-label="Stone wall (Armorer, Weaponer)">wall_stone</span>
        <span class="k" data-label="Roman teal brick (Mike's loose BMPs use this)">wall_brick</span>
        <span class="k" data-label="Crypt wall (cold stone, possibly engraved)">wall_crypt</span>
      </div>
    </div>
    <div class="cs-col">
      <h3>Walls &mdash; corners/edges</h3>
      <div class="keys" data-group="wall-shapes">
        <span class="k" data-label="Horizontal wall segment">wall_horiz</span>
        <span class="k" data-label="Vertical wall segment">wall_vert</span>
        <span class="k" data-label="Top-left corner">wall_corner_tl</span>
        <span class="k" data-label="Top-right corner">wall_corner_tr</span>
        <span class="k" data-label="Bottom-left corner">wall_corner_bl</span>
        <span class="k" data-label="Bottom-right corner">wall_corner_br</span>
      </div>
    </div>
    <div class="cs-col">
      <h3>Floor variants</h3>
      <div class="keys" data-group="floors">
        <span class="k" data-label="Inn (warm wood planks)">floor_inn</span>
        <span class="k" data-label="Armorer's shop (stone with iron)">floor_armorer</span>
        <span class="k" data-label="Weaponer's shop (stone, anvils)">floor_weaponer</span>
        <span class="k" data-label="Crypts of Vicus (stone tomb)">floor_crypt</span>
        <span class="k" data-label="Fallback for unspecified buildings">floor_generic</span>
      </div>
    </div>
    <div class="cs-col">
      <h3>Future content (optional)</h3>
      <div class="keys" data-group="future">
        <span class="k" data-label="Future town guard">npc_guard</span>
        <span class="k" data-label="Future priest/temple NPC">npc_priest</span>
        <span class="k" data-label="Future child NPC">npc_child</span>
        <span class="k" data-label="Unassigned female face">npc_woman_red</span>
        <span class="k" data-label="Unassigned male face">npc_man_blue</span>
        <span class="k" data-label="Player facing down (later)">player_down</span>
        <span class="k" data-label="Player facing up (later)">player_up</span>
        <span class="k" data-label="Player facing left (later)">player_left</span>
        <span class="k" data-label="Player facing right (later)">player_right</span>
      </div>
    </div>
  </div>
  <div class="cs-note" id="copy-status">&nbsp;</div>
</details>

<div class="toolbar">
  <button onclick="exportRON()">Export RON</button>
  <button onclick="clearAll()">Clear all labels</button>
  <span class="count">Labeled: <strong id="count">0</strong> / 305</span>
</div>

<textarea id="export" placeholder="// Click 'Export RON' to generate data/sprites.ron content here." readonly></textarea>

HTML_HEAD

emit_section() {
  local source="$1"
  local subdir="$2"
  local dir="extracted/${subdir}"
  echo "<h2>${source} <span class=\"meta\">$(ls "$dir"/*_tile*.png 2>/dev/null | wc -l | tr -d ' ') tiles</span></h2>" >> "$OUT"
  echo '<div class="grid">' >> "$OUT"
  for f in "$dir"/*_tile*.png; do
    [ -f "$f" ] || continue
    local base=$(basename "$f" .png)
    local idx="${base##*_tile}"
    local subproj="${base#tbr??_}"
    subproj="${subproj%_tile*}"
    local key="${source}/${base}"
    echo "  <div class=\"tile\" data-key=\"${key}\">" >> "$OUT"
    echo "    <img src=\"${f}\" alt=\"${base}\">" >> "$OUT"
    echo "    <div class=\"idx\">#${idx}</div>" >> "$OUT"
    echo "    <div class=\"ref\">${subproj}</div>" >> "$OUT"
    echo "    <input class=\"tag\" type=\"text\" placeholder=\"label\" data-key=\"${key}\">" >> "$OUT"
    echo "  </div>" >> "$OUT"
  done
  echo '</div>' >> "$OUT"
}

emit_section "schwalke.tsp" schwalke
emit_section "newchars.tsp" newchars

cat >> "$OUT" <<'HTML_FOOT'
<script>
const STORAGE_KEY = 'hostel-tile-curation-v1';

function loadState() {
  try { return JSON.parse(localStorage.getItem(STORAGE_KEY) || '{}'); }
  catch (e) { return {}; }
}
function saveState(state) {
  localStorage.setItem(STORAGE_KEY, JSON.stringify(state));
}
function refreshCount() {
  const state = loadState();
  const n = Object.values(state).filter(v => v && v.trim()).length;
  document.getElementById('count').textContent = n;
}

function flashNote(msg) {
  const n = document.getElementById('copy-status');
  if (!n) return;
  n.textContent = msg;
  n.classList.add('flash');
  clearTimeout(flashNote._t);
  flashNote._t = setTimeout(() => { n.classList.remove('flash'); n.textContent = ''; }, 1600);
}

function setupCheatSheet() {
  document.querySelectorAll('.k').forEach(chip => {
    chip.title = chip.dataset.label || '';
    chip.addEventListener('click', async () => {
      const key = chip.textContent.trim();
      try {
        await navigator.clipboard.writeText(key);
        flashNote(`Copied "${key}" — paste into a tile box (⌘V).`);
      } catch (e) {
        // Clipboard API can fail on file:// in some browsers; fall back to selection.
        const range = document.createRange();
        range.selectNodeContents(chip);
        const sel = window.getSelection();
        sel.removeAllRanges();
        sel.addRange(range);
        flashNote(`"${key}" selected — ⌘C to copy, then paste into a tile box.`);
      }
    });
  });
}

window.addEventListener('DOMContentLoaded', () => {
  setupCheatSheet();
  const state = loadState();
  document.querySelectorAll('input.tag').forEach(input => {
    const key = input.dataset.key;
    if (state[key]) {
      input.value = state[key];
      input.closest('.tile').classList.add('tagged');
    }
    input.addEventListener('input', () => {
      const state = loadState();
      const val = input.value.trim();
      if (val) {
        state[key] = val;
        input.closest('.tile').classList.add('tagged');
      } else {
        delete state[key];
        input.closest('.tile').classList.remove('tagged');
      }
      saveState(state);
      refreshCount();
    });
  });
  refreshCount();
});

function exportRON() {
  const state = loadState();
  const entries = Object.entries(state).filter(([_, v]) => v && v.trim()).sort();
  const lines = [
    '// data/sprites.ron — curated tile keys from Mike\'s .tsp projects.',
    '// Source filename in comments; atlas index will be assigned at pack time.',
    '{',
  ];
  for (const [key, label] of entries) {
    lines.push(`    "${label}": "${key}",`);
  }
  lines.push('}');
  document.getElementById('export').value = lines.join('\n');
}

function clearAll() {
  if (!confirm('Clear all 305 labels? This cannot be undone.')) return;
  localStorage.removeItem(STORAGE_KEY);
  document.querySelectorAll('input.tag').forEach(i => { i.value = ''; i.closest('.tile').classList.remove('tagged'); });
  refreshCount();
  document.getElementById('export').value = '';
}
</script>
</body></html>
HTML_FOOT

echo "Wrote $(pwd)/$OUT"
echo "Open with: open $(pwd)/$OUT"
