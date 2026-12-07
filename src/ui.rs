use bracket_lib::prelude::*;

use crate::components::{Equipment, Inventory, SpellBook};
use crate::items::{Item, Recipe};
use crate::render;

pub fn digit_key(key: Option<VirtualKeyCode>) -> Option<usize> {
    match key {
        Some(VirtualKeyCode::Key1) => Some(0),
        Some(VirtualKeyCode::Key2) => Some(1),
        Some(VirtualKeyCode::Key3) => Some(2),
        Some(VirtualKeyCode::Key4) => Some(3),
        Some(VirtualKeyCode::Key5) => Some(4),
        Some(VirtualKeyCode::Key6) => Some(5),
        Some(VirtualKeyCode::Key7) => Some(6),
        Some(VirtualKeyCode::Key8) => Some(7),
        Some(VirtualKeyCode::Key9) => Some(8),
        _ => None,
    }
}

/// Map a movement key to a (dx, dy) step, or (0, 0) for anything else.
/// Shared between walking and the dialogue's bump check so the two readings of
/// "which key means move where" can't drift apart.
pub fn movement_delta(key: Option<VirtualKeyCode>) -> (i32, i32) {
    match key {
        Some(VirtualKeyCode::Left) | Some(VirtualKeyCode::H) => (-1, 0),
        Some(VirtualKeyCode::Right) | Some(VirtualKeyCode::L) => (1, 0),
        Some(VirtualKeyCode::Up) | Some(VirtualKeyCode::K) => (0, -1),
        Some(VirtualKeyCode::Down) | Some(VirtualKeyCode::J) => (0, 1),
        _ => (0, 0),
    }
}

