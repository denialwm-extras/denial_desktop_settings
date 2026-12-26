//! Denial's settings document as Settings shows it: the last one Denial
//! confirmed, with the edits still on their way and the slider being held
//! laid over it.
//!
//! A row follows the finger at once, a snapshot that left Denial before an
//! edit reached it does not pull the row back, and an edit Denial refuses
//! takes only itself out of what is shown.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use async_channel::Receiver;
use serde_json::Value;

use crate::denial::{Link, Refusal, Snapshot};

/// How long the program waits, once its window closed, for Denial to answer
/// the edits still on their way.
const GRACE: Duration = Duration::from_secs(5);
const LOOK_AGAIN: Duration = Duration::from_millis(50);

thread_local! {
    /// Edits Denial has not answered yet. They outlive the window they were
    /// made in, and never leave the thread that draws it.
    static UNANSWERED: Cell<usize> = const { Cell::new(0) };
}

/// Counts an edit until it is dropped.
struct Unanswered;

impl Unanswered {
    fn new() -> Self {
        UNANSWERED.with(|count| count.set(count.get() + 1));
        Self
    }
}

impl Drop for Unanswered {
    fn drop(&mut self) {
        UNANSWERED.with(|count| count.set(count.get() - 1));
    }
}

/// Whether the program has to stay `waited` after its window closed: until
/// Denial answered every edit, but not for good when it does not answer.
fn delivering(waited: Duration) -> bool {
    waited < GRACE && UNANSWERED.with(Cell::get) > 0
}

/// Waits, after the window closed, for the edits on their way and for what
/// `working` tells of, which has no limit. `sleep` waits that long.
pub async fn finish(working: impl Fn() -> bool, mut sleep: impl AsyncFnMut(Duration)) {
    let mut waited = Duration::ZERO;
    while working() || delivering(waited) {
        sleep(LOOK_AGAIN).await;
        waited += LOOK_AGAIN;
    }
    let lost = UNANSWERED.with(Cell::get);
    if lost > 0 {
        log::warn!("Denial did not answer {lost} changes before Settings closed");
    }
}

/// Sends the edits one at a time, in the order they were made: sent side by
/// side, two clicks on one toggle could land the wrong way round. What is
/// queued is still sent when the window closes, for as long as [`finish`]
/// keeps the program.
pub(super) async fn deliver(
    link: Link,
    queue: Receiver<Sent>,
    mut answered: impl FnMut(&Sent, Result<Snapshot, Refusal>),
) {
    while let Ok(sent) = queue.recv().await {
        let answer = link.edit(&*sent.edit).await;
        answered(&sent, answer);
    }
}

/// A change to the document. It writes values it already holds, so laying it
/// over a document that has it changes nothing.
pub(super) type Edit = Rc<dyn Fn(&mut Value)>;

/// An edit on its way to Denial.
pub(super) struct Sent {
    pub(super) id: u64,
    /// The setting's name, for the note when Denial refuses.
    pub(super) what: &'static str,
    pub(super) edit: Edit,
    _unanswered: Unanswered,
}

#[derive(Default)]
pub(super) struct Edits {
    confirmed: Option<Snapshot>,
    /// Edits Denial has not answered yet, in the order they were made.
    pending: Vec<(u64, Edit)>,
    /// What the slider being held asks for; never sent.
    held: Option<Edit>,
    last: u64,
}

impl Edits {
    /// The document to show; None while Denial does not answer.
    pub(super) fn shown(&self) -> Option<Value> {
        let mut document = self.confirmed.as_ref()?.document.clone();
        for (_, edit) in &self.pending {
            edit(&mut document);
        }
        if let Some(edit) = &self.held {
            edit(&mut document);
        }
        Some(document)
    }

    /// Takes the document Denial streams, or None when it stopped answering:
    /// after that its revisions may start over.
    pub(super) fn follow(&mut self, snapshot: Option<Snapshot>) {
        match snapshot {
            Some(snapshot) => self.confirm(snapshot),
            None => self.confirmed = None,
        }
    }

    /// The stream and the answers to edits come over separate connections,
    /// so an older document can arrive last.
    fn confirm(&mut self, snapshot: Snapshot) {
        if self
            .confirmed
            .as_ref()
            .is_none_or(|confirmed| confirmed.revision <= snapshot.revision)
        {
            self.confirmed = Some(snapshot);
        }
    }

