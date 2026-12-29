//! The trace view (Spec section 6), split across the link (Spec
//! section 8): admin-con reads the agent's trace through the weaver-admin
//! service (the feed at the operator contract's version 11, `link::feed_door`;
//! below it the relay, `link::relay`) and streams it over the link
//! (`link::admin_con`), and the server holds the bounded rings and the
//! per-agent broadcast the views render from. Every discontinuity is a
//! mark, never smoothed, its reason a sentence naming what was not relayed
//! and why:
//!
//! - admin-con's (`Item::Mark` and `frame_of` in `link::admin_con`): a
//!   record past the relay's bound, or one whose frame would pass the line
//!   bound; a backfill begun inside the file; a file truncated, rewritten
//!   or replaced, and a position the relay refused; a record that is not
//!   UTF-8, or a line that did not parse as JSON (`parse_line` below);
//! - the server's (`TraceViews::mark`, called in `link::listener`): admin-con
//!   reconnected, and the link to admin-con lost.
//!
//! **Section 8 charters the link and names none of its frames**, so the
//! roster below and the discontinuity mark cite it for the link and not
//! for the thing named. Discontinuity appears nowhere in that Spec and
//! roster appears once, in another sense.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

/// The window's bound, events per agent; the trace module's own copy
/// (`assets/surfaces/trace.js`) is pinned to it.
pub const RING_CAP: usize = 10_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceEvent {
    pub seq: u64,
    /// None for real events; Some(reason) for a discontinuity mark, the
    /// sentence admin-con or the server wrote (the module's header lists
    /// what they report).
    pub mark: Option<String>,
    pub run: Option<String>,
    pub turn: Option<String>,
    pub kind: Option<String>,
    pub raw: serde_json::Value,
    /// **Whether the event was the replay's**: the listener's verdict
    /// against the opening's boundary, set where it lands the frame
    /// (`land_event` in `link::listener`) and never taken from admin-con's
    /// flag. False for the server's own marks and wherever else an event is
    /// built, since only the listener knows; a frame from a connector that
    /// sends no such member reads it false, and the listener sets it.
    #[serde(default)]
    pub replayed: bool,
}

/// The server's mark where admin-con is back.
pub const RECONNECTED: &str = "admin-con reconnected: a replay follows";
/// How its mark of a link lost begins, the reason after it.
pub const LINK_LOST: &str = "link to admin-con lost: ";

impl TraceEvent {
    /// **Whether lines of the trace may be missing here**: any mark but the
    /// server's own two of the link, which lose none by themselves. What a
    /// reconnect does not bring again has a mark of its own.
    pub fn lost_lines(&self) -> bool {
        self.mark
            .as_deref()
            .is_some_and(|m| m != RECONNECTED && !m.starts_with(LINK_LOST))
    }
}

// ---------- server half: rings and broadcast ----------

struct View {
    ring: Mutex<VecDeque<TraceEvent>>,
    tx: broadcast::Sender<TraceEvent>,
}

/// The server's per-agent views, fed by the link. Agents register
/// dynamically as hellos announce them, roster-by-hello (Spec
/// section 8, and the frame rule in this module's header). Views are
/// never removed: a view over a departed agent stays readable,
/// honestly stale.
#[derive(Clone)]
pub struct TraceViews {
    views: Arc<Mutex<HashMap<String, Arc<View>>>>,
    /// **The server stopping** (#476): set once, at the stop signal, and
    /// read by every live view, which then closes with its reason, so no
    /// open tab holds the server's graceful stop.
    stopping: Arc<tokio::sync::watch::Sender<bool>>,
}

impl TraceViews {
    pub fn new() -> Self {
        Self {
            views: Arc::new(Mutex::new(HashMap::new())),
            stopping: Arc::new(tokio::sync::watch::Sender::new(false)),
        }
    }

    /// **The server stops**: every live view of these windows closes, the
    /// ones open now and any opened after.
    pub fn stop(&self) {
        self.stopping.send_replace(true);
    }

