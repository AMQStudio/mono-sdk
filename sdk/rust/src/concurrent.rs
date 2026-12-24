//! NDJSON `stdio` framing for bodies that work on several requests at once.

use std::collections::HashSet;
use std::io::{self, BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};

use crate::{
    ActionCancelParams, ActionCancelResult, ActionExecuteParams, ActionExecuteResult, ActionId,
    ApprovalResolveParams, ApprovalResolveResult, BodyDiscoverParams, BodyDiscoverResult,
    BodyHandler, BodyShutdownParams, BodyShutdownResult, HookDecideParams, HookDecideResult,
    PerceptEmitParams, PerceptEmitResult, QuestionAnswerParams, QuestionAnswerResult, Waist2Error,
};

/// A body that works on several requests at once.
///
/// `execute` and `resolve_approval` run on their own threads and may take long. The other
/// methods run on the thread that reads requests, so they must return quickly.
pub trait ConcurrentBodyHandler: Sync {
    fn discover(&self, params: BodyDiscoverParams) -> Result<BodyDiscoverResult, Waist2Error>;
    fn execute(&self, params: ActionExecuteParams) -> Result<ActionExecuteResult, Waist2Error>;
    /// Called at once, also while `execute` works on that action.
    fn cancel(&self, params: ActionCancelParams) -> Result<ActionCancelResult, Waist2Error>;
    fn resolve_approval(
        &self,
        params: ApprovalResolveParams,
    ) -> Result<ApprovalResolveResult, Waist2Error>;
    fn on_percept(&self, _p: PerceptEmitParams) -> Result<PerceptEmitResult, Waist2Error> {
        Ok(PerceptEmitResult { accepted: true })
    }
    fn on_question(&self, _p: QuestionAnswerParams) -> Result<QuestionAnswerResult, Waist2Error> {
        Ok(QuestionAnswerResult { accepted: true })
    }
    fn on_shutdown(&self, _p: BodyShutdownParams) -> Result<BodyShutdownResult, Waist2Error> {
        Ok(BodyShutdownResult { accepted: true })
    }
    /// Answers a hook that the plugin declared in `contributes.events.hooks`.
    fn decide(&self, _p: HookDecideParams) -> Result<HookDecideResult, Waist2Error> {
        Ok(crate::unanswered_hook())
    }
    /// Optional `_meta` object of `body/discover`. `concurrent` is added to it.
    fn discover_meta(&self) -> Option<Value> {
        None
    }
}

/// A runtime that keeps the journal and the replies of a body, such as [`crate::BodyRuntime`].
pub trait LineDispatcher: Send {
    fn dispatch_line(&mut self, line: &str, handler: &mut dyn BodyHandler) -> Option<String>;
}

impl LineDispatcher for crate::BodyRuntime {
    fn dispatch_line(&mut self, line: &str, handler: &mut dyn BodyHandler) -> Option<String> {
        Self::dispatch_line(self, line, handler)
    }
}

/// Work that must not hold up the other requests.
enum Work {
    Execute(ActionExecuteParams),
    Approval(ApprovalResolveParams),
}

impl Work {
    fn action_id(&self) -> &ActionId {
        match self {
            Self::Execute(p) => &p.action_id,
            Self::Approval(p) => &p.action_id,
        }
    }
}

enum Outcome {
    Execute(Result<ActionExecuteResult, Waist2Error>),
    Approval(Result<ApprovalResolveResult, Waist2Error>),
}

/// The handler as the runtime sees it. Long work is not done here: the first pass of a request
/// takes the work out, the second one puts its outcome in.
struct Pass<'a, H> {
    handler: &'a H,
    work: Option<Work>,
    outcome: Option<Outcome>,
}

fn taken_out() -> Waist2Error {
    Waist2Error::invalid_receipt_transition("the action is still running")
}

