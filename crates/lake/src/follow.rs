//! A lake as a source of a world: round after round on a thread of its own, it tells the
//! world the faults it reads and how many lines announced one through the stretch of time
//! that is shown, and it can be asked for another stretch.

use crate::narrow::{Narrow, Window};
use crate::{Lake, MILLI, Nanos, SECOND};
use diorama_model::{Delta, Port, Request, Source, SourceState, fault_kinds};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub struct Follow<L: Lake + Send + 'static> {
    name: String,
    narrow: Narrow<L>,
    /// The moment now, in nanoseconds since 1970.
    now: Box<dyn Fn() -> Nanos + Send>,
}

/// The stretch a question asks for: from a moment to another, or with no end, as long a
/// stretch as lies between that moment and now, moving on with time.
fn asked(from: i64, to: Option<i64>, now: Nanos) -> Window {
    // What is asked may come from any program. A moment before 1970 or beyond the year 2200
    // is taken for the nearest that a store's clock holds: further off, the arithmetic of a
    // stretch would not hold either.
    let moment = |millis: i64| millis.saturating_mul(MILLI).clamp(0, FARTHEST);
    let from = moment(from);
    match to {
        Some(to) => Window::Between(from, moment(to).max(from)),
        None => Window::Last(now.saturating_sub(from).clamp(SECOND, FARTHEST)),
    }
}

/// The beginning of the year 2200, in nanoseconds since 1970.
const FARTHEST: Nanos = 7_258_118_400 * SECOND;

impl<L: Lake + Send + 'static> Follow<L> {
    /// How long is waited at most before a store that did not answer is asked again.
    const LONGEST: Duration = Duration::from_secs(60);

    /// A lake read through a stretch of time. Its faults are named after it under their
    /// things, so that two lakes that hold the logs of one pod do not write over each other.
    pub fn new(lake: L, window: Window) -> Follow<L> {
        let name = lake.name();
        let narrow = Narrow::new(lake, window).named(&format!("fault-{name}-"));
        let now =
            Box::new(|| SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_nanos() as Nanos));
        Follow { name, narrow, now }
    }

    /// Under another name than the store's kind: the second of two stores of a kind. Its
    /// faults are named after it too, or the two would write over each other's.
    pub fn named(mut self, name: &str) -> Follow<L> {
        self.name = name.into();
        self.narrow = self.narrow.named(&format!("fault-{}-", name.replace(' ', "-")));
        self
    }

    /// With another clock than the machine's.
    pub fn clocked(mut self, now: impl Fn() -> Nanos + Send + 'static) -> Follow<L> {
        self.now = Box::new(now);
        self
    }
}

impl<L: Lake + Send + 'static> Source for Follow<L> {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn run(mut self: Box<Self>, port: Port) {
        let name = self.name.clone();
        // A fault and its calls are kinds of things: a world that no cluster described has
        // not been told of them.
        if !port.send(fault_kinds().map(Delta::Kind).to_vec()) {
            return;
        }
        let every = Duration::from_nanos(self.narrow.lake().every().max(0) as u64);
        let mut told: Option<SourceState> = None;
        let mut wait = every;
        loop {
            let round = self.narrow.round((self.now)());
            let (state, failed) = match &round {
                Ok(round) => match &round.failed {
                    Some(reason) => (SourceState::Failed { reason: reason.clone() }, true),
                    None => (SourceState::Live, false),
                },
                Err(reason) => (SourceState::Failed { reason: reason.clone() }, true),
            };
            if told.as_ref() != Some(&state) {
                if !port.state(&name, state.clone()) {
                    return;
                }
                told = Some(state);
            }
            if let Ok(round) = round {
                let sent = port.send(round.deltas) && round.tally.is_none_or(|tally| port.tally(&name, tally));
                if !sent {
                    return;
                }
            }
            // A store that does not answer is asked again after twice as long each time, up
            // to a minute; one that answers, at its own pace.
            wait = if failed { (wait * 2).min(Self::LONGEST) } else { every };
            // Between rounds, questions are listened for: another stretch of time is shown
            // at once.
            let until = Instant::now() + wait;
            loop {
                match port.requests.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    Ok(Request::Window { from, to }) => {
                        self.narrow.show(asked(from, to, (self.now)()));
                        break;
                    }
                    Ok(_) => {}
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }
    }
}
