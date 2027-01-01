//! Comic Work, a plugin for the Craft apps: it fills what is selected white, on a layer of the
//! white-out's own, ready for a comic page's balloons to be cleaned up; applies a text style kept
//! in the app to the tapped text; and numbers the pages of a stack — as they are made, or all at
//! once. Everything is its own work, through the app's generic methods (`docs/plugins/v2.md`).
//!
//! - **White-out fill** (beside Color Fill in the selection tool's options): it finds or makes the
//!   `balloon-white-out` layer, selects it, and fills the selection white through the app's own
//!   fill (one undo step, as Color Fill fills and lets go of the selection).
//! - **Apply text style**: the style kept under a preset, taken onto the text under where the
//!   QuickMenu was opened — its letters, its place and its size stay.
//! - **Number pages** (in the gallery's overflow): the stack the overflow was opened on has its
//!   pages named `001`, `002`, ... in the gallery's order, through the app's `gallery.rename`,
//!   leaving out the pages already named what they would be (the app's own empty-name rule keeps a
//!   rename from clobbering a page rightly named; one it can't reach — gone, or being written — is
//!   said and the rest carry on).
//! - **Number new pages**: the first save of an artwork the
//!   gallery doesn't have yet, put in a stack that has numbered pages among it, is named one past
//!   the highest number there (`001`, `002`, ...) — instead of Untitled — while it is still open
//!   (`app.canvas.set_name`), so the name is one undo-able step and its file follows; and it is
//!   moved to its numerical place, just after the page numbered one less (through
//!   `gallery.move`, the app's own drag's move), not left first where the gallery puts a new one.
//!   A page the person named, and a loose page, keep their names. Nothing is ever renamed again.
//!
//! The gallery's order is the one order: numbering takes it whole at every read (`sync`), and
//! nothing of the order is kept in the plugin's storage.

mod number;
mod order;

use order::{AsListed, Order};
use procraft_plugin::serde_json::{self, Value, json};
use procraft_plugin::{Error, LogLevel, Plugin, Result, app, call, commands, events, gallery, storage, ui};
use serde::de::DeserializeOwned;
use std::collections::{BTreeSet};
use ui::Place;

const LAYER: &str = "balloon-white-out";
/// The fill's icon, drawn on the icons' 24-unit grid at about half of it, as the app's own row
/// icons carry padding in their larger grid: a paint bucket tipped to pour, its empty middle
/// showing and one drip falling beside its lip.
const FILL_ICON: &str = "M14.32 12.09 L9.85 7.62 L9.14 8.33 L10.33 9.52 L7.76 12.09 \
    C7.46 12.39 7.46 12.87 7.76 13.16 L10.51 15.9 C10.65 16.05 10.85 16.12 11.04 16.12 \
    C11.23 16.12 11.42 16.05 11.57 15.9 L14.32 13.16 C14.61 12.87 14.61 12.39 14.32 12.09 Z \
    M8.64 12.62 L11.04 10.23 L13.43 12.62 L8.64 12.62 Z \
    M15.54 13.38 C15.54 13.38 14.54 14.46 14.54 15.38 C14.54 15.93 14.99 16.38 15.54 16.38 \
    C16.09 16.38 16.54 15.93 16.54 15.38 C16.54 14.46 15.54 13.38 15.54 13.38 Z";
/// The app's name for an artwork it hasn't named.
const UNTITLED: &str = "Untitled Artwork";
/// What a page just saved that the gallery doesn't list yet is tried again after, and how many times.
const AGAIN: u32 = 1_000;
const MOST_TRIES: u32 = 5;
/// What is kept in storage, by key.
const KEPT_SEEN: &str = "seen";

#[derive(Default)]
struct ComicWork {
    /// Whether this app answers `app.canvas.set_name` (asked once as it starts).
    set_name_ok: bool,
    /// The order of every stack's pages, as the gallery has them.
    order: Order,
    /// Every page the gallery has had, so a new page's first save is known from a later save.
    seen: BTreeSet<String>,
    /// A page just saved that the gallery doesn't list yet: tried again before long.
    retry: Option<(String, u32)>,
    retry_timer: Option<u64>,
}

fn bad_reply(message: &str) -> Error {
    Error { code: "bad_reply".into(), message: message.into() }
}

