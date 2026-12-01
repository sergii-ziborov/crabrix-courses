// Describe a few apps you know and let `choose` say where their data should live.
// Add the questions this lesson raises: how many machines write at the same time,
// and does anything other than this app need to reach the data over a network?
struct App {
    name: &'static str,
    machines_that_write: u32,
    needs_network_access: bool,
}

fn choose(app: &App) -> &'static str {
    if app.machines_that_write > 1 {
        "PostgreSQL: several machines write"
    } else {
        "SQLite: not decided yet, finish the rules"
    }
}

fn main() {
    let apps = [
        App { name: "habit tracker on a phone", machines_that_write: 1, needs_network_access: false },
        App { name: "shop API on three servers", machines_that_write: 3, needs_network_access: true },
        App { name: "team wiki on one server", machines_that_write: 1, needs_network_access: true },
    ];
    for app in &apps {
        println!("{:<28} -> {} (network: {})", app.name, choose(app), app.needs_network_access);
    }
}
