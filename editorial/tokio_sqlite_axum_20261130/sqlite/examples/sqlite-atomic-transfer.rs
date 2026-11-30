// The script the app sends: every write between BEGIN and COMMIT.
fn transfer_script(from: i64, to: i64, cents: u32) -> String {
    format!(
        "BEGIN IMMEDIATE;\n\
         UPDATE accounts SET balance = balance - {cents} WHERE id = {from};\n\
         UPDATE accounts SET balance = balance + {cents} WHERE id = {to};\n\
         INSERT INTO transfers (from_id, to_id, cents) VALUES ({from}, {to}, {cents});\n\
         COMMIT;"
    )
}

// What the host guarantees: either every statement applies, or none does.
fn apply(balances: &[i64; 2], cents: i64) -> Result<[i64; 2], String> {
    let mut next = *balances;
    next[0] -= cents;
    if next[0] < 0 {
        return Err("CHECK constraint failed: balance >= 0 (rolled back)".into());
    }
    next[1] += cents;
    Ok(next)
}

fn main() {
    println!("{}", transfer_script(1, 2, 3000));
    let balances = [10_000, 2_000];
    for cents in [3_000, 70_000] {
        match apply(&balances, cents) {
            Ok(next) => println!("{cents}: {balances:?} -> {next:?}"),
            Err(error) => println!("{cents}: {error}; balances stay {balances:?}"),
        }
    }
}
