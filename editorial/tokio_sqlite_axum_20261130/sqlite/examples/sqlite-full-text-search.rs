const SETUP: &str = "\
CREATE VIRTUAL TABLE bookmarks_fts USING fts4(content='bookmarks', title, url, tokenize=unicode61);
INSERT INTO bookmarks_fts (bookmarks_fts) VALUES ('rebuild');";
const SEARCH: &str = "\
SELECT b.id, snippet(bookmarks_fts, '[', ']', '…', -1, 8) AS excerpt
FROM bookmarks_fts JOIN bookmarks AS b ON b.id = bookmarks_fts.docid
WHERE bookmarks_fts MATCH ?1";

// One exact phrase: the words in this order, next to each other. A double quote typed
// by the user would end the phrase early, so it is dropped first.
fn phrase(input: &str) -> Option<String> {
    let words: Vec<&str> = input.split(|c: char| c == '"' || c.is_whitespace()).filter(|w| !w.is_empty()).collect();
    (!words.is_empty()).then(|| format!("\"{}\"", words.join(" ")))
}

fn main() {
    println!("{SETUP}\n{SEARCH}");
    for input in ["rust ownership", "say \"hi", "   "] {
        println!("{input:?} -> {:?}", phrase(input));
    }
}
