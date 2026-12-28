//! The pages of every stack, in the order the panel shows them: the plugin's own, kept in
//! storage. The gallery's own order is left where it is: this is what the panel shows, and only
//! this. New pages are appended; moving a page swaps it with its neighbour here, and nothing
//! else — no file is renamed, and the gallery isn't touched.

use procraft_plugin::serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// One page of a stack: the app's id for it, and its name as it is now.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub id: String,
    pub name: String,
}

/// What a document is, as [`Order::sync`] takes it: its id, the stack it is in (none: a loose
/// one, which the panel doesn't track), and its name as it is now.
pub struct AsListed<'a> {
    pub id: &'a str,
    pub stack: Option<&'a str>,
    pub name: &'a str,
}

/// The order of every stack's pages, keyed by the stack's id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Order {
    stacks: BTreeMap<String, Vec<Page>>,
}

/// Whether a name is a bare number, and it as a whole number: `007` is 7, `007a` isn't.
fn number_of(name: &str) -> Option<u64> {
    if !name.is_empty() && name.chars().all(|c| c.is_ascii_digit()) { name.parse().ok() } else { None }
}

/// `n` as a name: `7` is `007`, `1002` is `1002` — at least three digits, no more than it needs.
fn numbered(n: u64) -> String {
    let width = n.to_string().len().max(3);
    format!("{n:0width$}")
}

impl Order {
    /// What was kept, read leniently: anything not of the shape is nothing.
    pub fn read(value: &Value) -> Order {
        let mut order = Order::default();
        let Some(map) = value.as_object() else { return order };
        for (stack, pages) in map {
            let Some(list) = pages.as_array() else { continue };
            let mut kept = Vec::new();
            for page in list {
                let (Some(id), Some(name)) =
                    (page.get("id").and_then(Value::as_str), page.get("name").and_then(Value::as_str))
                else {
                    continue;
                };
                kept.push(Page { id: id.to_owned(), name: name.to_owned() });
            }
            if !kept.is_empty() {
                order.stacks.insert(stack.clone(), kept);
            }
        }
        order
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        for (stack, pages) in &self.stacks {
            let list: Vec<Value> = pages.iter().map(|p| json!({ "id": p.id, "name": p.name })).collect();
            map.insert(stack.clone(), Value::Array(list));
        }
        Value::Object(map)
    }

    pub fn stack(&self, id: &str) -> Option<&[Page]> {
        self.stacks.get(id).map(Vec::as_slice)
    }

