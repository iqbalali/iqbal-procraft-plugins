//! The pages of every stack, in the order the gallery has them: read from the gallery whole at
//! every [`Order::sync`], so the panel shows just what the gallery does. A page moved in the panel
//! is moved in the gallery (`gallery.move`), and the next read says so; nothing is kept of the
//! order itself. What is kept here is what numbering needs: which page is called what, and what a
//! new one is to be numbered.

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
    /// What the gallery now holds, taken whole: every stack's pages in the order it lists them, a
    /// loose page none of (the panel doesn't track it). Whether anything changed.
    pub fn sync(&mut self, listed: &[AsListed<'_>]) -> bool {
        let mut stacks: BTreeMap<String, Vec<Page>> = BTreeMap::new();
        for doc in listed {
            if let Some(stack) = doc.stack {
                stacks.entry(stack.to_owned()).or_default().push(Page { id: doc.id.to_owned(), name: doc.name.to_owned() });
            }
        }
        let changed = stacks != self.stacks;
        self.stacks = stacks;
        changed
    }

    /// The pages of `stack`, as the gallery has them: none without such a stack.
    pub fn stack(&self, id: &str) -> Option<&[Page]> {
        self.stacks.get(id).map(Vec::as_slice)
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

    /// The page `id` put at `at` in `stack`'s list (where `gallery.move` was asked to leave it:
    /// its numerical place), named `name`: whether it joined.
    pub fn attach_at(&mut self, stack: &str, id: &str, name: &str, at: usize) -> bool {
        let pages = self.stacks.entry(stack.to_owned()).or_default();
        if pages.iter().any(|p| p.id == id) {
            return false;
        }
        let at = at.min(pages.len());
        pages.insert(at, Page { id: id.to_owned(), name: name.to_owned() });
        true
    }

    /// The place in `stack`'s list, without the page `id` itself, just after the page numbered
    /// one less than `next` — where `gallery.move` is to put a page numbered `next` (`at` counts
    /// in the list without the page moved, as the app's own drag counts it). The end where none
    /// is.
    pub fn place_after(&self, stack: &str, id: &str, next: u64) -> usize {
        let pages = self.stacks.get(stack).map(Vec::as_slice).unwrap_or(&[]);
        let others: Vec<&Page> = pages.iter().filter(|p| p.id != id).collect();
        match next
            .checked_sub(1)
            .and_then(|after| others.iter().rposition(|p| number_of(&p.name) == Some(after)))
        {
            Some(at) => at + 1,
            None => others.len(),
        }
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
        let gone = [listed("a", Some("s"), "Cover art"), listed("b", Some("s"), "002")];
        order.sync(&gone);
        assert_eq!(order.next_number("s"), "003", "010's page gone, the highest number is what is left");
        order.attach("s", "d", "999");
        assert_eq!(order.next_number("s"), "1000", "past 999 the number grows a digit");
    }

    #[test]
    fn syncing_takes_the_gallerys_order_whole_names_and_all() {
        let mut order = Order::default();
        // a stack of three, in the order the gallery lists them, and a loose one
        let docs = [
            listed("a", Some("s"), "003"),
            listed("b", Some("s"), "001"),
            listed("c", Some("s"), "002"),
            listed("d", None, "Loose"),
        ];
        assert!(order.sync(&docs));
        assert_eq!(
            order.stack("s").unwrap().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            ["a", "b", "c"],
            "the panel's order is the gallery's own"
        );
        // the same again: nothing changed
        assert!(!order.sync(&docs));
        // a new order listed, a name changed, the loose one still loose: followed
        let now = [listed("b", Some("s"), "Front"), listed("c", Some("s"), "002"), listed("e", Some("s"), "004")];
        assert!(order.sync(&now));
        assert_eq!(order.stack("s").unwrap().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["b", "c", "e"]);
        let b = order.stack("s").unwrap().iter().find(|p| p.id == "b").unwrap();
        assert_eq!(b.name, "Front");
        // all the stacks' pages gone loose: nothing is tracked any more
        let loose = [listed("b", None, "Front"), listed("c", None, "002")];
        assert!(order.sync(&loose));
        assert!(order.stack("s").is_none());
        assert!(order.stack("t").is_none());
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

    #[test]
    fn a_new_page_takes_its_place_after_the_page_numbered_one_less() {
        let mut order = Order::default();
        // a stack in the gallery's order, as it is once the new page is listed first
        order.attach("s", "n", "Untitled Artwork");
        order.attach("s", "a", "Cover art");
        order.attach("s", "b", "005");
        order.attach("s", "c", "006");
        // where the page numbered 007 goes, not counting the new page itself
        assert_eq!(order.place_after("s", "n", 7), 3, "after 006, at the end");
        assert_eq!(order.place_after("s", "c", 7), 3, "the page itself left out of the count");
        assert_eq!(order.place_after("s", "n", 1), 3, "no page numbered 0: the end");
        assert_eq!(order.place_after("none", "n", 1), 0, "no such stack: the first");
    }
}
