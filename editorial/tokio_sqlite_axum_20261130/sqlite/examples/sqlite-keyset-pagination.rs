const BY_OFFSET: &str = "SELECT id, created_at FROM posts ORDER BY created_at DESC, id DESC LIMIT ?1 OFFSET ?2";
const BY_CURSOR: &str = "SELECT id, created_at FROM posts WHERE (created_at, id) < (?1, ?2) ORDER BY created_at DESC, id DESC LIMIT ?3";

// Posts as (created_at, id), newest first, like the screen shows them.
fn sorted(mut posts: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    posts.sort_by(|a, b| b.cmp(a));
    posts
}

fn main() {
    println!("{BY_OFFSET}\n{BY_CURSOR}");
    let mut posts = sorted(vec![(10, 1), (10, 2), (11, 3), (12, 4), (12, 5), (13, 6)]);
    let page_one: Vec<_> = posts[..3].to_vec();
    let cursor = *page_one.last().unwrap();

    posts = sorted([posts, vec![(14, 7)]].concat()); // a new post arrives before page two

    let by_offset: Vec<_> = posts.iter().skip(3).take(3).copied().collect();
    let by_cursor: Vec<_> = posts.iter().filter(|p| **p < cursor).take(3).copied().collect();
    println!("page one        {page_one:?}");
    println!("OFFSET 3        {by_offset:?}  <- repeats the last post of page one");
    println!("after {cursor:?}  {by_cursor:?}");
}
