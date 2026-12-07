// Extract tiles from Tile Studio .tsp project files.
//
// Format reverse-engineered from Tile Studio 2.55 source
// (https://github.com/Wiering/Tile-Studio, MIT licensed):
//   - Main.pas Save1Click for top-level chunk structure
//   - Tiles.pas SaveTBR for per-TBR (TileBitmapRec) chunks
//   - Tiles.pas line 51: `RGBInt = array[0..2] of Byte` (3-byte RGB pixel order)
//
// Top-level structure:
//   header: i32 'T', i32 'S', i32 ver_major, i32 ver_minor
//   chunks: each is `i32 tag, i32 length, [length bytes]`
//   The 'T' chunk at top level has length=0 and is followed by N TBR records
//   (where N was set by the preceding 'N' chunk's value).
//   Terminator: two i32 zeros.
//
// Each TBR is a stream of sub-chunks ending in `0 0`:
//   'I' (string id), 'D' (W,H), 'T' (trans color), 'N' (tile count),
//   'L' (last scale), 'G' (bg color), 'B' (bitmap), 'A' (bounds), ...
//
// The 'B' (bitmap) chunk holds the entire tile strip:
//   header: i32 W, i32 H, then W*H * 3 bytes of RGB pixel data.
//   Tiles are tiled left-to-right inside this strip in W_tile-wide columns.
//
// Usage:
//   cargo run --release -- <path/to/file.tsp> <output_dir>
//   cargo run --release -- ../../design/added_trove/tiles/schwalke.tsp /tmp/schwalke_out

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: {} <input.tsp> <output_dir>", args[0]);
        std::process::exit(2);
    }
    let input = &args[1];
    let out_dir = PathBuf::from(&args[2]);
    fs::create_dir_all(&out_dir).expect("create output dir");

    let data = fs::read(input).expect("read input file");
    let mut p = Parser::new(&data);

    let t = p.read_i32();
    let s = p.read_i32();
    if t != b'T' as i32 || s != b'S' as i32 {
        panic!("not a Tile Studio file: header bytes {} {}", t, s);
    }
    let ver_major = p.read_i32();
    let ver_minor = p.read_i32();
    println!("Tile Studio file, version {}.{}", ver_major, ver_minor);

    let mut tbr_count: i32 = 0;
    let mut tbr_index = 0;

    // Walk top-level chunks.
    loop {
        if p.eof() {
            break;
        }
        let tag = p.read_i32();
        if tag == 0 {
            // Terminator: read paired second zero and stop.
            let _ = p.read_i32();
            break;
        }
        let tag_c = (tag as u8) as char;

        if tag_c == 'T' && tbr_count > 0 {
            // TBR sequence. Length is written as 0; followed by tbr_count records.
            let _len = p.read_i32();
            for _ in 0..tbr_count {
                let stem = format!("tbr{:02}", tbr_index);
                tbr_index += 1;
                extract_tbr(&mut p, &out_dir, &stem);
            }
            continue;
        }

        // Regular chunk: read length, capture or skip body.
        let len = p.read_i32() as usize;
        let body_start = p.pos;
        let body_end = body_start + len;

        match tag_c {
            'N' => {
                // First i32 of body is the count.
                tbr_count = p.read_i32();
                println!("Project declares {} TBR(s)", tbr_count);
            }
            'I' => {
                // SaveString chunk: 'I' tag, then [total_len, str_len, chars].
                // We already consumed total_len; now read str_len + chars.
                let str_len = p.read_i32() as usize;
                let bytes = p.read_bytes(str_len);
                let s = String::from_utf8_lossy(bytes);
                println!("Project Info ({} bytes): {:?}", str_len, s.replace('\0', "|"));
            }
            _ => {
                // Skip unknown/uninteresting chunks.
            }
        }

        // Always realign to declared body_end (in case a handler read partial).
        p.pos = body_end;
    }

    println!("Extracted to {}", out_dir.display());
}

