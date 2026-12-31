//! Comic Work, a plugin for the Craft apps: it fills what is selected white, on a layer of the
//! white-out's own, ready for a comic page's balloons to be cleaned up; and applies a text style
//! kept in the app to the tapped text.
//!
//! The white-out fill sits beside Color Fill in the selection tool's options: it finds or makes
//! the `balloon-white-out` layer, selects it, and fills the selection white through the app's own
//! fill (one undo step, as Color Fill fills and lets go of the selection).

use procraft_plugin::serde_json::{Value, json};
use procraft_plugin::{Error, Plugin, Result, call, commands, ui};
use ui::Place;

const LAYER: &str = "balloon-white-out";
/// The fill's icon, drawn on the icons' 24-unit grid: a swatch with its white centre showing.
const FILL_ICON: &str = "M2 2h20v20H2z M6 6h12v12H6z M10 10h4v4h-4z";

#[derive(Default)]
struct ComicWork;

fn bad_reply(message: &str) -> Error {
    Error { code: "bad_reply".into(), message: message.into() }
}

fn report(result: Result<()>) {
    if let Err(error) = result {
        let text = format!("Comic Work: {}", error.message);
        if let Err(notice_error) = ui::notice(&text) {
            procraft_plugin::log(procraft_plugin::LogLevel::Error, &format!("{text}; {notice_error}"));
        }
    }
}

fn select_layer(id: u64) -> Result<()> {
    let reply = call("layers.select", &json!({ "id": id }))?;
    if reply.get("done").and_then(Value::as_bool) != Some(true) {
        return Err(bad_reply("Couldn't select the white-out layer."));
    }
    Ok(())
}

impl ComicWork {
    /// White-out fill: the white-out layer found or made and selected, what is selected filled
    /// white on it, as Color Fill fills (one undo step, the selection ended).
    fn white_out(&self) -> Result<()> {
        let layers = call("layers.list", &Value::Null)?;
        let layers = layers.as_array().ok_or_else(|| bad_reply("Invalid layers list."))?;
        let layer = layers.iter().find(|layer| layer.get("name").and_then(Value::as_str) == Some(LAYER));
        let id = match layer {
            Some(layer) => {
                if layer.get("kind").and_then(Value::as_str) != Some("paint")
                    || layer.get("locked").and_then(Value::as_bool) != Some(false)
                {
                    return Err(bad_reply("The white-out layer must be an unlocked paint layer."));
                }
                layer.get("id").and_then(Value::as_u64).ok_or_else(|| bad_reply("Layer has no id."))?
            }
            None => call("layers.add", &json!({ "name": LAYER }))?
                .get("id").and_then(Value::as_u64).ok_or_else(|| bad_reply("New layer has no id."))?,
        };
        select_layer(id)?;
        match call("fill.selection", &json!({ "colour": 0xffffff })) {
            Err(error) if error.code == "refused" => {
                ui::notice("Select something first, then fill it white.")
            }
            other => other.map(|_| ()),
        }
    }

    /// The text style kept under a preset, taken onto the text under where the QuickMenu was
    /// opened: its letters, its place and its size stay.
    fn apply_preset(&self, args: &Value) -> Result<()> {
        let at = (args.get("x").and_then(Value::as_f64), args.get("y").and_then(Value::as_f64));
        let presets = call("text.presets.list", &Value::Null)?
            .get("presets").and_then(Value::as_array).cloned().unwrap_or_default();
        let (one, more) = match presets.as_slice() {
            [] => return ui::notice("No text style is kept yet. Keep one with text.presets.save."),
            [one] => (one, None),
            many => (&many[0], Some(many.len() - 1)),
        };
        let id = one.get("id").and_then(Value::as_str).ok_or_else(|| bad_reply("A kept style has no id."))?;
        let (layer, select) = match at {
            (Some(x), Some(y)) => {
                let layers = call("layers.at", &json!({ "x": x, "y": y }))?
                    .get("layers").and_then(Value::as_array).cloned().unwrap_or_default();
                let text = layers.into_iter().find_map(|id| {
                    call("layers.list", &Value::Null).ok()?.as_array()?.iter()
                        .find(|layer| layer.get("id").and_then(Value::as_u64) == id.as_u64())
                        .filter(|layer| layer.get("kind").and_then(Value::as_str) == Some("text"))
                        .and_then(|layer| layer.get("id").and_then(Value::as_u64))
                });
                match text {
                    Some(id) => (Some(id), true),
                    None => return ui::notice("No text under there. Tap on your text, then try again."),
                }
            }
            _ => (None, false),
        };
        call("text.presets.apply", &json!({ "id": id, "layer": layer, "select": select }))?;
        match more {
            Some(n) => ui::notice(&format!("Text style applied. {} more kept: ask for one by its name.", n)),
            None => ui::notice("Text style applied."),
        }
    }
}

impl Plugin for ComicWork {
    fn start(&mut self) -> Result<()> {
        for (command, label, place, icon) in
            [("white-out", "White-out Fill", Place::Selection, Some(FILL_ICON)), ("apply-preset", "Apply text style", Place::Canvas, None)]
        {
            commands::register(command, label)?;
            // a row's id, of lowercase letters, digits and _
            let id = command.replace('-', "_");
            match icon {
                Some(icon) => ui::menu_item_icon(&id, label, command, place, icon)?,
                None => ui::menu_item(&id, label, command, place)?,
            }
            match call("ui.quickmenu_item", &json!({ "id": id, "label": label, "command": command })) {
                Err(error) if error.code == "unknown_method" || error.code == "unsupported" => {}
                Err(error) => return Err(error),
                Ok(_) => {}
            }
        }
        Ok(())
    }

    fn command(&mut self, name: &str, args: Value) {
        let result = match name {
            "white-out" => self.white_out(),
            "apply-preset" => self.apply_preset(&args),
            _ => return,
        };
        report(result);
    }
}

procraft_plugin::export!(ComicWork);