pub fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![];
    let mut current = String::new();
    for word in text.split_whitespace() {
        if current.is_empty() {
            current = word.to_string();
        } else if current.len() + 1 + word.len() <= width {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(std::mem::take(&mut current));
            current = word.to_string();
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

pub fn draw_dialogue(ctx: &mut BTerm, speaker: &str, text: &str) {
    ctx.set_active_console(render::CONSOLE_TEXT);
    let (x, y, w, h) = (2, 36, 76, 12);
    ctx.draw_box(x, y, w, h, RGB::named(WHITE), RGB::named(BLACK));
    ctx.print_color(x + 2, y + 1, RGB::named(YELLOW), RGB::named(BLACK), speaker);

    let inner_width = (w - 4) as usize;
    let lines = wrap_text(text, inner_width);
    let max_text_lines = (h - 5) as usize;
    for (i, line) in lines.iter().take(max_text_lines).enumerate() {
        ctx.print(x + 2, y + 3 + i as i32, line);
    }

    ctx.print_color(
        x + 2,
        y + h - 2,
        RGB::named(GRAY),
        RGB::named(BLACK),
        "[any key to continue, Esc to quit]",
    );
}

pub fn draw_shop(ctx: &mut BTerm, speaker: &str, wares: &[Item], gold: i32, at_port: bool) {
    ctx.set_active_console(render::CONSOLE_TEXT);
    let (x, y, w, h) = (2, 5, 76, 40);
    ctx.draw_box(x, y, w, h, RGB::named(WHITE), RGB::named(BLACK));
    ctx.print_color(x + 2, y + 1, RGB::named(YELLOW), RGB::named(BLACK), speaker);
    ctx.print(x + 2, y + 3, &format!("Your gold: {}", gold));

    ctx.print_color(
        x + 2,
        y + 5,
        RGB::named(WHITE),
        RGB::named(BLACK),
        "Wares:",
    );
    for (i, item) in wares.iter().enumerate().take(9) {
        let price = item.regional_price(at_port);
        // Marked when the local price differs from base, so the player can see
        // the trade route rather than having to infer it from their purse.
        let mark = if price > item.price { " scarce here" } else { "" };
        let line = format!(
            "  {}. {:<22} {:>3}g   ({}){}",
            i + 1,
            item.display_name(),
            price,
            item.summary(),
            mark
        );
        let row = y + 7 + i as i32;
        let color = if gold < price {
            RGB::named(DARKGRAY)
        } else {
            item.rarity.color()
        };
        ctx.print_color(x + 2, row, color, RGB::named(BLACK), &line);
    }

    ctx.print_color(
        x + 2,
        y + h - 2,
        RGB::named(GRAY),
        RGB::named(BLACK),
        "Press 1-9 to buy, Esc to leave",
    );
}

/// Items shown at once — one per number key, and the number keys are what you
/// have to work with.
pub const INVENTORY_PAGE: usize = 9;

pub fn draw_inventory(
    ctx: &mut BTerm,
    equipment: &Equipment,
    inventory: &Inventory,
    standing: &str,
    page: usize,
) {
    ctx.set_active_console(render::CONSOLE_TEXT);
    let (x, y, w, h) = (2, 3, 76, 44);
    ctx.draw_box(x, y, w, h, RGB::named(WHITE), RGB::named(BLACK));
    ctx.print_color(x + 2, y + 1, RGB::named(YELLOW), RGB::named(BLACK), "Inventory");

    // Standing lives here rather than the status bar: the axis moves slowly and
    // is a property of the character, not of the turn. The status line is also
    // already ~89 chars at worst on an 80-column console, so it has no room.
    ctx.print_color(
        x + w - 2 - standing.len() as i32,
        y + 1,
        RGB::from_u8(200, 180, 230),
        RGB::named(BLACK),
        standing,
    );

    ctx.print_color(x + 2, y + 3, RGB::named(WHITE), RGB::named(BLACK), "Equipped:");
    for (i, (slot, item)) in equipment.slots().iter().enumerate() {
        let row = y + 4 + i as i32;
        ctx.print(x + 4, row, &format!("{:<8}", slot.label()));
        match item {
            Some(it) => {
                let bonuses = it.bonuses_summary();
                let line = if bonuses.is_empty() {
                    it.display_name()
                } else {
                    format!("{} ({})", it.display_name(), bonuses)
                };
                ctx.print_color(x + 14, row, it.rarity.color(), RGB::named(BLACK), &line);
            }
            None => {
                ctx.print_color(x + 14, row, RGB::named(DARKGRAY), RGB::named(BLACK), "-");
            }
        }
    }

    ctx.print_color(
        x + 2,
        y + 12,
        RGB::named(WHITE),
        RGB::named(BLACK),
        "Carrying:",
    );
    if inventory.items.is_empty() {
        ctx.print_color(
            x + 4,
            y + 13,
            RGB::named(DARKGRAY),
            RGB::named(BLACK),
            "(empty)",
        );
    } else {
        let pages = inventory.items.len().div_ceil(INVENTORY_PAGE).max(1);
        let page = page.min(pages - 1);
        let start = page * INVENTORY_PAGE;
        for (i, item) in inventory
            .items
            .iter()
            .enumerate()
            .skip(start)
            .take(INVENTORY_PAGE)
        {
            let slot = i - start;
            let line = format!("{}. {} ({})", slot + 1, item.display_name(), item.summary());
            ctx.print_color(
                x + 4,
                y + 13 + slot as i32,
                item.rarity.color(),
                RGB::named(BLACK),
                &line,
            );
        }
        if pages > 1 {
            ctx.print_color(
                x + w - 22,
                y + 11,
                RGB::from_u8(200, 190, 140),
                RGB::named(BLACK),
                &format!("page {} of {}  [ ]", page + 1, pages),
            );
        }
    }

    ctx.print_color(
        x + 2,
        y + h - 2,
        RGB::named(GRAY),
        RGB::named(BLACK),
        "1-9 use or equip, [ ] change page, Esc to close",
    );
}

pub fn draw_forge(ctx: &mut BTerm, speaker: &str, recipes: &[Recipe], inv: &Inventory) {
    ctx.set_active_console(render::CONSOLE_TEXT);
    let (x, y, w, h) = (2, 3, 76, 44);
    ctx.draw_box(x, y, w, h, RGB::named(WHITE), RGB::named(BLACK));
    ctx.print_color(x + 2, y + 1, RGB::named(YELLOW), RGB::named(BLACK), speaker);
    ctx.print(x + 2, y + 3, "\"Bring me what's rare and I'll bind it.\"");

    for (i, recipe) in recipes.iter().enumerate().take(5) {
        let row = y + 5 + (i as i32) * 5;
        let have_all = recipe
            .required_components
            .iter()
            .all(|c| inv.items.iter().any(|it| it.is_component() && &it.name == c));
        let header_color = if have_all {
            RGB::from_u8(255, 165, 0)
        } else {
            RGB::named(DARKGRAY)
        };
        let forged = recipe.forged_item();
        ctx.print_color(
            x + 2,
            row,
            header_color,
            RGB::named(BLACK),
            &format!("{}. {}  ({})", i + 1, recipe.name, forged.summary()),
        );
        let needs_text = format!("   Needs: {}", recipe.required_components.join(", "));
        ctx.print_color(
            x + 2,
            row + 1,
            if have_all { RGB::named(WHITE) } else { RGB::named(DARKGRAY) },
            RGB::named(BLACK),
            &needs_text,
        );
        let inventory_status: Vec<String> = recipe
            .required_components
            .iter()
            .map(|c| {
                let have = inv.items.iter().any(|it| it.is_component() && &it.name == c);
                format!("{}: {}", c, if have { "have" } else { "missing" })
            })
            .collect();
        ctx.print_color(
            x + 2,
            row + 2,
            RGB::named(GRAY),
            RGB::named(BLACK),
            &format!("   {}", inventory_status.join("  |  ")),
        );
    }

    ctx.print_color(
        x + 2,
        y + h - 2,
        RGB::named(GRAY),
        RGB::named(BLACK),
        "Press 1-5 to forge (must have all components). Esc to leave.",
    );
}

pub fn draw_pawnbroker(
    ctx: &mut BTerm,
    speaker: &str,
    inv: &Inventory,
    gold: i32,
    rate_pct: u32,
    at_port: bool,
    // Names of goods this buyer will pay over the odds for and not write down.
    illicit: &[String],
    page: usize,
) {
    ctx.set_active_console(render::CONSOLE_TEXT);
    let (x, y, w, h) = (2, 3, 76, 44);
    ctx.draw_box(x, y, w, h, RGB::named(WHITE), RGB::named(BLACK));
    ctx.print_color(x + 2, y + 1, RGB::named(YELLOW), RGB::named(BLACK), speaker);
    ctx.print(x + 2, y + 3, &format!("Your gold: {}", gold));
    ctx.print(
        x + 2,
        y + 5,
        &format!("Pays {}% of fair value (rare items fetch more):", rate_pct),
    );
    ctx.print_color(
        x + 2,
        y + 6,
        RGB::from_u8(150, 200, 150),
        RGB::named(BLACK),
        if at_port {
            "Inland goods fetch half again as much at the port."
        } else {
            "Goods off the ships fetch half again as much this far inland."
        },
    );

    if inv.items.is_empty() {
        ctx.print_color(
            x + 4,
            y + 7,
            RGB::named(DARKGRAY),
            RGB::named(BLACK),
            "(nothing to sell)",
        );
    } else {
        let pages = inv.items.len().div_ceil(INVENTORY_PAGE).max(1);
        let page = page.min(pages - 1);
        let start = page * INVENTORY_PAGE;
        for (i, item) in inv
            .items
            .iter()
            .enumerate()
            .skip(start)
            .take(INVENTORY_PAGE)
        {
            let i = i - start;
            let dirty = illicit.iter().any(|n| n == &item.name);
            let effective = if dirty { rate_pct + 60 } else { rate_pct };
            let price = item.regional_sale_value(effective, at_port);
            // Two different marks: `*` is the regional premium (scarce here),
            // `no questions` is the contraband premium, which also costs
            // standing. The player should be able to tell which is which
            // before committing, not after.
            let mark = if dirty {
                "  no questions"
            } else if price > item.sale_value(rate_pct) {
                "  *"
            } else {
                ""
            };
            let line = format!(
                "{}. {:<32} {:>4}g{}",
                i + 1,
                item.display_name(),
                price,
                mark
            );
            ctx.print_color(
                x + 4,
                y + 7 + i as i32,
                item.rarity.color(),
                RGB::named(BLACK),
                &line,
            );
        }
        if pages > 1 {
            ctx.print_color(
                x + w - 22,
                y + 5,
                RGB::from_u8(200, 190, 140),
                RGB::named(BLACK),
                &format!("page {} of {}  [ ]", page + 1, pages),
            );
        }
    }

    ctx.print_color(
        x + 2,
        y + h - 2,
        RGB::named(GRAY),
        RGB::named(BLACK),
        "1-9 sell, [ ] page, a sells every component you're carrying, Esc to leave.",
    );
}

pub fn draw_casting(ctx: &mut BTerm, book: &SpellBook, mp: i32, max_mp: i32) {
    ctx.set_active_console(render::CONSOLE_TEXT);
    let (x, y, w, h) = (2, 5, 76, 40);
    ctx.draw_box(x, y, w, h, RGB::named(WHITE), RGB::named(BLACK));
    ctx.print_color(x + 2, y + 1, RGB::named(YELLOW), RGB::named(BLACK), "Cast a Spell");
    ctx.print(x + 2, y + 3, &format!("Your MP: {}/{}", mp, max_mp));

    if book.spells.is_empty() {
        ctx.print_color(
            x + 2,
            y + 5,
            RGB::named(DARKGRAY),
            RGB::named(BLACK),
            "(no spells known)",
        );
    } else {
        for (i, spell) in book.spells.iter().enumerate().take(9) {
            let line = format!(
                "  {}. {:<10} {:>3} MP    {:<22} ({})",
                i + 1,
                spell.name,
                spell.mp_cost,
                spell.description(),
                spell.sphere.label()
            );
            let row = y + 5 + i as i32;
            let color = if mp < spell.mp_cost {
                RGB::named(DARKGRAY)
            } else {
                RGB::named(WHITE)
            };
            ctx.print_color(x + 2, row, color, RGB::named(BLACK), &line);
        }
    }

    ctx.print_color(
        x + 2,
        y + h - 2,
        RGB::named(GRAY),
        RGB::named(BLACK),
        "Press 1-9 to cast, Esc to cancel",
    );
}

pub fn draw_atlas_viewer(ctx: &mut BTerm) {
    // Dev/inspection overlay: every sprite in the atlas, with its key.
    // Sprites render on the world (tile) console; labels render on the text console.
    let entries = render::all_entries_by_index();

    // Fill the world console with solid black. bracket-lib's cls() defaults to
    // glyph 32 + white fg, which on the tile font happens to be tree_evergreen
    // tinted white — would show as a magenta/green pattern. We override every
    // cell so the viewer renders against a clean black background.
    ctx.set_active_console(render::CONSOLE_WORLD);
    let black = RGB::named(BLACK);
    for y in 0..render::view_h() {
        for x in 0..render::view_w() {
            ctx.set(x, y, black, black, 0);
        }
    }

    // Header on text console
    ctx.set_active_console(render::CONSOLE_TEXT);
    ctx.print_color(
        1,
        0,
        RGB::named(YELLOW),
        RGB::named(BLACK),
        &format!("Atlas viewer  ({} sprites)  -  Esc / Enter / F12 to return", entries.len()),
    );

    // Two columns; each row is one sprite + its key.
    // Column 1: sprite at world col 1, key text at text col 3 (start),
    //           with up to ~36 chars of key width before next column.
    // Column 2: sprite at world col 40, key text at text col 42.
    // Sprite columns are on the world console, so they live in world cells;
    // the labels beside them are on the text console. At 2x zoom the world grid
    // is half as wide and half as tall, so both the column positions and the
    // number of rows that fit have to come from the viewport rather than from
    // the 80x50 the viewer was originally written against.
    let k = render::text_scale();
    let col1_x_sprite = 1;
    let col1_x_text = 2 * k;
    let col2_x_sprite = render::view_w() / 2;
    let col2_x_text = col2_x_sprite * k + 2;
    let first_row = 2;
    let rows_per_col = (render::view_h() - 3).max(1) as usize;

    for (i, (key, idx)) in entries.iter().enumerate() {
        let col = i / rows_per_col;
        let row_in_col = i % rows_per_col;
        let row = first_row + row_in_col as i32;

        let (sprite_x, text_x) = match col {
            0 => (col1_x_sprite, col1_x_text),
            1 => (col2_x_sprite, col2_x_text),
            _ => break, // more than two columns worth — atlas viewer is overflow-safe
        };

        // Sprite on the world console
        ctx.set_active_console(render::CONSOLE_WORLD);
        ctx.set(sprite_x, row, RGB::named(WHITE), RGB::named(BLACK), *idx);

        // Key + index label on the text console, at the matching text row.
        ctx.set_active_console(render::CONSOLE_TEXT);
        ctx.print_color(
            text_x,
            row * k,
            RGB::named(WHITE),
            RGB::named(BLACK),
            &format!("#{:>3} {}", idx, key),
        );
    }
}

pub fn draw_confirm_quit(ctx: &mut BTerm) {
    ctx.set_active_console(render::CONSOLE_TEXT);
    let (x, y, w, h) = (22, 20, 36, 9);
    ctx.draw_box(x, y, w, h, RGB::named(WHITE), RGB::named(BLACK));
    ctx.print_color(x + 2, y + 2, RGB::named(YELLOW), RGB::named(BLACK), "Leave off for now?");
    ctx.print(x + 2, y + 4, "Your progress is saved.");
    ctx.print_color(
        x + 2,
        y + h - 2,
        RGB::named(GRAY),
        RGB::named(BLACK),
        "y to quit, any other key to stay",
    );
}

pub fn draw_death(ctx: &mut BTerm, killed_by: Option<&str>) {
    ctx.set_active_console(render::CONSOLE_TEXT);
    let (x, y, w, h) = (15, 18, 50, 14);
    ctx.draw_box(x, y, w, h, RGB::named(WHITE), RGB::named(BLACK));
    ctx.print_color(
        x + 2,
        y + 2,
        RGB::named(RED),
        RGB::named(BLACK),
        "You die.",
    );
    // Named rather than hardcoded: this line used to say "wolves" whatever had
    // actually killed you, which was fine when wolves were the only threat and
    // actively confusing once bears, brigands and harbour brutes existed.
    let line = match killed_by {
        Some(name) => format!("The {name} drags your bones into the dark."),
        None => "Something drags your bones into the dark.".to_string(),
    };
    ctx.print(x + 2, y + 5, &line);
    ctx.print(x + 2, y + 7, "Your last save endures.");
    ctx.print_color(
        x + 2,
        y + h - 2,
        RGB::named(GRAY),
        RGB::named(BLACK),
        "[any key to quit; run again to load your save]",
    );
}
