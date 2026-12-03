const TAGS: &str = "\
SELECT e.id, tag.value AS tag
FROM events AS e, json_each(e.payload, '$.tags') AS tag
WHERE tag.value = ?1";

fn main() {
    println!("{TAGS}");
    // What SQLite returns for payload = '{\"kind\": \"click\", \"tags\": [\"rust\", \"sqlite\"]}'
    let reads = [
        ("payload ->> '$.kind'", "click", "SQL text, ready to compare"),
        ("payload -> '$.kind'", "\"click\"", "JSON text, quotes included"),
        ("payload ->> '$.tags'", "[\"rust\",\"sqlite\"]", "an array comes back as JSON text"),
        ("payload ->> 'kind'", "click", "a bare label means '$.kind'"),
        ("payload ->> '$.missing'", "NULL", "a missing path is NULL, not an error"),
    ];
    for (expression, value, meaning) in reads {
        println!("{expression:<24} {value:<20} {meaning}");
    }
    // Searching JSON as text finds substrings of other values.
    let document = r#"{"items": [{"sku": "A10"}], "note": "like A1"}"#;
    let sku_values = ["A10"];
    println!("text contains A1: {}", document.contains("A1"));
    println!("an item has sku A1: {}", sku_values.contains(&"A1"));
}
