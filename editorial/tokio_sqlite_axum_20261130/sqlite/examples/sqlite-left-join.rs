const REPORT: &str = "\
SELECT a.name, count(b.id) AS published
FROM authors AS a
LEFT JOIN books AS b ON b.author_id = a.id AND b.published = 1
GROUP BY a.id
ORDER BY a.name";

struct Book {
    author_id: u32,
    published: bool,
    isbn: Option<&'static str>,
}

fn main() {
    println!("{REPORT}");
    let authors = [(1, "Ann"), (2, "Ben"), (3, "Cy")];
    let books = [
        Book { author_id: 1, published: true, isbn: Some("978-1") },
        Book { author_id: 1, published: true, isbn: None },
        Book { author_id: 2, published: false, isbn: Some("978-2") },
    ];
    for (id, name) in authors {
        // The ON condition decides which books join; an author without one still gets
        // one row in which every books column is NULL (None here).
        let joined: Vec<Option<&Book>> = books.iter().filter(|b| b.author_id == id && b.published).map(Some).collect();
        let rows = if joined.is_empty() { vec![None] } else { joined };
        let count_star = rows.len();
        let count_id = rows.iter().flatten().count();
        let no_isbn_wrong = rows.iter().filter(|row| row.map_or(true, |b| b.isbn.is_none())).count();
        let no_isbn = rows.iter().flatten().filter(|b| b.isbn.is_none()).count();
        println!("{name}: count(*)={count_star} count(b.id)={count_id} sum(b.isbn IS NULL)={no_isbn_wrong} real={no_isbn}");
    }
}
