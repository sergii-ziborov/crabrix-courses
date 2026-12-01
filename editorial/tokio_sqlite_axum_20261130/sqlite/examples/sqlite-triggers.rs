const PRICE_TRIGGER: &str = "\
CREATE TRIGGER products_price AFTER UPDATE OF price_cents ON products
WHEN OLD.price_cents IS NOT NEW.price_cents
BEGIN
    INSERT INTO price_history (product_id, old_cents, new_cents)
        VALUES (OLD.id, OLD.price_cents, NEW.price_cents);
    UPDATE products SET changed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
        WHERE id = OLD.id;
END;";

#[derive(Clone, Copy, Debug)]
struct Product {
    price_cents: Option<i64>,
    stock: i64,
}

// Which UPDATE statements fire the trigger: the column must be in the SET list
// (UPDATE OF) and the WHEN condition must hold. IS NOT treats NULL as a value.
fn fires(set_columns: &[&str], old: Product, new: Product) -> bool {
    set_columns.contains(&"price_cents") && old.price_cents != new.price_cents
}

fn main() {
    println!("{PRICE_TRIGGER}");
    let old = Product { price_cents: Some(500), stock: 3 };
    let cases = [
        ("SET stock = 2", vec!["stock"], Product { stock: 2, ..old }),
        ("SET price_cents = price_cents", vec!["price_cents"], old),
        ("SET price_cents = 450", vec!["price_cents"], Product { price_cents: Some(450), ..old }),
        ("SET price_cents = NULL", vec!["price_cents"], Product { price_cents: None, ..old }),
    ];
    for (statement, columns, new) in cases {
        println!("{statement:<30} stock {} fires: {}", new.stock, fires(&columns, old, new));
    }
}
