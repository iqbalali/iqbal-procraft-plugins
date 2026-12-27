//! Canvas Extend, a plugin for ProCraft: the canvas grown outward — like Krita's Image ▸ Increase
//! Canvas Size — with the artwork anchored where you choose. One row on its menu: **Extend
//! canvas…** opens a panel with the four directions as buttons side by side, and Around and To
//! size beside them. The four directions, Around, and To size are commands too (for keys, pen
//! buttons and the QuickMenu). One growth is one undoable step.
//!
//! The growth drives the app's own crop (see [`crop`]): a frame that reaches past the canvas's
//! edges is the canvas as it would grow, and cropping to it grows the canvas. The new area starts
//! as the artwork's background colour, as the app's own Crop and Resize shows beyond the canvas
//! (transparency there is a goal for a later version).
//!
//! The generated `app.canvas.*` tier may change with the app: at start the plugin asks `app.api`
//! whether the method it drives is still there, and if it isn't, it says so once and does nothing
//! rather than half-work (see `crop.rs`, the one module to retarget).

mod crop;
mod rect;

use procraft_plugin::document;
use procraft_plugin::serde_json::{Map, Value, json};
use procraft_plugin::ui::{Panel, Place};
use procraft_plugin::{Plugin, call, commands, ui};

/// Its commands, by their names, with what they are called wherever they are listed.
const COMMANDS: [(&str, &str); 7] = [
    ("extend-left", "Extend canvas left"),
    ("extend-right", "Extend canvas right"),
    ("extend-top", "Extend canvas top"),
    ("extend-bottom", "Extend canvas bottom"),
    ("extend-around", "Extend canvas around"),
    ("extend-to-size", "Extend canvas to size…"),
    ("extend-menu", "Extend canvas…"),
];

/// Its card's controls, by their keys.
const AMOUNT: &str = "amount";
const ANCHOR: &str = "anchor";

/// What it says when the app's method it drives isn't there any more.
const MOVED: &str = "This app version moved Crop and Resize; update the Canvas Extend plugin.";
/// What it says when there is no artwork open, or the growth wouldn't grow.
const NO_DOCUMENT: &str = "Open an artwork first.";
const WOULD_SHRINK: &str = "Extend grows the canvas; use Crop and Resize to make it smaller.";
/// What its panel's button says.
const DO_IT: &str = "Do it";

/// The size asked of "to size", while its panel is up.
struct Pending {
    width: i64,
    height: i64,
}

#[derive(Default)]
struct CanvasExtend {
    settings: Map<String, Value>,
    /// Whether the app's method list had what this plugin drives, as it last asked.
    supported: Option<bool>,
    /// Told that the app moved its crop, since the plugin was turned on.
    told: bool,
    /// The size its "to size" panel holds now.
    pending: Option<Pending>,
}

fn log(level: procraft_plugin::LogLevel, text: &str) {
    procraft_plugin::log(level, text);
}

impl CanvasExtend {
    fn number(&self, key: &str, starts: f64) -> f64 {
        self.settings.get(key).and_then(Value::as_f64).unwrap_or(starts)
    }

    fn amount(&self) -> u32 {
        self.number(AMOUNT, 200.0).round().clamp(0.0, 100_000.0) as u32
    }

    fn anchor(&self) -> rect::Anchor {
        rect::Anchor::at(self.number(ANCHOR, 0.0).round() as i64)
    }

