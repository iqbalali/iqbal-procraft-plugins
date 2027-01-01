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

}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed<'a>(id: &'a str, stack: Option<&'a str>, name: &'a str) -> AsListed<'a> {
        AsListed { id, stack, name }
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
    fn a_page_attached_at_a_place_sits_there_and_only_once() {
        let mut order = Order::default();
        order.attach("s", "a", "005");
        order.attach("s", "b", "006");
        // the new page takes its numerical place, after 006
        assert!(order.attach_at("s", "c", "007", 2));
        assert_eq!(order.stack("s").unwrap().iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        // a place past the end is the end
        assert!(order.attach_at("s", "d", "Loose", 99));
        assert_eq!(order.stack("s").unwrap().len(), 4);
        // the same page again: nothing
        assert!(!order.attach_at("s", "c", "007", 0));
        assert_eq!(order.stack("s").unwrap().iter().position(|p| p.id == "c"), Some(2));
    }
}
