use procraft_plugin::serde_json::{Value, json};
use procraft_plugin::{Error, Plugin, Result, call, commands, events, storage, ui};
use ui::Place;

const BRUSH: &str = "white_out_brush";
const BRUSH_CHANGE: &str = "brush.change";
const LAYER: &str = "balloon-white-out";

#[derive(Default)]
struct ComicWork {
    picking: bool,
}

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
    fn pick_brush(&mut self) -> Result<()> {
        events::subscribe(&[BRUSH_CHANGE])?;
        self.picking = true;
        ui::notice("Choose your white-out brush in the brush library.")
    }

    fn remember_brush(&mut self) -> Result<()> {
        let brush = call("brush.get", &Value::Null)?;
        let key = brush.get("brush").and_then(Value::as_i64).ok_or_else(|| bad_reply("Brush has no key."))?;
        let name = brush.get("name").and_then(Value::as_str).ok_or_else(|| bad_reply("Brush has no name."))?;
        storage::set(BRUSH, json!({ "key": key, "name": name }))?;
        events::unsubscribe(&[BRUSH_CHANGE])?;
        self.picking = false;
        ui::notice(&format!("White-out brush: {name}"))
    }

    fn prepare(&mut self) -> Result<()> {
        let saved = storage::get(BRUSH)?;
        let key = match saved {
            None => {
                self.pick_brush()?;
                return Ok(());
            }
            Some(brush) => brush.get("key").and_then(Value::as_i64).ok_or_else(|| bad_reply("Saved brush has no key."))?,
        };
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
        call("colour.set", &json!({ "rgb": 0xffffff }))?;
        call("tool.set", &json!({ "tool": "paint" }))?;
        match call("brushes.choose", &json!({ "brush": key })) {
            Err(error) if error.code == "not_found" => ui::notice("White-out brush is missing. Choose it again."),
            Err(error) => Err(error),
            Ok(_) => Ok(()),
        }
    }
}

impl Plugin for ComicWork {
    fn start(&mut self) -> Result<()> {
        for (command, label) in [("prepare", "White-out"), ("pick-brush", "Choose white-out brush")] {
            commands::register(command, label)?;
            ui::menu_item(&format!("{command}_card").replace('-', "_"), label, command, Place::Card)?;
            ui::menu_item(&format!("{command}_canvas").replace('-', "_"), label, command, Place::Canvas)?;
            match call("ui.quickmenu_item", &json!({ "id": command.replace('-', "_"), "label": label, "command": command })) {
                Err(error) if error.code == "unknown_method" || error.code == "unsupported" => {}
                Err(error) => return Err(error),
                Ok(_) => {}
            }
        }
        Ok(())
    }

    fn command(&mut self, name: &str, _args: Value) {
        let result = match name {
            "prepare" => self.prepare(),
            "pick-brush" => self.pick_brush(),
            _ => return,
        };
        report(result);
    }

    fn event(&mut self, event: &str, _fields: Value) {
        if event == BRUSH_CHANGE && self.picking {
            report(self.remember_brush());
        }
    }
}

procraft_plugin::export!(ComicWork);