    /// Whether the server is stopping, as a live view watches it.
    pub fn stopping(&self) -> tokio::sync::watch::Receiver<bool> {
        self.stopping.subscribe()
    }

    pub fn ensure(&self, agent: &str) {
        self.views
            .lock()
            .unwrap()
            .entry(agent.to_owned())
            .or_insert_with(|| {
                let (tx, _) = broadcast::channel(1024);
                Arc::new(View {
                    ring: Mutex::new(VecDeque::with_capacity(RING_CAP)),
                    tx,
                })
            });
    }

    fn view(&self, agent: &str) -> Option<Arc<View>> {
        self.views.lock().unwrap().get(agent).cloned()
    }

    /// Ingest one event from the link. Sequence numbers are clamped
    /// monotonic per view: the connector's epoch-based numbering can
    /// fold back on a same-second reconnect, and a view's own order
    /// must not.
    pub fn ingest(&self, agent: &str, mut ev: TraceEvent) {
        self.ensure(agent);
        let Some(view) = self.view(agent) else { return };
        {
            let mut ring = view.ring.lock().unwrap();
            if let Some(last) = ring.back()
                && ev.seq <= last.seq
            {
                ev.seq = last.seq + 1;
            }
            if ring.len() == RING_CAP {
                ring.pop_front();
            }
            ring.push_back(ev.clone());
        }
        let _ = view.tx.send(ev);
    }

    /// Insert a server-authored discontinuity mark into one agent's
    /// view - the link's own honesty (Spec section 8).
    pub fn mark(&self, agent: &str, reason: &str) {
        self.ensure(agent);
        let Some(view) = self.view(agent) else { return };
        let seq = view
            .ring
            .lock()
            .unwrap()
            .back()
            .map(|e| e.seq + 1)
            .unwrap_or(1);
        let ev = TraceEvent {
            seq,
            mark: Some(reason.to_owned()),
            run: None,
            turn: None,
            kind: None,
            raw: serde_json::Value::Null,
            replayed: false,
        };
        self.ingest(agent, ev);
    }

    /// Whether a view exists and holds anything - the pump's test for
    /// bracketing a reconnect's fresh backfill.
    pub fn has_events(&self, agent: &str) -> bool {
        self.view(agent)
            .map(|v| !v.ring.lock().unwrap().is_empty())
            .unwrap_or(false)
    }

    pub fn snapshot(&self, agent: &str) -> Option<Vec<TraceEvent>> {
        self.view(agent)
            .map(|v| v.ring.lock().unwrap().iter().cloned().collect())
    }

    pub fn subscribe(&self, agent: &str) -> Option<broadcast::Receiver<TraceEvent>> {
        self.view(agent).map(|v| v.tx.subscribe())
    }

    /// How many views subscribe to an agent's window.
    #[cfg(any(test, feature = "stand-ins"))]
    pub fn watchers(&self, agent: &str) -> usize {
        self.view(agent).map(|v| v.tx.receiver_count()).unwrap_or(0)
    }
}

impl Default for TraceViews {
    fn default() -> Self {
        Self::new()
    }
}

// ---------- one record as an event ----------

pub fn parse_line(seq: u64, line: &str) -> TraceEvent {
    match serde_json::from_str::<serde_json::Value>(line) {
        Ok(raw) => {
            let get = |k: &str| raw.get(k).and_then(|v| v.as_str()).map(str::to_owned);
            TraceEvent {
                seq,
                mark: None,
                run: get("run"),
                turn: get("turn"),
                kind: get("kind"),
                raw,
                replayed: false,
            }
        }
        Err(e) => TraceEvent {
            seq,
            mark: Some(format!("line did not parse as JSON: {e}")),
            run: None,
            turn: None,
            kind: None,
            raw: serde_json::Value::String(line.to_owned()),
            replayed: false,
        },
    }
}
