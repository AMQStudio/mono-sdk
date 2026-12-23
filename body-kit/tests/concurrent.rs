//! Bodies that work on several requests at once, over both runtimes.

use std::io::{BufRead, BufReader, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use monoharness_body_kit::PersistentBodyRuntime;
use monoharness_body_sdk::{
    ActionCancelParams, ActionCancelResult, ActionExecuteParams, ActionExecuteResult, ActionId,
    ApprovalResolveParams, ApprovalResolveResult, BodyDiscoverParams, BodyDiscoverResult, BodyId,
    BodyRuntime, CURRENT_PROTOCOL_VERSION, CapabilityId, ConcurrentBodyHandler, LineDispatcher,
    Receipt, ReceiptOutcome, Time, Waist2Error, run_stdio_concurrent,
};
use serde_json::{Value, json};

const WORK: Duration = Duration::from_millis(300);

#[derive(Default)]
struct Slow {
    runs: AtomicUsize,
    cancelled: Mutex<Vec<ActionId>>,
    changed: Condvar,
}

fn receipt(action_id: ActionId, outcome: ReceiptOutcome) -> Receipt {
    Receipt {
        action_id,
        capability_id: CapabilityId::new("files.read"),
        outcome,
        reason_code: None,
        detail: None,
        termination_reason: None,
        progress: None,
        delivered_units: None,
        h_act: None,
        timestamp_ms: Time::from_millis(1),
    }
}

impl ConcurrentBodyHandler for Slow {
    fn discover(&self, _: BodyDiscoverParams) -> Result<BodyDiscoverResult, Waist2Error> {
        Ok(BodyDiscoverResult {
            body_id: BodyId::new("slow"),
            protocol_version: CURRENT_PROTOCOL_VERSION,
            capabilities: Vec::new(),
            places: Vec::new(),
        })
    }

    /// Works for [`WORK`]; `forever` works until it is cancelled.
    fn execute(&self, p: ActionExecuteParams) -> Result<ActionExecuteResult, Waist2Error> {
        self.runs.fetch_add(1, Ordering::SeqCst);
        assert_ne!(p.action_id.as_str(), "panic");
        let limit = if p.action_id.as_str() == "forever" {
            Duration::from_secs(20)
        } else {
            WORK
        };
        let cancelled = self.cancelled.lock().expect("lock");
        let _ = self
            .changed
            .wait_timeout_while(cancelled, limit, |ids| !ids.contains(&p.action_id));
        Ok(ActionExecuteResult {
            accepted: true,
            receipt: Some(receipt(p.action_id, ReceiptOutcome::Done)),
        })
    }

    fn cancel(&self, p: ActionCancelParams) -> Result<ActionCancelResult, Waist2Error> {
        self.cancelled
            .lock()
            .expect("lock")
            .push(p.action_id.clone());
        self.changed.notify_all();
        Ok(ActionCancelResult {
            cancelled: true,
            receipt: Some(receipt(p.action_id, ReceiptOutcome::Failed)),
        })
    }

    fn resolve_approval(
        &self,
        _: ApprovalResolveParams,
    ) -> Result<ApprovalResolveResult, Waist2Error> {
        Ok(ApprovalResolveResult { applied: true })
    }
}

struct Wire {
    requests: std::io::PipeWriter,
    replies: Receiver<Value>,
}

impl Wire {
    fn send(&mut self, id: u64, method: &str, key: &str, mut params: Value) {
        params["headers"] =
            json!({ "idempotency_key": key, "protocol_version": CURRENT_PROTOCOL_VERSION });
        let line = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        writeln!(self.requests, "{line}").expect("send");
    }

    fn execute(&mut self, id: u64, action: &str) {
        let params = json!({
            "action_id": action,
            "capability_id": "files.read",
            "payload": [],
            "h_act": "h",
            "places": ["files:main"],
            "audience": ["owner"],
        });
        self.send(id, "action/execute", action, params);
    }

    fn reply(&self) -> Value {
        self.replies
            .recv_timeout(Duration::from_secs(10))
            .expect("reply")
    }
}

/// Runs `test` against a body on each runtime.
fn with_body(test: impl Fn(&mut Wire, &Slow)) {
    fn run(runtime: impl LineDispatcher, test: impl Fn(&mut Wire, &Slow)) {
        let body = Slow::default();
        let (requests_out, requests) = std::io::pipe().expect("pipe");
        let (replies_out, replies_in) = std::io::pipe().expect("pipe");
        std::thread::scope(|scope| {
            scope.spawn(|| {
                run_stdio_concurrent(runtime, BufReader::new(requests_out), replies_in, &body)
                    .expect("body");
            });
            let (tx, replies) = channel();
            scope.spawn(move || {
                for line in BufReader::new(replies_out).lines() {
                    let reply = serde_json::from_str(&line.expect("line")).expect("json");
                    if tx.send(reply).is_err() {
                        break;
                    }
                }
            });
            let mut wire = Wire { requests, replies };
            test(&mut wire, &body);
        });
    }
    run(BodyRuntime::default(), &test);
    run(PersistentBodyRuntime::new(None), &test);
}

#[test]
fn several_actions_run_at_once() {
    with_body(|wire, _| {
        let start = Instant::now();
        for id in 1..=3 {
            wire.execute(id, &format!("act-{id}"));
        }
        let replies: Vec<Value> = (0..3).map(|_| wire.reply()).collect();
        for reply in &replies {
            assert_eq!(reply["result"]["receipt"]["outcome"], "done", "{reply}");
        }
        let mut ids: Vec<_> = replies.iter().map(|reply| reply["id"].as_u64()).collect();
        ids.sort_unstable();
        assert_eq!(ids, [Some(1), Some(2), Some(3)]);
        assert!(start.elapsed() < WORK * 2, "{:?}", start.elapsed());
    });
}

#[test]
fn cancel_is_answered_while_the_action_runs() {
    with_body(|wire, _| {
        wire.execute(1, "forever");
        wire.send(
            2,
            "action/cancel",
            "stop",
            json!({ "action_id": "forever" }),
        );
        let cancel = wire.reply();
        assert_eq!(
            (&cancel["id"], &cancel["result"]["cancelled"]),
            (&json!(2), &json!(true))
        );
        assert_eq!(wire.reply()["id"], 1, "the action ends");
    });
}

#[test]
fn a_repeated_request_runs_once() {
    with_body(|wire, body| {
        wire.execute(1, "act");
        wire.execute(2, "act");
        let (first, second) = (wire.reply(), wire.reply());
        assert_eq!(first["result"], second["result"]);
        assert_eq!(body.runs.load(Ordering::SeqCst), 1);
    });
}

#[test]
fn a_panic_is_an_error_reply_and_discovery_declares_concurrency() {
    with_body(|wire, _| {
        wire.execute(1, "panic");
        assert!(wire.reply()["error"]["message"].is_string());
        wire.send(2, "body/discover", "d", json!({}));
        assert_eq!(wire.reply()["result"]["_meta"]["concurrent"], true);
    });
}
