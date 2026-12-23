//! 333's mark on the board's screen: three candles, the middle one taller. They
//! burn down over the round and stand whole again at the next, and their flames
//! say how the node is ([`Flames`]).

use crate::panel::Picture;

/// What the flames do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Flames {
    /// All three burn: the node is in touch.
    Lit,
    /// They catch one after another, again and again: something is under way.
    Catching,
    /// None burns: the board needs a person.
    Out,
}

/// The candles' left edges, widths, and the row they stand on.
const LEFT: [i32; 3] = [1, 14, 27];
const WIDE: i32 = 10;
const FLOOR: i32 = 41;
/// The wax of a whole candle and of one burnt down, side and middle.
const WHOLE: [i32; 3] = [23, 28, 23];
const BURNT: [i32; 3] = [7, 10, 7];

/// A flame's pictures, nine wide (the top bit of nine is the left pixel).
const TALL: usize = 12;
#[rustfmt::skip]
const FLAME: [[u16; TALL]; 4] = [
    [0b000010000, 0b000010000, 0b000111000, 0b000111000, 0b001111100, 0b001111100, 0b011101110, 0b011000110, 0b011000110, 0b011000110, 0b001101100, 0b000111000],
    [0b000000000, 0b000001000, 0b000011000, 0b000111000, 0b001111000, 0b001111100, 0b011101110, 0b011000110, 0b011000110, 0b011000110, 0b001101100, 0b000111000],
    [0b000000000, 0b000000000, 0b000010000, 0b000111000, 0b001111100, 0b001111100, 0b011101110, 0b011001110, 0b011000110, 0b011000110, 0b001101100, 0b000111000],
    [0b000000000, 0b000100000, 0b000110000, 0b000111000, 0b000111100, 0b001111100, 0b011101110, 0b011000110, 0b011000110, 0b011000110, 0b001101100, 0b000111000],
];
/// The order the pictures follow in, uneven as a flame is, and how long each stays.
const FLICKER: [usize; 11] = [0, 1, 0, 2, 3, 0, 3, 2, 1, 2, 0];
const FLICKER_MS: u64 = 130;
/// How long a candle takes to catch.
const CATCH_MS: u64 = 450;

/// Draws the candles at the left of the picture, `round` (done, of) burnt down.
pub(crate) fn draw(p: &mut Picture, now_ms: u64, flames: Flames, round: (u64, u64)) {
    let lit = match flames {
        Flames::Lit => 3,
        Flames::Out => 0,
        Flames::Catching => usize::try_from(now_ms / CATCH_MS % 5).unwrap_or(0).min(3),
    };
    let step = usize::try_from(now_ms / FLICKER_MS % 11).unwrap_or(0);
    for (i, ((left, whole), burnt)) in LEFT.into_iter().zip(WHOLE).zip(BURNT).enumerate() {
        let gone = i64::from(whole - burnt) * i64::try_from(round.0.min(round.1)).unwrap_or(0) / i64::try_from(round.1.max(1)).unwrap_or(1);
        let top = FLOOR - whole + i32::try_from(gone).unwrap_or(0);
        wax(p, left, top, i);
        if i < lit {
            let frame = FLICKER.get((step + 4 * i) % FLICKER.len()).and_then(|f| FLAME.get(*f));
            for (y, row) in (top - 13..).zip(frame.into_iter().flatten()) {
                for x in 0..9 {
                    if row & (0b1_0000_0000 >> x) != 0 {
                        p.pixel(left + x, y, true);
                    }
                }
            }
        } else {
            for y in top - 4..top {
                p.pixel(left + 4, y, true);
            }
        }
    }
}

/// One candle's wax: solid, its top corners round, a drip and a glint in it.
fn wax(p: &mut Picture, left: i32, top: i32, which: usize) {
    let drip = match which {
        0 => 7,
        1 => 2,
        _ => 6,
    };
    for y in top..FLOOR {
        for x in 0..WIDE - 1 {
            let corner = (y == top || y == FLOOR - 1) && (x == 0 || x == WIDE - 2);
            let glint = x == if drip == 2 { 6 } else { 2 } && y > top + 2 && y < FLOOR - 3;
            // The edge of the wax that ran down, and its round end.
            let run = y - top;
            let end = (FLOOR - top) / 2;
            let ran = run > 1 && run < end && x == drip - 1 || run == end && x == drip;
            p.pixel(left + x, y, !corner && !glint && !ran);
        }
    }
}
