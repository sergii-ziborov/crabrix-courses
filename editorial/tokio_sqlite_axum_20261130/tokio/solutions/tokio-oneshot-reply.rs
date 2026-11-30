//! Lab: a request carries its own reply channel (mpsc + oneshot).
//! Run: cargo run    Tests: cargo test
use tokio::runtime::Builder;
use tokio::sync::{mpsc, oneshot};

enum Command {
    Add {
        amount: u64,
        reply: oneshot::Sender<u64>,
    },
    Get {
        reply: oneshot::Sender<u64>,
    },
}

/// The actor owns the total and answers each request on its oneshot.
/// A caller that dropped its receiver makes `send` return `Err`; that is
/// the caller's choice, so the actor ignores it and keeps serving.
async fn counter_actor(mut commands: mpsc::Receiver<Command>) -> u64 {
    let mut total = 0;
    while let Some(command) = commands.recv().await {
        match command {
            Command::Add { amount, reply } => {
                total += amount;
                let _ = reply.send(total);
            }
            Command::Get { reply } => {
                let _ = reply.send(total);
            }
        }
    }
    total
}

#[derive(Debug, PartialEq)]
enum CallError {
    ActorStopped,
    NoReply,
}

async fn add(actor: &mpsc::Sender<Command>, amount: u64) -> Result<u64, CallError> {
    let (reply, response) = oneshot::channel();
    actor
        .send(Command::Add { amount, reply })
        .await
        .map_err(|_| CallError::ActorStopped)?;
    response.await.map_err(|_| CallError::NoReply)
}

async fn get(actor: &mpsc::Sender<Command>) -> Result<u64, CallError> {
    let (reply, response) = oneshot::channel();
    actor
        .send(Command::Get { reply })
        .await
        .map_err(|_| CallError::ActorStopped)?;
    response.await.map_err(|_| CallError::NoReply)
}

async fn scenario() -> (Vec<u64>, u64, Result<u64, CallError>) {
    let (tx, rx) = mpsc::channel(4);
    let actor = tokio::spawn(counter_actor(rx));
    let mut replies = Vec::new();
    for amount in [5, 10, 20] {
        replies.push(add(&tx, amount).await.unwrap());
    }
    // An impatient caller: sends a request, then drops its receiver.
    let (reply, response) = oneshot::channel();
    tx.send(Command::Add { amount: 100, reply }).await.unwrap();
    drop(response);
    replies.push(get(&tx).await.unwrap());
    drop(tx);
    let total = actor.await.expect("the actor must not panic");
    // Calling an actor whose receiver is gone reports it, never hangs.
    let (late, closed) = mpsc::channel(1);
    drop(closed);
    (replies, total, add(&late, 1).await)
}

fn main() {
    let runtime = Builder::new_current_thread().build().unwrap();
    let (replies, total, late) = runtime.block_on(scenario());
    println!("replies {replies:?}, final total {total}, late call {late:?}");
    assert_eq!(replies, [5, 15, 35, 135]);
    assert_eq!(total, 135);
    assert_eq!(late, Err(CallError::ActorStopped));
    println!("tokio-oneshot-reply: ok total={total}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runtime() -> tokio::runtime::Runtime {
        Builder::new_current_thread().build().unwrap()
    }

    #[test]
    fn get_after_adds_sees_the_sum() {
        runtime().block_on(async {
            let (tx, rx) = mpsc::channel(2);
            let actor = tokio::spawn(counter_actor(rx));
            add(&tx, 2).await.unwrap();
            add(&tx, 3).await.unwrap();
            assert_eq!(get(&tx).await, Ok(5));
            drop(tx);
            assert_eq!(actor.await.unwrap(), 5);
        });
    }

    #[test]
    fn abandoned_reply_does_not_stop_the_actor() {
        assert_eq!(runtime().block_on(scenario()).1, 135);
    }

    #[test]
    fn no_commands_means_total_zero() {
        runtime().block_on(async {
            let (tx, rx) = mpsc::channel(1);
            drop(tx);
            assert_eq!(counter_actor(rx).await, 0);
        });
    }
}
