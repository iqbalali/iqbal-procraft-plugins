//! Stacks as (translated) folders: the app's folder API keeps to one flat folder (a path there is
//! one plain name, and it lists its files only), so a stack is told by its id put before the
//! artwork's name (`<stack id> -- <artwork>`), a loose artwork's file keeping its name as it is.
//! The id is what `gallery.list` tells of a document's stack, and it is the same however the
//! stack is renamed, so its files stay put under it.

/// What goes between a stack's id and the artwork's name in a file's name.
const SEPARATOR: &str = " -- ";

/// The name a document in `stack` (its id, none: a loose one) keeps its file under, `base` its
/// name as a file: `base` with the stack before it, or `base` as it is.
pub fn encode(stack: Option<&str>, base: &str) -> String {
    match stack.filter(|s| !s.is_empty()) {
        Some(stack) => format!("{stack}{SEPARATOR}{base}"),
        None => base.to_owned(),
    }
}

/// What a file named `name` in the folder is: the stack (its id, if it is one of `stacks`) its
/// prefix tells, and the artwork's name as a file the rest is — or, its prefix no stack's (or
/// none at all), none and the name whole: a loose artwork's file, or one the plugin never wrote.
pub fn decode<'a>(name: &'a str, stacks: &[&str]) -> (Option<&'a str>, &'a str) {
    match name.find(SEPARATOR) {
        Some(at) if stacks.contains(&&name[..at]) => (Some(&name[..at]), &name[at + SEPARATOR.len()..]),
        _ => (None, name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loose_document_s_file_keeps_its_name_and_a_stacked_one_takes_its_stack_s() {
        assert_eq!(encode(None, "Cat.procraft"), "Cat.procraft");
        assert_eq!(encode(Some(""), "Cat.procraft"), "Cat.procraft");
        assert_eq!(encode(Some("a3f9"), "Cat.procraft"), "a3f9 -- Cat.procraft");
    }

    #[test]
    fn a_file_reads_back_as_the_stack_and_name_it_was_written_under() {
        let stacks = ["a3f9", "b7e2"];
        assert_eq!(decode("a3f9 -- Cat.procraft", &stacks), (Some("a3f9"), "Cat.procraft"));
        assert_eq!(decode("Cat.procraft", &stacks), (None, "Cat.procraft"));
        // a prefix no stack's: the name whole (a loose artwork may be named so itself)
        assert_eq!(decode("zzz -- Cat.procraft", &stacks), (None, "zzz -- Cat.procraft"));
        assert_eq!(decode("a3f9 -- Dog -- Cat.procraft", &stacks), (Some("a3f9"), "Dog -- Cat.procraft"));
    }
}
