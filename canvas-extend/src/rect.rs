//! The frame each command crops to, in canvas pixels before the crop: pure over numbers, the
//! whole growth maths testable without the app. A frame may lie partly or wholly outside the
//! canvas — that is how the canvas grows: whatever the frame held beyond the old canvas becomes
//! new canvas.

/// One of the plugin's commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Left,
    Right,
    Top,
    Bottom,
    Around,
    /// Grown to the exact size `width × height`, the old canvas sitting at `anchor` inside the new.
    ToSize { width: i64, height: i64, anchor: Anchor },
}

/// Where the artwork sits when growing to an exact size: nine places, row by row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Middle,
    TopLeft,
    Top,
    TopRight,
    Left,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl Anchor {
    /// The one at `at` (0 to 8), as the card's `anchor` slider names them.
    pub fn at(at: i64) -> Anchor {
        match at {
            1 => Anchor::TopLeft,
            2 => Anchor::Top,
            3 => Anchor::TopRight,
            4 => Anchor::Left,
            5 => Anchor::Right,
            6 => Anchor::BottomLeft,
            7 => Anchor::Bottom,
            8 => Anchor::BottomRight,
            _ => Anchor::Middle,
        }
    }

    /// How far along each way the old canvas sits, 0 its start, ½ its middle, 1 its end.
    fn shares(self) -> (f64, f64) {
        match self {
            Anchor::Middle => (0.5, 0.5),
            Anchor::TopLeft => (0.0, 0.0),
            Anchor::Top => (0.5, 0.0),
            Anchor::TopRight => (1.0, 0.0),
            Anchor::Left => (0.0, 0.5),
            Anchor::Right => (1.0, 0.5),
            Anchor::BottomLeft => (0.0, 1.0),
            Anchor::Bottom => (0.5, 1.0),
            Anchor::BottomRight => (1.0, 1.0),
        }
    }
}

/// The frame `[left, top, width, height]` a command crops to on a canvas `cw × ch`, the amount `n`
/// canvas pixels. None where the command would not grow: a size no bigger than the canvas is
/// refused (the plugin says to use the app's own Crop and Resize to make it smaller).
pub fn frame(command: Command, cw: u32, ch: u32, n: u32) -> Option<[i64; 4]> {
    let (cw, ch, n) = (i64::from(cw), i64::from(ch), i64::from(n));
    if n == 0 {
        return None;
    }
    Some(match command {
        Command::Left => [-n, 0, cw + n, ch],
        Command::Right => [0, 0, cw + n, ch],
        Command::Top => [0, -n, cw, ch + n],
        Command::Bottom => [0, 0, cw, ch + n],
        Command::Around => [-n, -n, cw + 2 * n, ch + 2 * n],
        Command::ToSize { width, height, anchor } => {
            if width < cw || height < ch {
                return None;
            }
            let (x, y) = anchor.shares();
            let left = -(((width - cw) as f64) * x).round() as i64;
            let top = -(((height - ch) as f64) * y).round() as i64;
            [left, top, width, height]
        }
    })
}

/// The size "Extend canvas to size…" starts at on a canvas `cw × ch`: the canvas grown by `n` each
/// way (as "around" does).
pub fn to_size(cw: u32, ch: u32, n: u32) -> (i64, i64) {
    (i64::from(cw) + 2 * i64::from(n), i64::from(ch) + 2 * i64::from(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(command: Command, cw: u32, ch: u32, n: u32) -> [i64; 4] {
        frame(command, cw, ch, n).expect("grows")
    }

    #[test]
    fn each_direction_grows_that_way_with_the_artwork_where_it_was() {
        assert_eq!(f(Command::Left, 1000, 1000, 100), [-100, 0, 1100, 1000]);
        assert_eq!(f(Command::Right, 1000, 1000, 100), [0, 0, 1100, 1000]);
        assert_eq!(f(Command::Top, 1000, 1000, 100), [0, -100, 1000, 1100]);
        assert_eq!(f(Command::Bottom, 1000, 1000, 100), [0, 0, 1000, 1100]);
        assert_eq!(f(Command::Around, 1000, 1000, 100), [-100, -100, 1200, 1200]);
    }

    #[test]
    fn to_size_places_the_old_canvas_at_the_anchor() {
        let at = |anchor| Command::ToSize { width: 1200, height: 1200, anchor };
        assert_eq!(f(at(Anchor::Middle), 1000, 1000, 100), [-100, -100, 1200, 1200]);
        assert_eq!(f(at(Anchor::TopLeft), 1000, 1000, 100), [0, 0, 1200, 1200]);
        assert_eq!(f(at(Anchor::Top), 1000, 1000, 100), [-100, 0, 1200, 1200]);
        assert_eq!(f(at(Anchor::TopRight), 1000, 1000, 100), [-200, 0, 1200, 1200]);
        assert_eq!(f(at(Anchor::Left), 1000, 1000, 100), [0, -100, 1200, 1200]);
        assert_eq!(f(at(Anchor::Right), 1000, 1000, 100), [-200, -100, 1200, 1200]);
        assert_eq!(f(at(Anchor::BottomLeft), 1000, 1000, 100), [0, -200, 1200, 1200]);
        assert_eq!(f(at(Anchor::Bottom), 1000, 1000, 100), [-100, -200, 1200, 1200]);
        assert_eq!(f(at(Anchor::BottomRight), 1000, 1000, 100), [-200, -200, 1200, 1200]);
    }

    #[test]
    fn an_uneven_growth_rounds_to_whole_pixels_about_the_middle() {
        // 16 grown onto 10: the middle share of 6 is 3
        let at = |w| Command::ToSize { width: w, height: w, anchor: Anchor::Middle };
        assert_eq!(f(at(16), 10, 10, 1), [-3, -3, 16, 16]);
        // 14 grown onto 10: the middle share of 4 is 2
        assert_eq!(f(at(14), 10, 10, 1), [-2, -2, 14, 14]);
    }

    #[test]
    fn nothing_to_do_and_no_shrinking_are_refused() {
        assert_eq!(frame(Command::Left, 1000, 1000, 0), None, "an amount of 0 does nothing");
        assert_eq!(frame(Command::Around, 1000, 1000, 0), None);
        // a size no bigger than the canvas would be a crop: not this plugin's to do
        assert_eq!(frame(Command::ToSize { width: 999, height: 1200, anchor: Anchor::Middle }, 1000, 1000, 1), None);
        assert_eq!(frame(Command::ToSize { width: 1200, height: 999, anchor: Anchor::Middle }, 1000, 1000, 1), None);
        assert!(frame(Command::ToSize { width: 1000, height: 1000, anchor: Anchor::Middle }, 1000, 1000, 1).is_some());
    }

    #[test]
    fn the_anchor_names_read_as_the_card_orders_them() {
        assert_eq!(Anchor::at(0), Anchor::Middle);
        assert_eq!(Anchor::at(1), Anchor::TopLeft);
        assert_eq!(Anchor::at(8), Anchor::BottomRight);
        assert_eq!(Anchor::at(9), Anchor::Middle, "past the end: the middle");
        assert_eq!(Anchor::at(-1), Anchor::Middle);
    }
}