fn extract_tbr(p: &mut Parser, out_dir: &Path, stem: &str) {
    let mut tile_w: i32 = 0;
    let mut tile_h: i32 = 0;
    let mut trans_color: i32 = 0xFF00FF; // default to magenta
    let mut declared_tile_count: i32 = 0;
    let mut tbr_id = String::new();
    let mut bitmap: Option<(i32, i32, Vec<u8>)> = None;

    // Read sub-chunks until 0,0 terminator.
    loop {
        let tag = p.read_i32();
        if tag == 0 {
            // Terminator: read paired second zero.
            let _ = p.read_i32();
            break;
        }
        let tag_c = (tag as u8) as char;
        let len = p.read_i32() as usize;
        let body_start = p.pos;
        let body_end = body_start + len;

        match tag_c {
            'I' => {
                // SaveString: i32 str_len + chars (we already ate total_len above as `len`)
                let str_len = p.read_i32() as usize;
                let bytes = p.read_bytes(str_len);
                tbr_id = String::from_utf8_lossy(bytes).into_owned();
            }
            'D' => {
                tile_w = p.read_i32();
                tile_h = p.read_i32();
            }
            'T' => {
                trans_color = p.read_i32();
            }
            'N' => {
                declared_tile_count = p.read_i32();
            }
            'B' => {
                // SaveBitmap: i32 bmp_w, i32 bmp_h, then bmp_w*bmp_h * 3 bytes RGB
                let bmp_w = p.read_i32();
                let bmp_h = p.read_i32();
                let n = (bmp_w as usize) * (bmp_h as usize) * 3;
                let pixels = p.read_bytes(n).to_vec();
                bitmap = Some((bmp_w, bmp_h, pixels));
            }
            'M' | 'C' | 'S' if len == 0 => {
                // TBR-level Maps/Clip/Seq: declared length 0 but contain a nested
                // MapSet chunk stream terminated by 0,0. (Pascal source uses
                // SaveIntSize(0) followed by SaveMapSet which writes its own chunks.)
                skip_chunk_stream(p);
                continue;
            }
            _ => {
                // Skip.
            }
        }

        p.pos = body_end;
    }

    // Save what we found.
    println!(
        "TBR {:?}  id={:?}  tile={}x{}  count={}  trans=0x{:06X}",
        stem, tbr_id, tile_w, tile_h, declared_tile_count, trans_color & 0xFFFFFF
    );

    let Some((bmp_w, bmp_h, pixels)) = bitmap else {
        println!("  (no bitmap)");
        return;
    };
    if bmp_w <= 0 || bmp_h <= 0 {
        println!("  (empty bitmap {}x{})", bmp_w, bmp_h);
        return;
    }

    // Save the full strip first so we always have something to look at.
    let safe_id: String = sanitize(&tbr_id);
    let strip_name = if safe_id.is_empty() {
        format!("{}_strip.png", stem)
    } else {
        format!("{}_{}_strip.png", stem, safe_id)
    };
    let strip_path = out_dir.join(&strip_name);
    save_rgb_as_rgba_png(&strip_path, bmp_w as u32, bmp_h as u32, &pixels, trans_color);
    println!("  -> {}  ({}x{})", strip_path.display(), bmp_w, bmp_h);

    // Slice into individual tiles if tile_w/tile_h are sane and the strip is uniform.
    if tile_w <= 0 || tile_h <= 0 {
        return;
    }
    if bmp_w % tile_w != 0 || bmp_h % tile_h != 0 {
        println!(
            "  (strip {}x{} not divisible by tile {}x{} - skipping per-tile export)",
            bmp_w, bmp_h, tile_w, tile_h
        );
        return;
    }
    let tiles_per_row = bmp_w / tile_w;
    let tile_rows = bmp_h / tile_h;
    let max_tiles = tiles_per_row * tile_rows;
    let mut emitted = 0;

    for row in 0..tile_rows {
        for col in 0..tiles_per_row {
            let idx = row * tiles_per_row + col;
            if declared_tile_count > 0 && idx >= declared_tile_count {
                break;
            }
            let tile_pixels = slice_tile(
                &pixels,
                bmp_w as usize,
                col as usize,
                row as usize,
                tile_w as usize,
                tile_h as usize,
            );
            let tile_name = if safe_id.is_empty() {
                format!("{}_tile{:03}.png", stem, idx)
            } else {
                format!("{}_{}_tile{:03}.png", stem, safe_id, idx)
            };
            let tile_path = out_dir.join(&tile_name);
            save_rgb_as_rgba_png(
                &tile_path,
                tile_w as u32,
                tile_h as u32,
                &tile_pixels,
                trans_color,
            );
            emitted += 1;
        }
    }
    println!("  -> {} per-tile PNGs (of declared {} / grid {})", emitted, declared_tile_count, max_tiles);
}

fn slice_tile(
    pixels: &[u8],
    strip_w: usize,
    col: usize,
    row: usize,
    tw: usize,
    th: usize,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(tw * th * 3);
    for ty in 0..th {
        let src_y = row * th + ty;
        let row_start = (src_y * strip_w + col * tw) * 3;
        out.extend_from_slice(&pixels[row_start..row_start + tw * 3]);
    }
    out
}

// Write an RGB pixel buffer as an RGBA PNG, treating `trans_color` (in Pascal
// TColor format $00BBGGRR; equals RR,GG,BB in our on-disk byte order) as alpha=0.
fn save_rgb_as_rgba_png(path: &Path, w: u32, h: u32, rgb: &[u8], trans_color: i32) {
    let tc = trans_color as u32;
    // Pascal TColor packed as $00BBGGRR -> low byte = R, mid = G, high = B.
    let tr = (tc & 0xFF) as u8;
    let tg = ((tc >> 8) & 0xFF) as u8;
    let tb = ((tc >> 16) & 0xFF) as u8;

    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    let mut i = 0;
    while i < rgb.len() {
        let r = rgb[i];
        let g = rgb[i + 1];
        let b = rgb[i + 2];
        let a = if r == tr && g == tg && b == tb { 0 } else { 255 };
        rgba.push(r);
        rgba.push(g);
        rgba.push(b);
        rgba.push(a);
        i += 3;
    }

    let file = fs::File::create(path).expect("create png");
    let writer = std::io::BufWriter::new(file);
    let mut enc = png::Encoder::new(writer, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().expect("write png header");
    w.write_image_data(&rgba).expect("write png data");
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

// Consume a chunk stream until a 0,0 terminator. Each chunk is `tag (i32) +
// length (i32) + payload (length bytes)`. This is used to skip nested MapSet
// content inside TBR-level 'M', 'C', 'S' chunks.
fn skip_chunk_stream(p: &mut Parser) {
    loop {
        if p.eof() {
            return;
        }
        let tag = p.read_i32();
        if tag == 0 {
            let _ = p.read_i32();
            return;
        }
        let len = p.read_i32() as usize;
        // Defensive: don't run off the end of the file.
        let end = p.pos.checked_add(len).unwrap_or(p.data.len()).min(p.data.len());
        p.pos = end;
    }
}

struct Parser<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
    fn eof(&self) -> bool {
        self.pos >= self.data.len()
    }
    fn read_i32(&mut self) -> i32 {
        let bytes = &self.data[self.pos..self.pos + 4];
        self.pos += 4;
        i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
    }
    fn read_bytes(&mut self, n: usize) -> &'a [u8] {
        let out = &self.data[self.pos..self.pos + n];
        self.pos += n;
        out
    }
}
