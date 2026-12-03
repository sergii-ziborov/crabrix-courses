//! Crabrix check for `tokio-oneshot-reply` (cargo-harness-v1).
//! Runs after the learner's `main` and calls the lab's own items.
use super::*;
use ::std::future::{Future, poll_fn};
use ::std::task::Poll;
use ::tokio::runtime::Builder;
use ::tokio::sync::{mpsc, oneshot};
use ::tokio::task::yield_now;

/// Polls `future` once per scheduler turn; fails the check after `turns` turns.
async fn bounded<F: Future>(turns: u32, what: &str, future: F) -> F::Output {
    let mut future = ::std::pin::pin!(future);
    for _ in 0..turns {
        if let Poll::Ready(output) = poll_fn(|cx| Poll::Ready(future.as_mut().poll(cx))).await {
            return output;
        }
        yield_now().await;
    }
    ::std::panic!("crabrix check: {what} was still waiting after {turns} scheduler turns")
}

/// One `Add` with the check's own reply channel; `None` when no reply comes.
async fn add_once(actor: &mpsc::Sender<Command>, amount: u64) -> Option<u64> {
    let (reply, response) = oneshot::channel();
    actor.send(Command::Add { amount, reply }).await.ok()?;
    response.await.ok()
}

/// One `Get` with the check's own reply channel; `None` when no reply comes.
async fn get_once(actor: &mpsc::Sender<Command>) -> Option<u64> {
    let (reply, response) = oneshot::channel();
    actor.send(Command::Get { reply }).await.ok()?;
    response.await.ok()
}

pub fn run() {
    let runtime = Builder::new_current_thread().build().unwrap();
    runtime.block_on(async {
        let (tx, rx) = mpsc::channel(4);
        let actor = ::tokio::spawn(counter_actor(rx));
        let mut replies = Vec::new();
        for amount in [5, 10, 20] {
            replies.push(bounded(200, "an Add request", add_once(&tx, amount)).await);
        }
        ::std::assert_eq!(
            replies,
            [Some(5), Some(15), Some(35)],
            "crabrix check: every Add must be answered with the new total"
        );
        ::std::assert_eq!(
            bounded(200, "a Get request", get_once(&tx)).await,
            Some(35),
            "crabrix check: Get must be answered with the current total"
        );

        // A caller that gave up: its reply cannot be delivered, the actor keeps serving.
        let (reply, response) = oneshot::channel();
        drop(response);
        let sent = bounded(
            200,
            "sending an Add whose caller gave up",
            tx.send(Command::Add { amount: 100, reply }),
        )
        .await;
        ::std::assert!(
            sent.is_ok(),
            "crabrix check: the actor stopped receiving commands"
        );
        ::std::assert_eq!(
            bounded(200, "a Get after an abandoned reply", get_once(&tx)).await,
            Some(135),
            "crabrix check: after a caller drops its receiver the actor must count the Add and keep serving, not panic"
        );

        drop(tx);
        match bounded(200, "the actor after every sender is gone", actor).await {
            Ok(total) => ::std::assert_eq!(
                total, 135,
                "crabrix check: the actor must return its final total when every sender is gone"
            ),
            Err(error) => ::std::panic!("crabrix check: the actor did not complete: {error}"),
        }

        let (tx, rx) = mpsc::channel(1);
        drop(tx);
        ::std::assert_eq!(
            bounded(50, "an actor without commands", counter_actor(rx)).await,
            0,
            "crabrix check: an actor that never gets a command must return 0"
        );
    });
    println!("tokio-oneshot-reply: verified");
}
