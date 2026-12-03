const SCORES: &str = "\
SELECT player, points,
       row_number() OVER w AS row_number,
       rank()       OVER w AS rank,
       dense_rank() OVER w AS dense_rank,
       sum(points)  OVER (ORDER BY points DESC) AS range_total,
       sum(points)  OVER (ORDER BY points DESC, player) AS running_total
FROM scores
WINDOW w AS (ORDER BY points DESC)
ORDER BY points DESC, player";

fn main() {
    println!("{SCORES}");
    let scores = [("ana", 90), ("bo", 80), ("cy", 80), ("dee", 70)];
    let (mut rank, mut dense, mut running) = (0, 0, 0);
    for (index, &(player, points)) in scores.iter().enumerate() {
        let tie = index > 0 && scores[index - 1].1 == points;
        if !tie {
            rank = index + 1; // rank() skips after a tie
            dense += 1; // dense_rank() does not
        }
        running += points;
        // The default frame ends at the last PEER: every row with the same ORDER BY value.
        let range_total: i32 = scores.iter().filter(|s| s.1 >= points).map(|s| s.1).sum();
        println!("{player:<4} {points}  row_number={} rank={rank} dense_rank={dense} range_total={range_total} running_total={running}", index + 1);
    }
}