fn log(level: LogLevel, text: &str) {
    procraft_plugin::log(level, text);
}

fn report(result: Result<()>) {
    if let Err(error) = result {
        let text = format!("Comic Work: {}", error.message);
        if let Err(notice_error) = ui::notice(&text) {
            log(LogLevel::Error, &format!("{text}; {notice_error}"));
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

    fn kept<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        storage::get(key).ok().flatten().and_then(|v| serde_json::from_value(v).ok())
    }

    fn keep_seen(&self) {
        let seen: Vec<&String> = self.seen.iter().collect();
        if let Err(e) = storage::set(KEPT_SEEN, json!(seen)) {
            log(LogLevel::Warning, &format!("keeping what was seen: {e}"));
        }
    }

    /// Whether this app answers `app.canvas.set_name`: asked once, of what `app.api` lists.
    fn probe_set_name(&mut self) {
        self.set_name_ok = app::api().ok().is_some_and(|api| {
            api.get("methods").and_then(Value::as_array).is_some_and(|methods| {
                methods.iter().any(|m| m.get("name").and_then(Value::as_str) == Some("app.canvas.set_name"))
            })
        });
        if !self.set_name_ok {
            log(LogLevel::Warning, "this app doesn't answer app.canvas.set_name: new pages keep their names");
        }
    }

    /// The gallery read: its pages made so here — the order taken whole, names followed, pages
    /// gone taken off, every page known as seen and by its revision. Whether anything changed.
    fn sync(&mut self) -> bool {
        let Ok(documents) = gallery::list() else { return false };
        let listed: Vec<AsListed<'_>> = documents
            .iter()
            .map(|d| AsListed { id: d.document.as_str(), stack: d.stack.as_deref(), name: d.name.as_str() })
            .collect();
        for d in &documents {
            self.seen.insert(d.document.clone());
        }
        self.seen.retain(|id| documents.iter().any(|d| &d.document == id));
        self.order.sync(&listed)
    }

    /// The next try at a page just saved, a moment from now.
    fn wake_retry(&mut self) {
        if self.retry_timer.is_none()
            && let Ok(timer) = procraft_plugin::timers::after(AGAIN)
        {
            self.retry_timer = Some(timer);
        }
    }

    /// A page just saved that the gallery doesn't list yet looked for again: numbered once it is
    /// there, given up after a few tries (the gallery's next read picks it up all the same).
    fn look_again(&mut self) {
        let Some((id, tries)) = self.retry.take() else { return };
        if !self.new_page(&id) && tries + 1 < MOST_TRIES {
            self.retry = Some((id, tries + 1));
            self.wake_retry();
        }
    }

    /// The page `id` just made, now the gallery lists it: named one past the stack's highest
    /// number (instead of Untitled) where the stack has numbered pages among it, left Untitled
    /// where it hasn't, and put in its numerical place — just after the page numbered one less,
    /// not first where the gallery puts a new one. Whether it was there.
    fn new_page(&mut self, id: &str) -> bool {
        let Ok(documents) = gallery::list() else { return false };
        let Some(doc) = documents.iter().find(|d| d.document == id) else { return false };
        let mut named = doc.name.clone();
        let mut place = None;
        if let Some(stack) = doc.stack.as_deref() {
            let listed: Vec<AsListed<'_>> = documents
                .iter()
                .map(|d| AsListed { id: d.document.as_str(), stack: d.stack.as_deref(), name: d.name.as_str() })
                .collect();
            // the gallery's order taken whole; nothing to keep, the next read says the same
            let _ = self.order.sync(&listed);
            let others: Vec<&str> = self
                .order
                .stack(stack)
                .unwrap_or(&[])
                .iter()
                .filter(|p| p.id != id)
                .map(|p| p.name.as_str())
                .collect();
            if doc.name == UNTITLED && number::any_numbered(&others) && self.set_name_ok {
                let next = number::next_number(&others);
                let at = number::place_after(&others, next.parse().unwrap_or(1));
                match app::method("canvas.set_name", &json!({ "name": next })) {
                    Ok(_) => {
                        named = next;
                        // the gallery puts a new artwork first (newest first): asked to move it
                        // to its numerical place instead, the same move the app's own drag makes,
                        // so what the gallery keeps of the order is kept the same way
                        if let Err(e) = gallery::move_page(id, Some(stack), at as i64) {
                            log(LogLevel::Warning, &format!("placing the new page: {e}"));
                        }
                        place = Some(at);
                    }
                    Err(e) => log(LogLevel::Warning, &format!("naming the new page: {e}")),
                }
            }
            match place {
                Some(at) => {
                    self.order.attach_at(stack, id, &named, at);
                }
                None => {
                    self.order.attach(stack, id, &named);
                }
            }
            self.order.renamed(id, &named);
        }
        true
    }

    /// The stack the gallery's overflow was opened on numbered: its pages named `001`, `002`, ...
    /// in the gallery's order, the ones already named rightly left out. A page the app can't
    /// rename (gone, or being written) is said, and the rest carry on.
    fn number_pages(&mut self, stack: Option<&str>) -> Result<()> {
        let Ok(documents) = gallery::list() else { return Ok(()) };
        let _ = self.sync();
        let stack = match stack.map(str::to_owned) {
            Some(stack) => Some(stack),
            // no stack said (an older app): the open document's stack, if it is in one
            None => documents.iter().find(|d| d.open).and_then(|d| d.stack.clone()),
        };
        let Some(stack) = stack else { return ui::notice("Open a stack and try again from inside it.") };
        let Some(pages) = self.order.stack(&stack).map(|p| p.to_vec()) else {
            return ui::notice("That stack has no pages to number.");
        };
        let names: Vec<&str> = pages.iter().map(|p| p.name.as_str()).collect();
        let work: Vec<(String, usize, String)> = number::plan(&names)
            .into_iter()
            .filter_map(|r| {
                let page = pages.get(r.at)?;
                Some((page.id.clone(), r.at, r.name))
            })
            .collect();
        let mut missed = 0usize;
        for (id, at, name) in work {
            match gallery::rename(&id, &name) {
                Ok(()) => {
                    self.order.renamed(&id, &name);
                }
                Err(e) if e.code == "not_found" || e.code == "busy" => missed += 1,
                Err(e) => log(LogLevel::Warning, &format!("naming page {at} {}: {e}", name)),
            }
        }
        if missed > 0 {
            let _ = ui::notice(if missed == 1 {
                "One page couldn't be named just now — the rest were. Try again for it."
            } else {
                "Some pages couldn't be named just now — the rest were. Try again for those."
            });
        } else {
            let _ = ui::notice("Pages numbered.");
        }
        Ok(())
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
        if let Some(seen) = self.kept::<Vec<String>>(KEPT_SEEN) {            self.seen = seen.into_iter().collect();
        }
        self.probe_set_name();
        // the gallery's overflow row: said softly, as an app without the place would rather not
        // hear of it
        commands::register("renumber-pages", "Renumber pages")?;
        if let Err(e) = ui::menu_item("renumber_pages", "Renumber pages", "renumber-pages", Place::Gallery) {
            log(LogLevel::Warning, &format!("registering Renumber pages in the gallery: {e}"));
        }
        let told = vec![events::GALLERY_OPEN, events::DOCUMENT_SAVE];
        events::subscribe(&told)?;
        self.sync();
        self.keep_seen();
        Ok(())
    }

    fn command(&mut self, name: &str, args: Value) {
        let result = match name {
            "white-out" => self.white_out(),
            "apply-preset" => self.apply_preset(&args),
            "renumber-pages" => self.number_pages(args.get("stack").and_then(Value::as_str)),
            _ => return,
        };
        report(result);
    }

    fn event(&mut self, event: &str, fields: Value) {
        match event {
            events::DOCUMENT_SAVE => {
                if let Some(id) = fields.get("document").and_then(Value::as_str)
                    && !self.seen.contains(id)
                {
                    self.seen.insert(id.to_owned());
                    self.keep_seen();
                    if !self.new_page(id) {
                        self.retry = Some((id.to_owned(), 0));
                        self.wake_retry();
                    }
                }
            }
            events::GALLERY_OPEN => {
                if self.sync() {
                    self.keep_seen();
                }
            }
            _ => {}
        }
    }

    fn timer(&mut self, timer: u64) {
        if self.retry_timer == Some(timer) {
            self.retry_timer = None;
            self.look_again();
        }
    }
}

procraft_plugin::export!(ComicWork);
