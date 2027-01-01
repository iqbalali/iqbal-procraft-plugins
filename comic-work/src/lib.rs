//! Comic Work, a plugin for the Craft apps: it fills what is selected white, on a layer of the
//! white-out's own, ready for a comic page's balloons to be cleaned up; applies a text style kept
//! in the app to the tapped text; and numbers the pages of a stack — as they are made, or all at
//! once — showing them in a side panel of thumbnails. Everything is its own work, through the
//! app's generic methods (`docs/plugins/v2.md`).
//!
//! - **White-out fill** (beside Color Fill in the selection tool's options): it finds or makes the
//!   `balloon-white-out` layer, selects it, and fills the selection white through the app's own
//!   fill (one undo step, as Color Fill fills and lets go of the selection).
//! - **Apply text style**: the style kept under a preset, taken onto the text under where the
//!   QuickMenu was opened — its letters, its place and its size stay.
//! - **The gallery panel** (in the Actions panel's Canvas tab): a panel of the plugin's own page,
//!   shown where the app shows its panels, at the right of the screen, 360 points wide and as tall
//!   as it may be. It shows a stack's pages as a gallery of thumbnails — each page's picture, as
//!   the app's own gallery shows it, got by having the page's package written into the plugin's own
//!   folder, unpacked, and its preview PNG read out (`QuickLook/Thumbnail.png`), kept by page and
//!   revision. The stack is picked in the header; a refresh button reads the gallery again, and the
//!   gallery being opened does the same. A slider in the footer makes the thumbnails bigger and
//!   smaller, never wider than the panel.
//! - **Number pages** (in the footer): the stack shown has its pages named `001`, `002`, ... in
//!   the gallery's order, through the app's `gallery.rename`, leaving out the pages already named
//!   what they would be (the app's own empty-name rule keeps a rename from clobbering a page
//!   rightly named; one it can't reach — gone, or being written — is said and the rest carry on).
//! - **Number new pages** (its card's switch, off at first): the first save of an artwork the
//!   gallery doesn't have yet, put in a stack whose pages all have numbers, is named one past the
//!   highest number there (`001`, `002`, ...) — instead of Untitled — while it is still open
//!   (`app.canvas.set_name`), so the name is one undo-able step and its file follows. A page the
//!   person named, and a loose page, keep their names. Nothing is ever renamed again.
//!
//! The gallery's order is the one order: the panel takes it whole at every read (`sync`), and
//! nothing of the order is kept in the plugin's storage.

mod number;
mod order;
mod thumbs;

use order::{AsListed, Order};
use procraft_plugin::serde_json::{self, Value, json};
use procraft_plugin::{
    Error, LogLevel, Plugin, Result, app, base64, call, commands, events, gallery, storage, timers,
    ui,
};
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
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
/// Its panel, the page it shows, and the app's name for an artwork it hasn't named.
const PANEL: &str = "pages";
const HTML: &str = "page-panel.html";
const NUMBER_NEW: &str = "number_new";
const UNTITLED: &str = "Untitled Artwork";
/// What a page just saved that the gallery doesn't list yet is tried again after, and how many times.
const AGAIN: u32 = 1_000;
const MOST_TRIES: u32 = 5;
/// How long a thumbnail waits after the one before it, milliseconds; and how much base64 a post
/// carries (the app's own cap for a post is 256 KB).
const TICK: u32 = 250;
const CHUNK: usize = 150_000;
/// The panel's width in points, and how tall it is shown (the app keeps it to what fits); a
/// thumbnail's size, and its least.
const PANEL_WIDTH: f32 = 360.0;
const FULL_HEIGHT: f32 = 2000.0;
const START_THUMB: u32 = 96;
const LEAST_THUMB: u32 = 48;
/// What is kept in storage, by key.
const KEPT_SEEN: &str = "seen";
const KEPT_UI: &str = "ui";

