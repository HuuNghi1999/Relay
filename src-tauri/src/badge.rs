//! The unread count drawn onto the tray icon. Windows tray icons have no badge
//! of their own, so it is painted into the pixels.

/// 3×5 digits and a plus sign, one row per byte, high bit on the left.
const GLYPHS: [[u8; 5]; 11] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b001, 0b010, 0b010],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
    [0b000, 0b010, 0b111, 0b010, 0b000],
];
const PLUS: usize = 10;
const RED: [u8; 4] = [0xD9, 0x30, 0x25, 0xFF];
const WHITE: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
/// The layout is designed on a 32 pixel icon.
const GRID: u32 = 32;

/// The text in the badge: none for zero, "99+" past two digits.
fn label(count: u32) -> Vec<usize> {
    match count {
        0 => Vec::new(),
        1..=9 => vec![count as usize],
        10..=99 => vec![(count / 10) as usize, (count % 10) as usize],
        _ => vec![9, 9, PLUS],
    }
}

pub fn tooltip(count: u32) -> String {
    match count {
        0 => "Relay".to_owned(),
        1 => "Relay — 1 unread conversation".to_owned(),
        n => format!("Relay — {n} unread conversations"),
    }
}

/// A copy of the RGBA icon with the count in its bottom right corner.
pub fn draw(rgba: &[u8], width: u32, height: u32, count: u32) -> Vec<u8> {
    let mut out = rgba.to_vec();
    let text = label(count);
    let size = width.min(height);
    if text.is_empty() || size < GRID / 2 || out.len() != (width * height * 4) as usize {
        return out;
    }
    // Pixels of the grid per pixel of a glyph, then the badge around the text.
    let dot = if text.len() < 3 { 3 } else { 2 };
    let glyphs = text.len() as u32;
    let text_width = glyphs * 3 * dot + (glyphs - 1) * dot;
    let badge_width = (text_width + 2 * dot).min(GRID);
    let badge_height = 5 * dot + 4;
    let (left, top) = (GRID - badge_width, GRID - badge_height);

    for y in 0..height {
        for x in 0..width {
            // Where this pixel falls on the 32 pixel grid.
            let (gx, gy) = (x * GRID / width, y * GRID / height);
            if gx < left || gy < top {
                continue;
            }
            let (bx, by) = (gx - left, gy - top);
            // Rounded corners.
            let edge_x = bx.min(badge_width - 1 - bx);
            let edge_y = by.min(badge_height - 1 - by);
            if edge_x + edge_y < 3 {
                continue;
            }
            let inked = bx
                .checked_sub(dot)
                .zip(by.checked_sub(2))
                .is_some_and(|(tx, ty)| {
                    let (column, row) = (tx / dot, ty / dot);
                    // Four columns per glyph: three of ink and a gap.
                    row < 5
                        && column % 4 < 3
                        && text.get((column / 4) as usize).is_some_and(|&g| {
                            GLYPHS[g][row as usize] & (0b100 >> (column % 4)) != 0
                        })
                });
            let at = ((y * width + x) * 4) as usize;
            out[at..at + 4].copy_from_slice(if inked { &WHITE } else { &RED });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn painted(out: &[u8], colour: [u8; 4]) -> usize {
        out.as_chunks::<4>()
            .0
            .iter()
            .filter(|p| **p == colour)
            .count()
    }

    #[test]
    fn nothing_is_drawn_when_nothing_is_unread() {
        let icon = vec![7; 32 * 32 * 4];
        assert_eq!(draw(&icon, 32, 32, 0), icon);
    }

    #[test]
    fn the_count_is_painted_in_the_bottom_right_corner() {
        let icon = vec![0; 32 * 32 * 4];
        for count in [1, 42, 466] {
            let out = draw(&icon, 32, 32, count);
            assert!(
                painted(&out, RED) > 0 && painted(&out, WHITE) > 0,
                "{count}"
            );
            assert_eq!(&out[..4], [0, 0, 0, 0], "the top left stays");
        }
        assert_ne!(draw(&icon, 32, 32, 1), draw(&icon, 32, 32, 2));
        // Past two digits every count looks the same.
        assert_eq!(draw(&icon, 32, 32, 100), draw(&icon, 32, 32, 466));
    }

    #[test]
    fn larger_icons_get_a_proportionally_larger_badge() {
        let small = painted(&draw(&vec![0; 32 * 32 * 4], 32, 32, 5), WHITE);
        let large = painted(&draw(&vec![0; 64 * 64 * 4], 64, 64, 5), WHITE);
        assert_eq!(large, small * 4);
    }

    #[test]
    fn the_tooltip_says_the_exact_count() {
        assert_eq!(tooltip(0), "Relay");
        assert_eq!(tooltip(1), "Relay — 1 unread conversation");
        assert_eq!(tooltip(466), "Relay — 466 unread conversations");
    }
}
