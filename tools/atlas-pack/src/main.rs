// Pack curated tile PNGs into a single atlas image and emit the engine-side
// sprite registry.
//
// Input:  data/tile_curation.ron  -- map of `key -> "source.tsp/tile_filename"`
// Tiles:  tools/tsp-extract/extracted/{schwalke,newchars}/<tile_filename>.png
// Output: assets/tiles.png        -- 16-column atlas, 16x16 cells, RGBA
//         data/sprites.ron        -- map of `key -> atlas_index` (row*16 + col)
//
// All tiles in the curation must be 16x16. Mismatches are reported and the
// affected entries are skipped (still emitted in sprites.ron as a comment).
//
// Run from the repo root:
//   cd tools/atlas-pack && cargo run --release

use indexmap::IndexMap;
use png::{BitDepth, ColorType, Decoder, Encoder};
use std::fs;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

const TILE_SIZE: u32 = 16;
const ATLAS_COLS: u32 = 16;

fn main() {
    let repo_root = repo_root().expect("locate repo root");
    println!("Repo root: {}", repo_root.display());

    let curation_path = repo_root.join("data/tile_curation.ron");
    let extract_root = repo_root.join("tools/tsp-extract/extracted");
    let handmade_root = repo_root.join("assets/handmade");
    let out_atlas = repo_root.join("assets/tiles.png");
    let out_sprites = repo_root.join("data/sprites.ron");

    fs::create_dir_all(out_atlas.parent().unwrap()).expect("mkdir assets/");

    // Read curation. ron::from_str -> IndexMap to preserve declared order.
    let curation_src = fs::read_to_string(&curation_path)
        .unwrap_or_else(|e| panic!("read {}: {}", curation_path.display(), e));
    let mut curation: IndexMap<String, String> = ron::from_str(&curation_src)
        .unwrap_or_else(|e| panic!("parse {}: {}", curation_path.display(), e));
    println!("Curated entries (from tile_curation.ron): {}", curation.len());

    // Auto-discover any PNGs in assets/handmade/ that aren't already in the curation.
    // The filename (sans .png) becomes the sprite key. Curation file entries take
    // precedence, so a key already declared there is never overwritten by auto-discovery.
    let already_keyed: std::collections::HashSet<String> = curation.keys().cloned().collect();
    let mut auto_discovered: Vec<String> = Vec::new();
    if let Ok(entries) = fs::read_dir(&handmade_root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("png") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue };
            let key = stem.to_string();
            if already_keyed.contains(&key) {
                continue;
            }
            // Skip if some other curation entry already points at this filename
            // (e.g. user manually keyed it under a different name).
            let source = format!("handmade/{}", key);
            if curation.values().any(|v| v == &source) {
                continue;
            }
            curation.insert(key.clone(), source);
            auto_discovered.push(key);
        }
    }
    if !auto_discovered.is_empty() {
        auto_discovered.sort();
        println!("Auto-discovered from assets/handmade/: {} ({})",
            auto_discovered.len(), auto_discovered.join(", "));
    }

    // Resolve each entry to a PNG path and load pixels.
    let mut packed: Vec<(String, Vec<u8>)> = Vec::new();
    let mut skipped: Vec<(String, String)> = Vec::new();

    for (key, source) in &curation {
        // source can be either:
        //   "<project>.tsp/<stem>"   -> extracted Mike tile at extract_root/<subdir>/<stem>.png
        //   "handmade/<filename>"    -> hand-drawn PNG at assets/handmade/<filename>
        let (proj, stem) = source
            .split_once('/')
            .unwrap_or_else(|| panic!("malformed source for {}: {}", key, source));
        let tile_path = match proj {
            "schwalke.tsp" => extract_root.join("schwalke").join(format!("{}.png", stem)),
            "newchars.tsp" => extract_root.join("newchars").join(format!("{}.png", stem)),
            "handmade" => {
                // stem is the filename (with or without .png extension)
                let filename = if stem.ends_with(".png") {
                    stem.to_string()
                } else {
                    format!("{}.png", stem)
                };
                handmade_root.join(filename)
            }
            _ => panic!("unknown source project {}", proj),
        };

        match load_rgba_16(&tile_path) {
            Ok(pixels) => {
                // A key beginning `huge_` is packed as four quadrants instead
                // of one tile: the 16x16 source is doubled with nearest
                // neighbour (so it stays pixel art) and sliced into
                // `<key>_tl`, `_tr`, `_bl`, `_br`. The game draws those four
                // cells as a 2x2 block, which is how a boss ends up twice the
                // size of everything else without anyone drawing new art.
                if let Some(base) = key.strip_prefix("huge_") {
                    println!("  + {:<22} <- {}  (2x2, four quadrants)", key, source);
                    for (suffix, qx, qy) in
                        [("tl", 0, 0), ("tr", 1, 0), ("bl", 0, 1), ("br", 1, 1)]
                    {
                        packed.push((
                            format!("huge_{base}_{suffix}"),
                            quadrant_of_doubled(&pixels, qx, qy),
                        ));
                    }
                } else {
                    println!("  + {:<22} <- {}", key, source);
                    packed.push((key.clone(), pixels));
                }
            }
            Err(e) => {
                println!("  - {:<22} SKIPPED: {}", key, e);
                skipped.push((key.clone(), e));
            }
        }
    }

    if packed.is_empty() {
        eprintln!("No tiles packed. Aborting.");
        std::process::exit(1);
    }

    // Layout: 16-wide grid, fill row by row.
    let rows = (packed.len() as u32).div_ceil(ATLAS_COLS);
    let atlas_w = ATLAS_COLS * TILE_SIZE;
    let atlas_h = rows * TILE_SIZE;
    let mut atlas: Vec<u8> = vec![0; (atlas_w * atlas_h * 4) as usize];

    for (i, (_, pixels)) in packed.iter().enumerate() {
        let col = (i as u32) % ATLAS_COLS;
        let row = (i as u32) / ATLAS_COLS;
        blit_16(&mut atlas, atlas_w, col * TILE_SIZE, row * TILE_SIZE, pixels);
    }

    write_png(&out_atlas, atlas_w, atlas_h, &atlas);
    println!("Wrote {}  ({}x{}, {} tiles)", out_atlas.display(), atlas_w, atlas_h, packed.len());

    // Emit data/sprites.ron with key -> atlas_index.
    let mut s = String::new();
    s.push_str("// Auto-generated by tools/atlas-pack. Do not hand-edit.\n");
    s.push_str("// Source of truth: data/tile_curation.ron\n");
    s.push_str("// Atlas: assets/tiles.png  (16-column grid, 16x16 cells)\n");
    s.push_str("// Index = row * 16 + col.\n");
    s.push_str("{\n");
    let mut max_key_len = 0;
    for (key, _) in &packed { max_key_len = max_key_len.max(key.len()); }
    for (i, (key, _)) in packed.iter().enumerate() {
        let q = format!("\"{}\":", key);
        s.push_str(&format!("    {:<width$} {},\n", q, i, width = max_key_len + 3));
    }
    if !skipped.is_empty() {
        s.push_str("    // Skipped (not 16x16 or missing source):\n");
        for (key, reason) in &skipped {
            s.push_str(&format!("    // \"{}\": {},\n", key, reason));
        }
    }
    s.push_str("}\n");
    fs::write(&out_sprites, s).expect("write sprites.ron");
    println!("Wrote {}", out_sprites.display());

    if !skipped.is_empty() {
        println!();
        println!("Skipped {} entries:", skipped.len());
        for (k, r) in &skipped {
            println!("  {}: {}", k, r);
        }
    }
}