#[derive(Default)]
struct ComicWork {
    /// Its card's switch: new pages numbered as they are made.
    on_number: bool,
    /// Whether this app answers `app.canvas.set_name` (asked once as it starts).
    set_name_ok: bool,
    /// The order of every stack's pages, as the gallery has them and the panel shows them.
    order: Order,
    /// Every page the gallery has had, so a new page's first save is known from a later save.
    seen: BTreeSet<String>,
    /// Each page's revision as it was last seen: the thumbnail's cache is named after it.
    revisions: BTreeMap<String, String>,
    /// The panel: whether it shows, how big a thumbnail, which stack shows.
    shown: bool,
    thumb: u32,
    current: Option<String>,
    /// Thumbnails wanted, in the order the panel shows them: one is made a tick. Which were sent
    /// since the page last came up.
    queue: VecDeque<String>,
    sent: BTreeSet<String>,
    worker: Option<u64>,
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

    fn on(&self, key: &str) -> bool {
        ui::setting_values().ok().and_then(|s| s.get(key).and_then(Value::as_bool)) == Some(true)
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

    fn keep_ui(&self) {
        if let Err(e) = storage::set(KEPT_UI, json!({ "thumb": self.thumb, "stack": self.current, "shown": self.shown })) {
            log(LogLevel::Warning, &format!("keeping the panel's look: {e}"));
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
            self.revisions.insert(d.document.clone(), d.revision.clone());
        }
        self.seen.retain(|id| documents.iter().any(|d| &d.document == id));
        self.revisions.retain(|id, _| documents.iter().any(|d| &d.document == id));
        self.order.sync(&listed)
    }

    /// The panel brought up to date: the gallery read, what was seen kept if it changed, the page
    /// told what to show, and the thumbnails it hasn't got queued, one a tick.
    fn refresh(&mut self) {
        if self.sync() {
            self.keep_seen();
        }
        if !self.shown {
            return;
        }
        let Ok(documents) = gallery::list() else { return };
        let mut stacks: Vec<String> = Vec::new();
        for d in &documents {
            if let Some(stack) = d.stack.as_deref()
                && !stacks.iter().any(|s| s == stack)
            {
                stacks.push(stack.to_owned());
            }
        }
        let open = documents.iter().find(|d| d.open).and_then(|d| d.stack.clone());
        if self.current.as_ref().is_none_or(|now| !stacks.iter().any(|s| s == now)) {
            self.current = open.or_else(|| stacks.first().cloned());
            self.keep_ui();
        }
        let pages: Vec<order::Page> =
            self.current.as_deref().and_then(|stack| self.order.stack(stack)).unwrap_or(&[]).to_vec();
        let cached = thumbs::have();
        let payload = json!({
            "t": "state",
            "stacks": stacks.iter().enumerate().map(|(at, s)| json!({
                "id": s, "label": format!("Stack {}", at + 1),
            })).collect::<Vec<_>>(),
            "stack": self.current,
            "pages": pages.iter().map(|p| json!({
                "id": p.id,
                "name": p.name,
                "open": documents.iter().find(|d| d.document == p.id).is_some_and(|d| d.open),
                "have": self.sent.contains(&p.id)
                    || cached.contains(&thumbs::cache_name(&p.id, self.revisions.get(&p.id).map(String::as_str).unwrap_or(""))),
            })).collect::<Vec<_>>(),
            "thumb": self.thumb,
        });
        if let Err(e) = ui::web_post(PANEL, &payload) {
            log(LogLevel::Warning, &format!("telling the panel: {e}"));
            return;
        }
        self.queue.clear();
        for p in &pages {
            if !self.sent.contains(&p.id) {
                self.queue.push_back(p.id.clone());
            }
        }
        if !self.queue.is_empty() {
            self.wake();
        }
    }

    /// The next thumbnail a tick from now, if none waits already.
    fn wake(&mut self) {
        if self.worker.is_none()
            && let Ok(timer) = timers::after(TICK)
        {
            self.worker = Some(timer);
        }
    }

    /// The next try at a page just saved, a moment from now.
    fn wake_retry(&mut self) {
        if self.retry_timer.is_none()
            && let Ok(timer) = timers::after(AGAIN)
        {
            self.retry_timer = Some(timer);
        }
    }

    /// The panel brought up: told shown only once the app took it.
    fn show_panel(&mut self) {
        match ui::WebPanel::new(PANEL, HTML, PANEL_WIDTH, FULL_HEIGHT).title("Comic Work").show() {
            Ok(()) => {
                self.shown = true;
                self.sent.clear();
                self.refresh();
            }
            Err(e) => {
                self.shown = false;
                log(LogLevel::Warning, &format!("showing the panel: {e}"));
            }
        }
        self.retell();
        self.keep_ui();
    }

    /// The panel shown, or taken down, as it is now the other way.
    fn toggle(&mut self) {
        if self.shown {
            self.shown = false;
            self.queue.clear();
            self.sent.clear();
            self.worker = None;
            let _ = ui::close_panel();
            self.retell();
            self.keep_ui();
            return;
        }
        self.show_panel();
    }

    /// The row in the Canvas tab told what a tap does now: Show, or Hide.
    fn retell(&self) {
        let label = if self.shown { "Hide page panel" } else { "Show page panel" };
        if let Err(e) = ui::menu_item("page_panel", label, "page-panel", ui::Place::Canvas) {
            log(LogLevel::Warning, &format!("saying the row's words: {e}"));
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
    /// number (instead of Untitled) where the stack's pages all have numbers, left Untitled
    /// where they don't. Whether it was there.
    fn new_page(&mut self, id: &str) -> bool {
        let Ok(documents) = gallery::list() else { return false };
        let Some(doc) = documents.iter().find(|d| d.document == id) else { return false };
        self.revisions.insert(id.to_owned(), doc.revision.clone());
        let mut named = doc.name.clone();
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
            if doc.name == UNTITLED && number::all_numbered(&others) && self.set_name_ok {
                let next = number::next_number(&others);
                match app::method("app.canvas.set_name", &json!({ "name": next })) {
                    Ok(_) => named = next,
                    Err(e) => log(LogLevel::Warning, &format!("naming the new page: {e}")),
                }
            }
            // the gallery lists it soon enough; the panel's own list is told now, so its
            // numbering knows the page and its name before then
            self.order.attach(stack, id, &named);
            self.order.renamed(id, &named);
        }
        true
    }

    /// The stack shown numbered: its pages named `001`, `002`, ... in the gallery's order, the
    /// ones already named rightly left out. A page the app can't rename (gone, or being written)
    /// is said, and the rest carry on.
    fn number_pages(&mut self) {
        let Ok(documents) = gallery::list() else { return };
        let _ = self.sync();
        let Some(stack) = self.current.clone() else { return };
        let Some(pages) = self.order.stack(&stack) else { return };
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
                    if let Some(doc) = documents.iter().find(|d| d.document == id) {
                        self.revisions.insert(doc.document.clone(), doc.revision.clone());
                    }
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
        }
        self.refresh();
    }

    /// One thumbnail sent: from the cache, or made now (the page's package written, unpacked, its
    /// preview read). `busy` goes to the back of the queue, for the next tick.
    fn send_one(&mut self) {
        let Some(id) = self.queue.pop_front() else { return };
        let Some(revision) = self.revisions.get(&id).cloned() else { return };
        match thumbs::of(&id, &revision) {
            Ok(png) => {
                self.sent.insert(id.clone());
                let data = base64::encode(&png);
                let pieces: Vec<&[u8]> = data.as_bytes().chunks(CHUNK).collect();
                let of = pieces.len();
                for (at, piece) in pieces.into_iter().enumerate() {
                    let piece = String::from_utf8_lossy(piece);
                    if let Err(e) =
                        ui::web_post(PANEL, &json!({ "t": "thumb", "id": id, "at": at, "of": of, "d": piece }))
                    {
                        log(LogLevel::Warning, &format!("sending a thumbnail: {e}"));
                        break;
                    }
                }
            }
            Err(e) if e.code == "busy" => self.queue.push_back(id),
            Err(e) => log(LogLevel::Warning, &format!("a thumbnail of {id}: {e}")),
        }
    }

    /// What the page asked with `craft.post`.
    fn posted(&mut self, data: &Value) {
        match data.get("t").and_then(Value::as_str) {
            Some("stack") => {
                self.current = data.get("id").and_then(Value::as_str).map(str::to_owned);
                self.keep_ui();
                self.refresh();
            }
            Some("thumbsize") => {
                let Some(v) = data.get("v").and_then(Value::as_f64) else { return };
                self.thumb = (v as u32).clamp(LEAST_THUMB, u32::MAX);
                self.keep_ui();
            }
            Some("hide") => {
                if self.shown {
                    self.shown = false;
                    self.queue.clear();
                    self.sent.clear();
                    self.worker = None;
                    let _ = ui::close_panel();
                    self.retell();
                    self.keep_ui();
                }
            }
            Some("refresh") => self.refresh(),
            Some("number") => self.number_pages(),
            Some("want") => {
                if let Some(id) = data.get("id").and_then(Value::as_str)
                    && !self.sent.contains(id)
                    && !self.queue.contains(&id.to_owned())
                {
                    self.queue.push_back(id.to_owned());
                    self.wake();
                }
            }
            _ => {}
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
        self.on_number = self.on(NUMBER_NEW);
        if let Some(seen) = self.kept::<Vec<String>>(KEPT_SEEN) {
            self.seen = seen.into_iter().collect();
        }
        if let Some(look) = self.kept::<Value>(KEPT_UI) {
            self.thumb = look.get("thumb").and_then(Value::as_u64).unwrap_or(START_THUMB as u64) as u32;
            self.current = look.get("stack").and_then(Value::as_str).map(str::to_owned);
            self.shown = look.get("shown").and_then(Value::as_bool).unwrap_or(false);
        } else {
            self.thumb = START_THUMB;
        }
        self.probe_set_name();
        commands::register("page-panel", "Page panel")?;
        ui::menu_item("page_panel", "Show page panel", "page-panel", ui::Place::Canvas)?;
        ui::settings(&[
            ui::Setting::switch(NUMBER_NEW, "Number new pages", false),
        ])?;
        let mut told = vec![events::GALLERY_OPEN];
        if self.on_number {
            told.push(events::DOCUMENT_SAVE);
        }
        events::subscribe(&told)?;
        self.sync();
        self.keep_seen();
        // the panel comes back as the Canvas row last left it: shown when it was shown
        if self.shown {
            self.show_panel();
        }
        Ok(())
    }

    fn command(&mut self, name: &str, args: Value) {
        let result = match name {
            "white-out" => self.white_out(),
            "apply-preset" => self.apply_preset(&args),
            "page-panel" => {
                self.toggle();
                Ok(())
            }
            _ => return,
        };
        report(result);
    }

    fn event(&mut self, event: &str, fields: Value) {
        match event {
            events::DOCUMENT_SAVE => {
                if let Some(id) = fields.get("document").and_then(Value::as_str)
                    && self.on_number
                    && !self.seen.contains(id)
                {
                    self.seen.insert(id.to_owned());
                    self.keep_seen();
                    if !self.new_page(id) {
                        self.retry = Some((id.to_owned(), 0));
                        self.wake_retry();
                    }
                    self.refresh();
                }
            }
            events::GALLERY_OPEN => {
                if self.sync() {
                    self.keep_seen();
                }
                self.refresh();
            }
            _ => {}
        }
    }

    fn setting(&mut self, key: &str, _value: Value) {
        if key != NUMBER_NEW {
            return;
        }
        let on = self.on(NUMBER_NEW);
        if on == self.on_number {
            return;
        }
        self.on_number = on;
        let told = if on {
            events::subscribe(&[events::DOCUMENT_SAVE])
        } else {
            events::unsubscribe(&[events::DOCUMENT_SAVE])
        };
        if let Err(e) = told {
            log(LogLevel::Warning, &format!("telling the app about the switch: {e}"));
        }
    }

    fn web(&mut self, panel: &str, data: Value) {
        if panel == PANEL {
            self.posted(&data);
        }
    }

    fn panel_closed(&mut self, panel: &str) {
        if panel == PANEL {
            self.shown = false;
            self.queue.clear();
            self.sent.clear();
            self.worker = None;
            self.retell();
            self.keep_ui();
        }
    }

    fn timer(&mut self, timer: u64) {
        if self.retry_timer == Some(timer) {
            self.retry_timer = None;
            self.look_again();
            return;
        }
        if self.worker == Some(timer) {
            self.worker = None;
            if self.shown {
                self.send_one();
                if !self.queue.is_empty() {
                    self.wake();
                }
            }
        }
    }
}

procraft_plugin::export!(ComicWork);
