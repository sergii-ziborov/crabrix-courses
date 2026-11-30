// One check-in per habit per day; `day` must look like 2026-11-30.
const CHECKINS: &str = "\
CREATE TABLE checkins (
    habit_id INTEGER NOT NULL,
    day TEXT NOT NULL
    -- add a CHECK on the shape of day and a UNIQUE rule
) STRICT;";

fn main() {
    println!("{CHECKINS}");
}