    /// Lays `edit` over the document until Denial answers it, and lets go of
    /// the slider that made it.
    pub(super) fn send(&mut self, what: &'static str, edit: Edit) -> Sent {
        self.last += 1;
        self.held = None;
        self.pending.push((self.last, edit.clone()));
        Sent {
            id: self.last,
            what,
            edit,
            _unanswered: Unanswered::new(),
        }
    }

    /// Denial answered the edit `id`: with the document that has it, or None
    /// when it refused.
    pub(super) fn answered(&mut self, id: u64, applied: Option<Snapshot>) {
        self.pending.retain(|(pending, _)| *pending != id);
        // Without a confirmed document the stream is down, and its next
        // snapshot is the one to trust.
        if let Some(applied) = applied
            && self.confirmed.is_some()
        {
            self.confirm(applied);
        }
    }

    pub(super) fn hold(&mut self, edit: Edit) {
        self.held = Some(edit);
    }

    pub(super) fn let_go(&mut self) {
        self.held = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::denial::{at, put};
    use futures_lite::future::{block_on, or};
    use serde_json::json;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    fn snapshot(revision: u64, document: Value) -> Snapshot {
        Snapshot { revision, document }
    }

    fn set(path: &'static str, value: Value) -> Edit {
        Rc::new(move |document| put(document, path, value.clone()))
    }

    fn following(document: Value) -> Edits {
        let mut edits = Edits::default();
        edits.follow(Some(snapshot(1, document)));
        edits
    }

    fn shown(edits: &Edits, path: &str) -> Value {
        at(&edits.shown().unwrap(), path).clone()
    }

    #[test]
    fn a_toggle_shows_at_once_and_never_jumps_back() {
        let mut edits = following(json!({"a": false, "b": 1}));
        let sent = edits.send("A", set("a", json!(true)));
        assert_eq!(shown(&edits, "a"), true);
        // Someone else's change, streamed before Denial had this one.
        edits.follow(Some(snapshot(2, json!({"a": false, "b": 2}))));
        assert_eq!(shown(&edits, "a"), true);
        assert_eq!(shown(&edits, "b"), 2);
        edits.answered(sent.id, Some(snapshot(3, json!({"a": true, "b": 2}))));
        assert_eq!(shown(&edits, "a"), true);
        // The stream catches up late.
        edits.follow(Some(snapshot(2, json!({"a": false, "b": 2}))));
        assert_eq!(shown(&edits, "a"), true);
        edits.follow(Some(snapshot(3, json!({"a": true, "b": 2}))));
        assert_eq!(shown(&edits, "a"), true);
    }

    #[test]
    fn fast_clicks_end_on_the_last_one() {
        let mut edits = following(json!({"a": false}));
        let on = edits.send("A", set("a", json!(true)));
        let off = edits.send("A", set("a", json!(false)));
        let again = edits.send("A", set("a", json!(true)));
        for (sent, value) in [(on, true), (off, false), (again, true)] {
            assert_eq!(shown(&edits, "a"), true);
            let answer = snapshot(sent.id + 1, json!({"a": value}));
            edits.follow(Some(answer.clone()));
            assert_eq!(shown(&edits, "a"), true);
            edits.answered(sent.id, Some(answer));
            assert_eq!(shown(&edits, "a"), true);
        }
    }

    #[test]
    fn a_refused_edit_takes_only_itself_back() {
        let mut edits = following(json!({"a": 0, "b": 0, "c": 0}));
        let first = edits.send("A", set("a", json!(1)));
        let refused = edits.send("B", set("b", json!(1)));
        let last = edits.send("C", set("c", json!(1)));
        edits.answered(first.id, Some(snapshot(2, json!({"a": 1, "b": 0, "c": 0}))));
        edits.answered(refused.id, None);
        assert_eq!(edits.shown(), Some(json!({"a": 1, "b": 0, "c": 1})));
        edits.answered(last.id, None);
        assert_eq!(edits.shown(), Some(json!({"a": 1, "b": 0, "c": 0})));
    }

    #[test]
    fn a_refusal_shows_what_denial_confirmed_meanwhile() {
        let mut edits = following(json!({"a": 0}));
        let refused = edits.send("A", set("a", json!(1)));
        edits.follow(Some(snapshot(2, json!({"a": 7}))));
        edits.answered(refused.id, None);
        assert_eq!(shown(&edits, "a"), 7);
    }

    #[test]
    fn a_held_slider_stays_under_the_finger() {
        let mut edits = following(json!({"level": 0.2, "b": 0}));
        edits.hold(set("level", json!(0.5)));
        edits.follow(Some(snapshot(2, json!({"level": 0.2, "b": 1}))));
        assert_eq!(edits.shown(), Some(json!({"level": 0.5, "b": 1})));
        // Let go: the value stays while Denial saves it.
        let sent = edits.send("Level", set("level", json!(0.6)));
        edits.follow(Some(snapshot(3, json!({"level": 0.2, "b": 2}))));
        assert_eq!(shown(&edits, "level"), 0.6);
        edits.answered(sent.id, None);
        assert_eq!(shown(&edits, "level"), 0.2);
        // Leaving the page while holding keeps nothing.
        edits.hold(set("level", json!(0.9)));
        edits.let_go();
        assert_eq!(shown(&edits, "level"), 0.2);
    }

    #[test]
    fn a_new_deniald_may_count_from_the_start() {
        let mut edits = Edits::default();
        edits.follow(Some(snapshot(40, json!({"a": 1}))));
        let sent = edits.send("A", set("a", json!(2)));
        edits.follow(None);
        assert_eq!(edits.shown(), None);
        edits.answered(sent.id, Some(snapshot(41, json!({"a": 2}))));
        assert_eq!(edits.shown(), None);
        edits.follow(Some(snapshot(1, json!({"a": 3}))));
        assert_eq!(edits.shown(), Some(json!({"a": 3})));
    }

    /// A deniald with one document, `slow` to answer; None never answers.
    fn denial(name: &str, slow: Option<Duration>) -> (PathBuf, Arc<Mutex<Value>>) {
        let name = format!("settings-edits-{name}-{}.sock", std::process::id());
        let socket = std::env::temp_dir().join(name);
        let _ = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).unwrap();
        let document = Arc::new(Mutex::new(json!({"a": 0, "b": 0, "c": 0})));
        let kept = document.clone();
        std::thread::spawn(move || {
            let mut revision = 1;
            let mut unanswered = Vec::new();
            for connection in listener.incoming() {
                let mut connection = connection.unwrap();
                let Some(slow) = slow else {
                    unanswered.push(connection);
                    continue;
                };
                let mut line = String::new();
                BufReader::new(&connection).read_line(&mut line).unwrap();
                std::thread::sleep(slow);
                let request: Value = serde_json::from_str(&line).unwrap();
                let mut document = kept.lock().unwrap();
                if request["method"] == "settings.document.apply" {
                    let asked = request["params"]["document"].as_str().unwrap();
                    *document = serde_json::from_str(asked).unwrap();
                    revision += 1;
                }
                let result = json!({"revision": revision, "document": document.to_string()});
                writeln!(connection, "{}", json!({"ok": true, "result": result})).unwrap();
            }
        });
        (socket, document)
    }