impl<H: ConcurrentBodyHandler> BodyHandler for Pass<'_, H> {
    fn discover(&mut self, params: BodyDiscoverParams) -> Result<BodyDiscoverResult, Waist2Error> {
        self.handler.discover(params)
    }

    fn execute(&mut self, params: ActionExecuteParams) -> Result<ActionExecuteResult, Waist2Error> {
        if let Some(Outcome::Execute(result)) = self.outcome.take() {
            return result;
        }
        self.work = Some(Work::Execute(params));
        Err(taken_out())
    }

    fn cancel(&mut self, params: ActionCancelParams) -> Result<ActionCancelResult, Waist2Error> {
        self.handler.cancel(params)
    }

    fn resolve_approval(
        &mut self,
        params: ApprovalResolveParams,
    ) -> Result<ApprovalResolveResult, Waist2Error> {
        if let Some(Outcome::Approval(result)) = self.outcome.take() {
            return result;
        }
        self.work = Some(Work::Approval(params));
        Err(taken_out())
    }

    fn on_percept(&mut self, p: PerceptEmitParams) -> Result<PerceptEmitResult, Waist2Error> {
        self.handler.on_percept(p)
    }

    fn on_question(
        &mut self,
        p: QuestionAnswerParams,
    ) -> Result<QuestionAnswerResult, Waist2Error> {
        self.handler.on_question(p)
    }

    fn on_shutdown(&mut self, p: BodyShutdownParams) -> Result<BodyShutdownResult, Waist2Error> {
        self.handler.on_shutdown(p)
    }

    fn decide(&mut self, p: HookDecideParams) -> Result<HookDecideResult, Waist2Error> {
        self.handler.decide(p)
    }

    fn discover_meta(&self) -> Option<Value> {
        let mut meta = self.handler.discover_meta().unwrap_or_else(|| json!({}));
        meta["concurrent"] = json!(true);
        Some(meta)
    }
}

struct Desk<'a, D, H> {
    dispatcher: Mutex<D>,
    /// Actions that a thread works on. A repeated request waits for the first one.
    running: Mutex<HashSet<ActionId>>,
    finished: Condvar,
    handler: &'a H,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<D: LineDispatcher, H: ConcurrentBodyHandler> Desk<'_, D, H> {
    fn pass(&self, line: &str, outcome: Option<Outcome>) -> (Option<String>, Option<Work>) {
        let mut pass = Pass {
            handler: self.handler,
            work: None,
            outcome,
        };
        let reply = lock(&self.dispatcher).dispatch_line(line, &mut pass);
        (reply, pass.work)
    }

    /// Does the work of `line` and returns the reply.
    fn finish(&self, line: &str, mut work: Work) -> Option<String> {
        let id = work.action_id().clone();
        let mut running = lock(&self.running);
        while running.contains(&id) {
            running = self
                .finished
                .wait(running)
                .unwrap_or_else(PoisonError::into_inner);
            // The first request may have been answered meanwhile: then this is its reply.
            match self.pass(line, None) {
                (_, Some(again)) => work = again,
                (reply, None) => return reply,
            }
        }
        running.insert(id.clone());
        drop(running);
        let outcome = match work {
            Work::Execute(p) => Outcome::Execute(guarded(|| self.handler.execute(p))),
            Work::Approval(p) => Outcome::Approval(guarded(|| self.handler.resolve_approval(p))),
        };
        let (reply, _) = self.pass(line, Some(outcome));
        lock(&self.running).remove(&id);
        self.finished.notify_all();
        reply
    }
}

/// A handler that panics still gives an answer, so that nobody waits for it.
fn guarded<T>(work: impl FnOnce() -> Result<T, Waist2Error>) -> Result<T, Waist2Error> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| {
        Err(Waist2Error::invalid_receipt_transition(
            "the body failed while it worked on the request",
        ))
    })
}

fn write_line(writer: &Mutex<impl Write>, line: &str) -> io::Result<()> {
    let mut writer = lock(writer);
    writeln!(writer, "{line}")?;
    writer.flush()
}

/// Reads requests until EOF. Actions run on their own threads and are answered when they are
/// done, everything else is answered at once. `body/discover` declares `concurrent`.
///
/// # Errors
/// When reading a request or writing a reply fails.
pub fn run_stdio_concurrent<H: ConcurrentBodyHandler>(
    dispatcher: impl LineDispatcher,
    reader: impl BufRead,
    writer: impl Write + Send,
    handler: &H,
) -> io::Result<()> {
    let desk = Desk {
        dispatcher: Mutex::new(dispatcher),
        running: Mutex::new(HashSet::new()),
        finished: Condvar::new(),
        handler,
    };
    let writer = Mutex::new(writer);
    std::thread::scope(|scope| {
        for line in reader.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            match desk.pass(&line, None) {
                (_, Some(work)) => {
                    let (desk, writer) = (&desk, &writer);
                    scope.spawn(move || {
                        if let Some(reply) = desk.finish(&line, work)
                            && let Err(err) = write_line(writer, &reply)
                        {
                            eprintln!("[ERROR][body-sdk] failed to write a reply: {err}");
                        }
                    });
                }
                (Some(reply), None) => write_line(&writer, &reply)?,
                (None, None) => {}
            }
        }
        Ok(())
    })
}
