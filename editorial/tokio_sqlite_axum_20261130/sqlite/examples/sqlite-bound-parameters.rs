// Values for the host's "params" array: JSON string, number or null.
enum Value<'a> {
    Text(&'a str),
    Integer(i64),
    Null,
}

fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn request(sql: &str, params: &[Value]) -> String {
    let params: Vec<String> = params
        .iter()
        .map(|value| match value {
            Value::Text(text) => quote(text),
            Value::Integer(number) => number.to_string(),
            Value::Null => "null".to_owned(),
        })
        .collect();
    format!("{{\"sql\":{},\"params\":[{}]}}", quote(sql), params.join(","))
}

// Identifiers cannot be parameters: choose them from a fixed list instead.
fn sort_column(choice: &str) -> &'static str {
    match choice {
        "name" => "name",
        "newest" => "created_at DESC",
        _ => "id",
    }
}

fn main() {
    let title = "x'); DROP TABLE tasks; --";
    let insert = "INSERT INTO tasks (title, due, estimate) VALUES (?1, ?2, ?3)";
    println!("{}", request(insert, &[Value::Text(title), Value::Null, Value::Integer(25)]));
    let list = format!("SELECT id, title FROM tasks ORDER BY {} LIMIT ?1", sort_column("name; DROP TABLE tasks"));
    println!("{}", request(&list, &[Value::Integer(20)]));
}
