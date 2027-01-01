//! Page Manager, a plugin for ProCraft: the pages of a stack numbered as they are made, and a
//! side panel that shows a stack's pages. Everything below is its own work, through the app's
//! generic methods (`docs/plugins/v2.md`).
//!
//! - **Pages numbered as they are made** (Number new pages, told `document.save`): the first save
//!   of an artwork the gallery doesn't have yet, put in a stack, is named `001`, `002`, ... one
//!   past the highest number the stack's pages have — instead of Untitled — while it is still
//!   open, so the name is one undo-able step and its file follows. A page the person named, a page
//!   out in the gallery on its own, and every save after the first are left as they are. Nothing
//!   is ever renamed again.
//! - **The page panel** (Page panel, in the Actions panel's Canvas tab): a panel of the plugin's
//!   own page, shown where the app shows its panels, at the right of the screen. It shows a
//!   stack's pages as a gallery of thumbnails — each page's picture, as the app's own gallery
//!   shows it, got by having the page's package written into the plugin's own folder, unpacked,
//!   and its preview PNG read out (`QuickLook/Thumbnail.png`), kept by page and revision. A page
//!   picked is moved up and down with the buttons under the grid: the move is made in the gallery
//!   itself (`gallery.move`), so the gallery's order is the panel's, and a page moved in the
//!   gallery shows here the next time it is read. The panel is drawn out wider and taller from its
//!   corner, and the thumbnails made bigger and smaller with the slider; both kept.
//!
//! The gallery's order is the one order: the panel takes it whole at every read (`sync`), and a
//! move made in the panel is asked of the gallery, then read back. Nothing of the order is kept in
//! the plugin's storage.

mod order;
mod thumbs;

use order::{AsListed, Order};
use procraft_plugin::serde_json::{self, Value, json};
use procraft_plugin::{
    LogLevel, Plugin, Result, app, base64, commands, events, gallery, storage, timers, ui,
};
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Its panel, and the page it shows, by their keys.
const PANEL: &str = "pages";
const HTML: &str = "page-panel.html";
/// Its card's switch, and the app's name for an artwork it hasn't named.
const NUMBER_NEW: &str = "number_new";
const UNTITLED: &str = "Untitled Artwork";
/// What a page the gallery doesn't list yet is tried again after, and how many times.
const AGAIN: u32 = 1_000;
const MOST_TRIES: u32 = 5;
/// How long a thumbnail waits after the one before it, milliseconds; and how much base64 a post
/// carries (the app's own cap for a post is 256 KB).
const TICK: u32 = 250;
const CHUNK: usize = 150_000;
/// A panel's size in points, as the app keeps it, and the one it starts with; a thumbnail's
/// longest side in points, and its range.
const LEAST: f32 = 40.0;
const MOST: f32 = 2000.0;
const START_SIZE: [f32; 2] = [360.0, MOST];
const START_THUMB: u32 = 96;
const LEAST_THUMB: u32 = 48;
const MOST_THUMB: u32 = 320;
/// What is kept in storage, by key.
const KEPT_SEEN: &str = "seen";
const KEPT_UI: &str = "ui";

#[derive(Default)]
struct PageManager {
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
    /// The panel: whether it shows, how big, how big a thumbnail, which stack shows.
    shown: bool,
    size: [f32; 2],
    thumb: u32,
    current: Option<String>,
    /// Thumbnails wanted, in the order the panel shows them: one is made a tick. Which were sent
    /// since the page last came up.
    queue: VecDeque<String>,
    sent: BTreeSet<String>,
    worker: Option<u64>,
    /// A page just saved that the gallery doesn't list yet: tried again before long, on a timer of
    /// its own, so the panel's thumbnails and this can wait side by side.
    retry: Option<(String, u32)>,
    retry_timer: Option<u64>,
}

fn log(level: LogLevel, text: &str) {
    procraft_plugin::log(level, text);
}

