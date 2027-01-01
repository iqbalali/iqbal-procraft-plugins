//! Numbering: how a page's name becomes a number, and what a batch of renames is to be.
//!
//! - A bare number is a name of nothing but digits (`007`, not `007a`), read as a whole number.
//! - A page numbered `n` is named `n` with at least three digits, no more than it needs: `7` is
//!   `007`, `1002` is `1002`.
//! - A stack's next number is one past the highest number its pages have, so one taken away is
//!   never given again.
//! - A batch names the pages it is given `001`, `002`, ... in the order they are listed (the
//!   gallery's order), leaving out the ones already named what they would be.

/// Whether a name is a bare number, and it as a whole number: `007` is 7, `007a` isn't.
pub fn number_of(name: &str) -> Option<u64> {
    if !name.is_empty() && name.chars().all(|c| c.is_ascii_digit()) {
        name.parse().ok()
    } else {
        None
    }
}

/// `n` as a name: `7` is `007`, `1002` is `1002`.
pub fn numbered(n: u64) -> String {
    let width = n.to_string().len().max(3);
    format!("{n:0width$}")
}

/// The name the next page of a stack takes: one past the highest number its pages' names have
/// (`001` where none has a number).
pub fn next_number(names: &[&str]) -> String {
    numbered(names.iter().filter_map(|n| number_of(n)).max().unwrap_or(0) + 1)
}

/// Whether any one of the names is a bare number.
pub fn any_numbered(names: &[&str]) -> bool {
    names.iter().any(|n| number_of(n).is_some())
}

/// The place in a stack's list of names (the new page not among them) that the page numbered `n`
/// takes: just after the page numbered one less than it, or at the end where none has it. The
/// place `gallery.move` is asked for, whose `at` counts in the list without the page moved.
pub fn place_after(names: &[&str], n: u64) -> usize {
    match n.checked_sub(1).and_then(|after| names.iter().rposition(|name| number_of(name) == Some(after))) {
        Some(at) => at + 1,
        None => names.len(),
    }
}

/// A rename to make in a batch: the page at `at` (where it sits in the gallery's order) named
/// `name`.
pub struct Rename {
    pub at: usize,
    pub name: String,
}

/// The renames that name the pages listed (the gallery's order) `001`, `002`, ...: the ones not
/// already named what they would be, in order. A page already named rightly is left out.
pub fn plan(names: &[&str]) -> Vec<Rename> {
    names
        .iter()
        .enumerate()
        .filter_map(|(at, name)| {
            let want = numbered(at as u64 + 1);
            (name != &want).then_some(Rename { at, name: want })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn planned(names: &[&str]) -> Vec<(usize, String)> {
        plan(names).into_iter().map(|r| (r.at, r.name)).collect()
    }

    #[test]
    fn bare_numbers_read_and_other_names_dont() {
        assert_eq!(number_of("007"), Some(7));
        assert_eq!(number_of("0"), Some(0));
        assert_eq!(number_of("007a"), None);
        assert_eq!(number_of("Untitled Artwork"), None);
        assert_eq!(number_of(""), None);
    }

    #[test]
    fn numbers_are_named_three_digits_wide_at_the_least() {
        assert_eq!(numbered(7), "007");
        assert_eq!(numbered(999), "999");
        assert_eq!(numbered(1000), "1000");
        assert_eq!(numbered(0), "000");
    }

    #[test]
    fn next_number_is_one_past_the_highest_bare_number() {
        assert_eq!(next_number(&[]), "001", "an empty stack starts at 001");
        assert_eq!(next_number(&["Cover art", "002", "010"]), "011", "names that aren't numbers aside");
        assert_eq!(next_number(&["999"]), "1000", "past 999 the number grows a digit");
    }

    #[test]
    fn any_numbered_says_whether_a_name_is_a_number() {
        assert!(any_numbered(&["001", "002"]));
        assert!(any_numbered(&["Cover art", "002"]), "one numbered page is enough");
        assert!(!any_numbered(&[]));
        assert!(!any_numbered(&["Cover art", "Frontispiece"]));
    }

    #[test]
    fn a_new_page_takes_its_place_after_the_page_numbered_one_less() {
        // the stack's pages in the gallery's order, the new page not among them
        assert_eq!(place_after(&["Cover art", "005", "006"], 7), 3, "after 006, at the end");
        assert_eq!(place_after(&["005", "Cover art", "006"], 7), 3, "after 006 wherever it sits");
        assert_eq!(place_after(&["005", "007"], 8), 2, "gaps in the numbers: after the one before");
        assert_eq!(place_after(&["Cover art"], 1), 1, "no numbered page: the end");
        assert_eq!(place_after(&[], 1), 0, "an empty stack: first");
    }

    #[test]
    fn a_batch_names_the_pages_in_order_leaving_the_rightly_named_out() {
        assert_eq!(planned(&["Cover", "Untitled Artwork"]), [(0, "001".into()), (1, "002".into())]);
        // 002 and 003 sit rightly where they are: only the others are renamed
        assert_eq!(planned(&["old", "002", "003", "another"]), [(0, "001".into()), (3, "004".into())]);
        // all of them already right: nothing to do
        assert_eq!(planned(&["001", "002", "003"]), []);
        // past 999 the names keep growing, still in order
        assert_eq!(planned(&["1000"]), [(0, "001".into())]);
    }
}