    /// The frame the command named `name` comes to on a canvas `cw × ch`: the amount for a
    /// direction, the width and height asked for "to size" (none yet: the amount grown each way).
    fn frame_for(&self, name: &str, cw: u32, ch: u32, amount: u32, size: Option<(i64, i64)>) -> Result<[i64; 4], &'static str> {
        let command = match name {
            "extend-left" => rect::Command::Left,
            "extend-right" => rect::Command::Right,
            "extend-top" => rect::Command::Top,
            "extend-bottom" => rect::Command::Bottom,
            "extend-around" => rect::Command::Around,
            "extend-to-size" => {
                let (grown_w, grown_h) = rect::to_size(cw, ch, amount);
                let (width, height) = size.unwrap_or((grown_w, grown_h));
                rect::Command::ToSize { width, height, anchor: self.anchor() }
            }
            _ => return Err(NO_DOCUMENT),
        };
        rect::frame(command, cw, ch, amount).ok_or(WOULD_SHRINK)
    }

    /// Grows the canvas by the frame, or says why not.
    fn grow(&mut self, frame: [i64; 4]) {
        match crop::crop_to(frame) {
            Ok(()) => log(procraft_plugin::LogLevel::Info, "the canvas grown"),
            Err(why) => {
                let _ = ui::notice(&format!("The canvas couldn't be grown: {why}"));
            }
        }
    }

    /// The artwork open, or a notice and none.
    fn artwork(&mut self) -> Option<(u32, u32)> {
        match document::info().ok().filter(|info| info.open) {
            Some(info) => Some((info.width, info.height)),
            None => {
                let _ = ui::notice(NO_DOCUMENT);
                None
            }
        }
    }

    /// A command was run: the four directions and Around grow at once, To size opens its panel,
    /// and the panel's own command opens the panel of buttons.
    fn run(&mut self, name: &str) {
        if self.supported == Some(false) {
            if !self.told {
                self.told = true;
                let _ = ui::notice(MOVED);
            }
            return;
        }
        if name == "extend-menu" {
            self.show_panel();
            return;
        }
        let Some((cw, ch)) = self.artwork() else { return };
        let amount = self.amount();
        if name == "extend-to-size" {
            let (width, height) = rect::to_size(cw, ch, amount);
            self.pending = Some(Pending { width: width.clamp(1, 100_000), height: height.clamp(1, 100_000) });
            let _ = self.show_size_panel(cw, ch);
            return;
        }
        match self.frame_for(name, cw, ch, amount, None) {
            Ok(frame) => self.grow(frame),
            Err(why) => {
                let _ = ui::notice(why);
            }
        }
    }

    /// The panel of buttons: the canvas's size, then one row — the four directions side by side,
    /// Around and To size beside them.
    fn show_panel(&mut self) {
        let Some((cw, ch)) = self.artwork() else { return };
        let rows = json!([
            { "type": "text", "text": format!("Canvas now {cw} × {ch}") },
            { "type": "buttons", "label": "Grow",
              "buttons": ["◀", "▶", "▲", "▼", "Around", "To size…"] },
        ]);
        if let Err(e) = call("ui.show_panel", &json!({ "id": "extend", "title": "Extend canvas", "rows": rows })) {
            log(procraft_plugin::LogLevel::Warning, &format!("the panel: {e}"));
        }
    }

    /// The panel of "to size": the canvas's size, the width and height asked, and a Do it.
    fn show_size_panel(&mut self, cw: u32, ch: u32) -> procraft_plugin::Result<()> {
        let pending = self.pending.as_ref().expect("its panel only for a waiting size");
        Panel::new("extend-size", "Extend canvas to size")
            .text(&format!("Canvas now {cw} × {ch}"))
            .slider("width", "Width", 1.0, 100_000.0, 1.0, pending.width as f32, "px")
            .slider("height", "Height", 1.0, 100_000.0, 1.0, pending.height as f32, "px")
            .button("do", DO_IT)
            .show()
    }

    /// The panel's buttons and sliders.
    fn panel_touched(&mut self, panel: &str, key: Option<&str>, value: f64) {
        let at = value.round() as i64;
        match (panel, key) {
            // the four directions, Around, and To size, side by side
            ("extend", None) => match at {
                1..=4 => {
                    let name = ["extend-left", "extend-right", "extend-top", "extend-bottom"][at as usize - 1];
                    if let Some((cw, ch)) = self.artwork() {
                        match self.frame_for(name, cw, ch, self.amount(), None) {
                            Ok(frame) => self.grow(frame),
                            Err(why) => {
                                let _ = ui::notice(why);
                            }
                        }
                    }
                }
                5 => self.run("extend-around"),
                6 => self.run("extend-to-size"),
                _ => {}
            },
            ("extend-size", Some("width")) => {
                if let Some(pending) = self.pending.as_mut() {
                    pending.width = value.round().clamp(1.0, 100_000.0) as i64;
                }
            }
            ("extend-size", Some("height")) => {
                if let Some(pending) = self.pending.as_mut() {
                    pending.height = value.round().clamp(1.0, 100_000.0) as i64;
                }
            }
            ("extend-size", Some("do")) => {
                let Some(pending) = self.pending.take() else { return };
                let Some((cw, ch)) = self.artwork() else { return };
                let command =
                    rect::Command::ToSize { width: pending.width, height: pending.height, anchor: self.anchor() };
                match rect::frame(command, cw, ch, self.amount()) {
                    Some(frame) => self.grow(frame),
                    None => {
                        let _ = ui::notice(WOULD_SHRINK);
                    }
                }
            }
            _ => {}
        }
    }
}

impl Plugin for CanvasExtend {
    fn start(&mut self) -> procraft_plugin::Result<()> {
        self.settings = ui::setting_values()?;
        // the generated tier may change with the app: check before anything is offered
        self.supported = Some(match app_api_has_crop() {
            Ok(supported) => supported,
            Err(e) => {
                log(procraft_plugin::LogLevel::Warning, &format!("app.api: {e}"));
                false
            }
        });
        for (name, label) in COMMANDS {
            commands::register(name, label)?;
        }
        ui::menu_item("extend_menu", "Extend canvas…", "extend-menu", Place::Layers)?;
        if self.supported == Some(false) {
            let _ = ui::notice(MOVED);
            self.told = true;
        }
        Ok(())
    }

    fn command(&mut self, name: &str, _args: Value) {
        self.run(name);
    }

    fn setting(&mut self, key: &str, value: Value) {
        self.settings.insert(key.to_owned(), value);
    }

    fn panel(&mut self, panel: &str, key: Option<&str>, value: f64) {
        self.panel_touched(panel, key, value);
    }

    fn panel_closed(&mut self, _panel: &str) {
        self.pending = None;
    }
}

/// Whether `app.api` lists the method this plugin drives.
fn app_api_has_crop() -> procraft_plugin::Result<bool> {
    Ok(crop::listed(&procraft_plugin::call("app.api", &json!(null))?))
}

procraft_plugin::export!(CanvasExtend);