    /// Queues three edits, closes the window and stays as `main` does.
    /// Returns how long that took.
    fn close_with_three_edits(socket: PathBuf) -> Duration {
        let (queue, queued) = async_channel::unbounded();
        let mut edits = following(json!({"a": 0, "b": 0, "c": 0}));
        for path in ["a", "b", "c"] {
            queue
                .try_send(edits.send(path, set(path, json!(1))))
                .unwrap();
        }
        drop((edits, queue));
        let closed = Instant::now();
        let sending = async {
            deliver(Link::at(socket.clone()), queued, |_, _| {}).await;
            std::future::pending().await
        };
        let staying = finish(
            || false,
            async |time| {
                async_io::Timer::after(time).await;
            },
        );
        block_on(or(staying, sending));
        let took = closed.elapsed();
        std::fs::remove_file(socket).unwrap();
        took
    }

    #[test]
    fn closing_the_window_loses_no_queued_edit() {
        let (socket, document) = denial("slow", Some(Duration::from_millis(60)));
        let took = close_with_three_edits(socket);
        assert_eq!(*document.lock().unwrap(), json!({"a": 1, "b": 1, "c": 1}));
        assert!(took < GRACE, "stayed for {took:?}");
    }

    #[test]
    fn a_denial_that_never_answers_does_not_keep_settings() {
        let (socket, document) = denial("silent", None);
        let took = close_with_three_edits(socket);
        assert_eq!(document.lock().unwrap()["a"], 0);
        assert!(took >= GRACE && took < GRACE * 2, "stayed for {took:?}");
    }

    #[test]
    fn only_edits_have_a_limit() {
        let slept = Cell::new(Duration::ZERO);
        let sleep = async |time| slept.set(slept.get() + time);
        block_on(finish(|| false, sleep));
        assert_eq!(slept.get(), Duration::ZERO);
        // A plugin request goes on for as long as it needs.
        block_on(finish(|| slept.get() < GRACE * 3, sleep));
        assert_eq!(slept.get(), GRACE * 3);
    }
}