    /// What the gallery now holds made so here: pages new to a stack join at its end (a page that
    /// moved stacks by hand joins the one it is in now), pages gone go, names follow what they are
    /// called now, and the order of the rest stays as it was. Whether anything changed.
    pub fn sync(&mut self, listed: &[AsListed<'_>]) -> bool {
        let mut changed = false;
        let gone: Vec<String> = self
            .stacks
            .values()
            .flat_map(|pages| pages.iter().map(|p| p.id.clone()))
            .filter(|id| !listed.iter().any(|d| d.id == id))
            .collect();
        for id in gone {
            changed |= self.detach(&id);
        }
        for doc in listed {
            let Some(stack) = doc.stack else {
                changed |= self.detach(doc.id);
                continue;
            };
            let in_stack = self.stacks.get(stack).is_some_and(|pages| pages.iter().any(|p| p.id == doc.id));
            if in_stack {
                changed |= self.renamed(doc.id, doc.name);
            } else {
                // new here, or another stack's now: out of where it was, in at the end of this one
                changed |= self.detach(doc.id);
                changed |= self.attach(stack, doc.id, doc.name);
            }
        }
        changed
    }

    /// The page `id` put at the end of `stack`'s list, named `name`: whether it joined.
    pub fn attach(&mut self, stack: &str, id: &str, name: &str) -> bool {
        let pages = self.stacks.entry(stack.to_owned()).or_default();
        if pages.iter().any(|p| p.id == id) {
            return false;
        }
        pages.push(Page { id: id.to_owned(), name: name.to_owned() });
        true
    }

    /// The page `id` taken off, from whichever stack has it: whether it went.
    pub fn detach(&mut self, id: &str) -> bool {
        let mut went = false;
        for pages in self.stacks.values_mut() {
            let before = pages.len();
            pages.retain(|p| p.id != id);
            went |= pages.len() != before;
        }
        went
    }

    /// The page `id` called `name` now, wherever it is: whether it changed.
    pub fn renamed(&mut self, id: &str, name: &str) -> bool {
        let mut changed = false;
        for pages in self.stacks.values_mut() {
            for page in pages.iter_mut().filter(|p| p.id == id) {
                changed |= page.name != name;
                page.name = name.to_owned();
            }
        }
        changed
    }

    /// The page `id` of `stack` swapped with the one above (`up`) or below it: whether it moved.
    pub fn moved(&mut self, stack: &str, id: &str, up: bool) -> bool {
        let Some(pages) = self.stacks.get_mut(stack) else { return false };
        let Some(at) = pages.iter().position(|p| p.id == id) else { return false };
        let to = if up { at.checked_sub(1) } else { Some(at + 1) };
        match to {
            Some(to) if to < pages.len() => {
                pages.swap(at, to);
                true
            }
            _ => false,
        }
    }

    /// The name a new page of `stack` takes: one past the highest number the stack's pages have
    /// (so one taken away is never given again), `001`, `002`, ... `999`, `1000`, ...
    pub fn next_number(&self, stack: &str) -> String {
        let most =
            self.stacks.get(stack).map(|pages| pages.iter().filter_map(|p| number_of(&p.name)).max()).unwrap_or(None);
        numbered(most.unwrap_or(0) + 1)
    }

    /// Whether the page `id` of `stack` has a number for its name.
    pub fn numbered(&self, stack: &str, id: &str) -> bool {
        self.stacks
            .get(stack)
            .and_then(|pages| pages.iter().find(|p| p.id == id))
            .is_some_and(|p| number_of(&p.name).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use procraft_plugin::serde_json::json;

    fn listed<'a>(id: &'a str, stack: Option<&'a str>, name: &'a str) -> AsListed<'a> {
        AsListed { id, stack, name }
    }

    #[test]
    fn numbers_go_one_past_the_highest_and_never_reuse_one_taken_away() {
        let mut order = Order::default();
        assert_eq!(order.next_number("s"), "001", "an empty stack starts at 001");
        order.attach("s", "a", "Cover art");
        order.attach("s", "b", "002");
        order.attach("s", "c", "010");
        assert_eq!(order.next_number("s"), "011", "one past the highest, names that aren't numbers aside");
        order.detach("c");
        assert_eq!(order.next_number("s"), "003", "010's page gone, the highest number is what is left");
        order.attach("s", "d", "999");
        assert_eq!(order.next_number("s"), "1000", "past 999 the number grows a digit");
    }

    #[test]
    fn moving_swaps_with_the_neighbour_and_stops_at_the_ends() {
        let mut order = Order::default();
        for (id, name) in [("a", "001"), ("b", "002"), ("c", "003")] {
            order.attach("s", id, name);
        }
        assert!(!order.moved("s", "a", true), "the first can't go up");
        assert!(!order.moved("s", "c", false), "the last can't go down");
        assert!(order.moved("s", "b", true));
        assert_eq!(order.stack("s").unwrap().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["b", "a", "c"]);
        assert!(order.moved("s", "c", true));
        assert_eq!(order.stack("s").unwrap().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["b", "c", "a"]);
        assert!(!order.moved("none", "a", true), "no such stack, nothing moves");
    }

    #[test]
    fn syncing_adopts_the_new_keeps_the_order_and_follows_names_and_stacks() {
        let mut order = Order::default();
        // the gallery's own order, adopted once: a stack of three and a loose one
        let docs = [
            listed("a", Some("s"), "003"),
            listed("b", Some("s"), "001"),
            listed("c", Some("s"), "002"),
            listed("d", None, "Loose"),
        ];
        assert!(order.sync(&docs));
        // the loose one isn't tracked, the stack's pages came in as they are listed
        assert_eq!(
            order.stack("s").unwrap().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            ["a", "b", "c"],
            "the panel's order is the plugin's own from now on"
        );
        // moved in the panel, then the gallery read again: the order stays as the panel has it
        assert!(order.moved("s", "a", false));
        assert!(!order.sync(&docs), "nothing changed here");
        assert_eq!(order.stack("s").unwrap().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["b", "a", "c"]);
        // one renamed there: the name follows
        let renamed = [listed("a", Some("s"), "003"), listed("b", Some("s"), "Front"), listed("c", Some("s"), "002")];
        assert!(order.sync(&renamed));
        let b = order.stack("s").unwrap().iter().find(|p| p.id == "b").unwrap();
        assert_eq!(b.name, "Front");
        // one gone, one come, one moved between stacks by hand
        let changed = [listed("b", Some("s"), "Front"), listed("c", Some("s"), "002"), listed("e", Some("s"), "New")];
        assert!(order.sync(&changed));
        assert_eq!(
            order.stack("s").unwrap().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            ["b", "c", "e"],
            "the one come in goes at the end"
        );
        // b taken into a stack of its own: it goes there, at the end
        let stacked = [listed("b", Some("t"), "Front"), listed("c", Some("s"), "002"), listed("e", Some("s"), "New")];
        assert!(order.sync(&stacked));
        assert_eq!(order.stack("t").unwrap().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["b"]);
        // it came back loose: it isn't tracked any more
        let loose = [listed("b", None, "Front"), listed("c", Some("s"), "002"), listed("e", Some("s"), "New")];
        assert!(order.sync(&loose));
        assert!(order.stack("t").unwrap().is_empty());
    }

    #[test]
    fn kept_and_read_back_the_same_and_read_leniently() {
        let mut order = Order::default();
        order.attach("s", "a", "001");
        order.attach("s", "b", "002");
        order.attach("t", "c", "Sketch");
        let kept = order.to_json();
        assert_eq!(Order::read(&kept), order);
        assert_eq!(Order::read(&Value::Null), Order::default(), "nothing kept yet");
        assert_eq!(Order::read(&json!({ "s": "not a list" })), Order::default());
        assert_eq!(
            Order::read(&json!({ "s": [{ "id": "a" }, { "no": "shape" }, 4] })),
            Order::default(),
            "pages without both id and name are left out"
        );
    }

    #[test]
    fn a_page_made_numbered_is_known_as_such() {
        let mut order = Order::default();
        order.attach("s", "a", "007");
        assert!(order.numbered("s", "a"));
        order.attach("s", "b", "Page two");
        assert!(!order.numbered("s", "b"));
        assert!(!order.numbered("none", "a"));
    }
}