// Walk up from the current dir to find the repo root (the dir containing Cargo.lock + data/).
fn repo_root() -> Option<PathBuf> {
    let mut d = std::env::current_dir().ok()?;
    loop {
        if d.join("Cargo.lock").exists() && d.join("data").is_dir() && d.join("src").is_dir() {
            return Some(d);
        }
        if !d.pop() {
            return None;
        }
    }
}

fn load_rgba_16(path: &Path) -> Result<Vec<u8>, String> {
    let file = fs::File::open(path).map_err(|e| format!("open {}: {}", path.display(), e))?;
    let dec = Decoder::new(file);
    let mut reader = dec.read_info().map_err(|e| format!("read header: {}", e))?;
    let info = reader.info().clone();
    if info.width != TILE_SIZE || info.height != TILE_SIZE {
        return Err(format!("expected {}x{}, got {}x{}", TILE_SIZE, TILE_SIZE, info.width, info.height));
    }
    let mut buf = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).map_err(|e| format!("decode: {}", e))?;
    let bytes = &buf[..frame.buffer_size()];
    let mut rgba = match (info.color_type, info.bit_depth) {
        (ColorType::Rgba, BitDepth::Eight) => bytes.to_vec(),
        (ColorType::Rgb, BitDepth::Eight) => {
            // Promote RGB -> RGBA with opaque alpha.
            let n = (TILE_SIZE * TILE_SIZE) as usize;
            let mut out = Vec::with_capacity(n * 4);
            for px in bytes.chunks_exact(3) {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        other => return Err(format!("unsupported pixel format {:?}", other)),
    };
    normalize_for_shader(&mut rgba);
    Ok(rgba)
}

/// One 16x16 quadrant of a 16x16 tile scaled 2x by pixel doubling.
///
/// Nearest neighbour on purpose: the art is 16x16 pixel art, and any
/// interpolation here would show up as a blurred boss next to sharp everything
/// else.
fn quadrant_of_doubled(src: &[u8], qx: usize, qy: usize) -> Vec<u8> {
    let mut out = vec![0u8; 16 * 16 * 4];
    for y in 0..16 {
        for x in 0..16 {
            // Which source pixel this output pixel doubles from.
            let sx = (qx * 16 + x) / 2;
            let sy = (qy * 16 + y) / 2;
            let si = (sy * 16 + sx) * 4;
            let di = (y * 16 + x) * 4;
            out[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
    out
}

/// Smallest channel value that survives bracket-lib's "is this pixel background?"
/// test. Both console shaders compare against 0.1 in normalized floats, and
/// 0.1 * 255 = 25.5, so 26 is the first value that reads as art.
const DARK_FLOOR: u8 = 26;

/// Make a tile safe for bracket-lib's console shaders, which key on colour
/// rather than alpha.
///
/// CONSOLE_NO_BG_FS discards any pixel whose channels are all below 0.1, and
/// CONSOLE_WITH_BG_FS swaps those for the cell's background colour. Neither
/// consults the alpha channel the way you'd expect, so two fixes are needed:
///
/// - Transparent pixels get their colour zeroed. The source art keys
///   transparency with magenta, which is *bright*, so the no-bg shader would
///   keep it. Zeroing means it gets discarded outright rather than relying on
///   the blend state to hide it.
/// - Opaque near-black pixels get lifted just over the line. Mike's sprites
///   lean hard on very dark tones — vespera is 76% near-black — and without
///   this they'd be discarded as "background", punching holes through the
///   character on the entity layer. The lift adds the same offset to every
///   channel so a dark blue stays blue rather than flattening to grey, and at
///   26/255 the result is indistinguishable from black on screen.
fn normalize_for_shader(rgba: &mut [u8]) {
    for px in rgba.chunks_exact_mut(4) {
        if px[3] < DARK_FLOOR {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            continue;
        }
        let brightest = px[0].max(px[1]).max(px[2]);
        if brightest >= DARK_FLOOR {
            continue;
        }
        let lift = DARK_FLOOR - brightest;
        px[0] = px[0].saturating_add(lift);
        px[1] = px[1].saturating_add(lift);
        px[2] = px[2].saturating_add(lift);
    }
}

fn blit_16(dst: &mut [u8], dst_w: u32, x: u32, y: u32, src_rgba: &[u8]) {
    for ty in 0..TILE_SIZE {
        let dst_row = ((y + ty) * dst_w * 4 + x * 4) as usize;
        let src_row = (ty * TILE_SIZE * 4) as usize;
        let n = (TILE_SIZE * 4) as usize;
        dst[dst_row..dst_row + n].copy_from_slice(&src_rgba[src_row..src_row + n]);
    }
}

fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) {
    let file = fs::File::create(path).expect("create atlas png");
    let writer = BufWriter::new(file);
    let mut enc = Encoder::new(writer, w, h);
    enc.set_color(ColorType::Rgba);
    enc.set_depth(BitDepth::Eight);
    let mut w = enc.write_header().expect("png header");
    w.write_image_data(rgba).expect("png data");
}
