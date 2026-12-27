//! Canvas Extend, a plugin for ProCraft: the canvas grown outward — like Krita's Image ▸ Increase
//! Canvas Size — with the artwork anchored where you choose. Six commands in the Layers place of
//! the menu: grow left, right, top, bottom, around, and to an exact size. One command is one
//! undoable step.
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
use procraft_plugin::{Plugin, commands, ui};

/// Its commands, by their names, with what the menu calls them.
const COMMANDS: [(&str, &str); 6] = [
    ("extend-left", "Extend canvas left"),
    ("extend-right", "Extend canvas right"),
    ("extend-top", "Extend canvas top"),
    ("extend-bottom", "Extend canvas bottom"),
    ("extend-around", "Extend canvas around"),
    ("extend-to-size", "Extend canvas to size…"),
];

/// Its card's controls, by their keys.
const AMOUNT: &str = "amount";
const ANCHOR: &str = "anchor";
const ASK: &str = "ask";

/// What it says when the app's method it drives isn't there any more.
const MOVED: &str = "This app version moved Crop and Resize; update the Canvas Extend plugin.";
/// What it says when there is no artwork open, or the growth wouldn't grow.
const NO_DOCUMENT: &str = "Open an artwork first.";
const WOULD_SHRINK: &str = "Extend grows the canvas; use Crop and Resize to make it smaller.";
/// What its panels' buttons say.
const DO_IT: &str = "Do it";

/// A command waiting on its panel's Do it (`ask` on): which command, and the numbers its panel
/// holds now — the amount for a direction, the width and height for "to size".
struct Pending {
    name: &'static str,
    to_size: bool,
    amount: u32,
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
    /// A command waiting on its panel's Do it.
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

    fn asks(&self) -> bool {
        self.settings.get(ASK).and_then(Value::as_bool).unwrap_or(false)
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

    /// A command was run: with `ask` on, its panel first; else at once.
    fn run(&mut self, name: &str) {
        if self.supported == Some(false) {
            if !self.told {
                self.told = true;
                let _ = ui::notice(MOVED);
            }
            return;
        }
        let Some(info) = document::info().ok().filter(|info| info.open) else {
            let _ = ui::notice(NO_DOCUMENT);
            return;
        };
        let (cw, ch) = (info.width, info.height);
        let amount = self.amount();
        if self.asks() {
            let (width, height) = rect::to_size(cw, ch, amount);
            let to_size = name == "extend-to-size";
            self.pending = Some(Pending {
                name: match name {
                    "extend-left" => "extend-left",
                    "extend-right" => "extend-right",
                    "extend-top" => "extend-top",
                    "extend-bottom" => "extend-bottom",
                    "extend-to-size" => "extend-to-size",
                    _ => "extend-around",
                },
                to_size,
                amount,
                width: width.clamp(1, 100_000),
                height: height.clamp(1, 100_000),
            });
            let _ = self.show_panel(cw, ch);
            return;
        }
        match self.frame_for(name, cw, ch, amount, None) {
            Ok(frame) => self.grow(frame),
            Err(why) => {
                let _ = ui::notice(why);
            }
        }
    }

    /// The panel of the command waiting: what it is about to do, and a Do it.
    fn show_panel(&mut self, cw: u32, ch: u32) -> procraft_plugin::Result<()> {
        let pending = self.pending.as_ref().expect("a panel only for a waiting command");
        let panel = match pending.to_size {
            true => Panel::new("extend-size", "Extend canvas to size")
                .text(&format!("Canvas now {cw} × {ch}"))
                .slider("width", "Width", 1.0, 100_000.0, 1.0, pending.width as f32, "px")
                .slider("height", "Height", 1.0, 100_000.0, 1.0, pending.height as f32, "px")
                .button("do", DO_IT),
            false => Panel::new("extend-ask", "Extend the canvas")
                .text(&format!("Canvas now {cw} × {ch}"))
                .slider("amount", "Grow by", 1.0, 2000.0, 1.0, pending.amount as f32, "px")
                .button("do", DO_IT),
        };
        log(procraft_plugin::LogLevel::Info, &format!("panel for {}", pending.name));
        panel.show()
    }

    /// The panel's Do it, or a slider moved on it.
    fn panel_touched(&mut self, panel: &str, key: Option<&str>, value: f64) {
        let Some(pending) = self.pending.as_mut() else { return };
        match (panel, key) {
            ("extend-ask", Some("amount")) => pending.amount = value.round().clamp(1.0, 2000.0) as u32,
            ("extend-size", Some("width")) => pending.width = value.round().clamp(1.0, 100_000.0) as i64,
            ("extend-size", Some("height")) => pending.height = value.round().clamp(1.0, 100_000.0) as i64,
            (_, Some("do")) => {
                let pending = self.pending.take().expect("a panel only for a waiting command");
                let Some(info) = document::info().ok().filter(|info| info.open) else {
                    let _ = ui::notice(NO_DOCUMENT);
                    return;
                };
                let size = pending.to_size.then_some((pending.width, pending.height));
                match self.frame_for(pending.name, info.width, info.height, pending.amount, size) {
                    Ok(frame) => self.grow(frame),
                    Err(why) => {
                        let _ = ui::notice(why);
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
            let id = name.replace('-', "_");
            ui::menu_item(&id, label, name, Place::Layers)?;
        }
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