impl PageManager {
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
        if let Err(e) =
            storage::set(KEPT_UI, json!({ "size": self.size, "thumb": self.thumb, "stack": self.current, "shown": self.shown }))
        {
            log(LogLevel::Warning, &format!("keeping the panel's look: {e}"));
        }
    }

    /// Whether this app answers: asked once, of what `app.api` lists.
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

    /// The gallery read, its pages made so here: the order taken whole, names followed, pages gone
    /// taken off, ones come in or moved by hand as the gallery has them. Whether anything changed.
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

    /// The panel brought up to date: the gallery read, the order kept if it changed, the page told
    /// what to show, and the thumbnails it hasn't got queued, one a tick.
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
            "w": self.size[0],
            "h": self.size[1],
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

    /// The row in the Canvas tab told what a tap does now: Show, or Hide.
    fn retell(&self) {
        let label = if self.shown { "Hide page panel" } else { "Show page panel" };
        if let Err(e) = ui::menu_item("panel", label, "panel", ui::Place::Canvas) {
            log(LogLevel::Warning, &format!("saying the row's words: {e}"));
        }
    }

    /// The panel brought up: told shown only once the app took it.
    fn show_panel(&mut self) {
        match ui::WebPanel::new(PANEL, HTML, self.size[0], self.size[1]).title("Page Manager").show() {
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

    /// A page the gallery doesn't list yet looked for again: numbered and put in the order once it
    /// is there, given up after a few tries (the gallery's next read picks it up all the same).
    fn look_again(&mut self) {
        let Some((id, tries)) = self.retry.take() else { return };
        if !self.new_page(&id) && tries + 1 < MOST_TRIES {
            self.retry = Some((id, tries + 1));
            self.wake_retry();
        }
    }

    /// The page `id` just made, now the gallery lists it: named one past the stack's highest
    /// number (instead of Untitled), and put in its numerical place — just after the page
    /// numbered one less, not first where the gallery puts a new one. Whether it was there.
    fn new_page(&mut self, id: &str) -> bool {
        let Ok(documents) = gallery::list() else { return false };
        let Some(doc) = documents.iter().find(|d| d.document == id) else { return false };
        self.revisions.insert(id.to_owned(), doc.revision.clone());
        let mut named = doc.name.clone();
        let mut place = None;
        if let Some(stack) = doc.stack.as_deref() {
            let listed: Vec<AsListed<'_>> = documents
                .iter()
                .map(|d| AsListed { id: d.document.as_str(), stack: d.stack.as_deref(), name: d.name.as_str() })
                .collect();
            if self.order.sync(&listed) {
                // the gallery's order taken whole; nothing to keep, the next read says the same
            }
            if doc.name == UNTITLED && !self.order.numbered(stack, id) && self.set_name_ok {
                let next = self.order.next_number(stack);
                let at = next.parse::<u64>().ok().map(|n| self.order.place_after(stack, id, n));
                match app::method("canvas.set_name", &json!({ "name": next })) {
                    Ok(_) => {
                        named = next;
                        // the gallery puts a new artwork first (newest first): asked to move it
                        // to its numerical place instead, the same move the app's own drag makes,
                        // so what the gallery keeps of the order is kept the same way
                        if let Some(at) = at {
                            if let Err(e) = gallery::move_page(id, Some(stack), at as i64) {
                                log(LogLevel::Warning, &format!("placing the new page: {e}"));
                            }
                            place = Some(at);
                        }
                    }
                    Err(e) => log(LogLevel::Warning, &format!("naming the new page: {e}")),
                }
            }
            // the gallery lists it soon enough; the panel's own list is told now, so its
            // numbering knows the page, its name and its place before then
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

    /// The panel told how wide it is to be now: shown again at that width, as tall as it may be,
    /// where it is, its page keeping what it was posted.
    fn resized(&mut self, width: f32) {
        self.size = [width.clamp(LEAST, MOST), MOST];
        self.keep_ui();
        if self.shown {
            self.sent.clear();
            match ui::WebPanel::new(PANEL, HTML, self.size[0], self.size[1]).title("Page Manager").show() {
                Ok(()) => self.refresh(),
                Err(e) => log(LogLevel::Warning, &format!("resizing the panel: {e}")),
            }
        }
    }

    /// The page `id` of the stack the panel shows moved up or down: asked of the gallery
    /// (`gallery.move`), which keeps the order as its own drag does, then read back. A move the
    /// gallery refuses (the page gone, say) is said, and the panel goes back to what is there.
    fn moved(&mut self, id: &str, up: bool) {
        let Some(stack) = self.current.clone() else { return };
        let Some(pages) = self.order.stack(&stack) else { return };
        let Some(at) = pages.iter().position(|p| p.id == id) else { return };
        let to = if up { at.checked_sub(1) } else { Some(at + 1) };
        let Some(to) = to.filter(|to| *to < pages.len()) else { return };
        // (the method the wrapper doesn't say: an app whose `gallery.move` isn't there yet
        // answers it unknown, and the page stays where it is)
        if let Err(e) = procraft_plugin::call_as::<()>(
            "gallery.move",
            &json!({ "document": id, "stack": Some(stack.as_str()), "at": to as i64 }),
        ) {
            log(LogLevel::Warning, &format!("moving the page: {e}"));
            self.say("The page couldn't be moved just now — try again in a moment.");
        }
        self.refresh();
    }

    /// What is said, on the panel's page and as the app's own notice.
    fn say(&self, text: &str) {
        let _ = ui::notice(text);
        if self.shown {
            let _ = ui::web_post(PANEL, &json!({ "t": "msg", "text": text }));
        }
    }

    /// What the page asked with `craft.post`.
    fn posted(&mut self, data: &Value) {
        let text = |key: &str| data.get(key).and_then(Value::as_str);
        match data.get("t").and_then(Value::as_str) {
            Some("move") => {
                let Some(id) = text("id") else { return };
                let up = data.get("up").and_then(Value::as_bool).unwrap_or(true);
                self.moved(id, up);
            }
            Some("stack") => {
                self.current = text("id").map(str::to_owned);
                self.keep_ui();
                self.refresh();
            }
            Some("resize") => {
                let Some(w) = data.get("w").and_then(Value::as_f64) else { return };
                self.resized(w as f32);
            }
            Some("thumbsize") => {
                let Some(v) = data.get("v").and_then(Value::as_f64) else { return };
                self.thumb = (v as u32).clamp(LEAST_THUMB, MOST_THUMB);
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
                }
            }
            Some("refresh") => self.refresh(),
            Some("want") => {
                let Some(id) = text("id") else { return };
                if !self.sent.contains(id) && !self.queue.contains(&id.to_owned()) {
                    self.queue.push_back(id.to_owned());
                    self.wake();
                }
            }
            _ => {}
        }
    }
}

impl Plugin for PageManager {
    fn start(&mut self) -> Result<()> {
        self.on_number = self.on(NUMBER_NEW);
        if let Some(seen) = self.kept::<Vec<String>>(KEPT_SEEN) {
            self.seen = seen.into_iter().collect();
        }
        if let Some(look) = self.kept::<Value>(KEPT_UI) {
            let point = |at: usize| {
                look.get("size")
                    .and_then(Value::as_array)
                    .and_then(|a| a.get(at))
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0) as f32
            };
            // the panel is as tall as it may be: only its width is the person's to change
            self.size = [point(0).clamp(LEAST, MOST), MOST];
            self.thumb = look.get("thumb").and_then(Value::as_u64).unwrap_or(START_THUMB as u64) as u32;
            self.thumb = self.thumb.clamp(LEAST_THUMB, MOST_THUMB);
            self.current = look.get("stack").and_then(Value::as_str).map(str::to_owned);
            self.shown = look.get("shown").and_then(Value::as_bool).unwrap_or(false);
        } else {
            self.size = START_SIZE;
            self.thumb = START_THUMB;
        }
        self.probe_set_name();
        commands::register("panel", "Page panel")?;
        ui::menu_item("panel", "Show page panel", "panel", ui::Place::Canvas)?;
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

    fn command(&mut self, name: &str, _args: Value) {
        if name == "panel" {
            self.toggle();
        }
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

procraft_plugin::export!(PageManager);
