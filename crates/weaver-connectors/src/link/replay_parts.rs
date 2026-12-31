//! **A replay's stream collected by admin-con** (`weaver-link-Spec` section
//! 5): from the ask to its last part, in memory alone. Collecting holds
//! nothing of the agent: no run stands and no slot is taken. One stream is
//! held at most, by the one permit an ask carries from its first frame until
//! its run ends, whichever connection it came on.

use crate::link::frames::{Principal, WireBytes};
use crate::link::replay::{Named, Waits, decode_part};
use sha2::{Digest as _, Sha256};
use tokio::sync::OwnedSemaphorePermit;
use tokio::time::Instant;

/// The stream of one replay's ask, as far as its parts have come.
pub struct Collecting {
    pub id: u64,
    pub principal: Principal,
    named: Named,
    held: Vec<u8>,
    digest: Sha256,
    /// The parts held.
    n: u64,
    /// When the next part is late, and when any is.
    part_by: Instant,
    parts_by: Instant,
    waits: Waits,
    one: OwnedSemaphorePermit,
}

/// A stream whose parts are all in and are the ask's own.
pub struct Collected {
    pub id: u64,
    pub principal: Principal,
    pub parts: u64,
    pub replay: Held,
}

/// What a replay's ask carries while it waits and runs.
pub struct Held {
    pub named: Named,
    pub bytes: Vec<u8>,
    /// Freed when the run has ended, and with the ask where it never ran.
    pub one: OwnedSemaphorePermit,
}

/// What a part made of a stream.
pub enum Taken {
    /// More are due, and this many are held.
    More(Collecting, u64),
    Whole(Collected),
}

impl Collecting {
    /// Begin with an ask that judged, which `one` lets stand alone. The wait
    /// for the first part begins here.
    pub fn begin(
        id: u64,
        principal: Principal,
        named: Named,
        waits: Waits,
        one: OwnedSemaphorePermit,
    ) -> Self {
        let now = Instant::now();
        Self {
            id,
            principal,
            named,
            held: Vec::new(),
            digest: Sha256::new(),
            n: 0,
            part_by: now + waits.part,
            parts_by: now + waits.parts,
            waits,
            one,
        }
    }

    /// The ask that the stream comes with.
    pub fn line(&self) -> crate::link::replay::Line {
        self.named.line
    }

    /// When the wait for the next part ends.
    pub fn by(&self) -> Instant {
        self.part_by.min(self.parts_by)
    }

    /// The part that did not come in its time, said.
    pub fn late(&self) -> String {
        format!("part {} did not come in its time", self.n + 1)
    }

    /// **The next part taken**, and with the last the whole judged: its number,
    /// its size, and the digest of all. Its own words where it is refused, and
    /// what was held is dropped with it.
    pub fn take(mut self, n: u64, bytes: &WireBytes) -> Result<Taken, String> {
        let due = self.n + 1;
        if n != due {
            return Err(format!("part {n} came where part {due} is due"));
        }
        let part = decode_part(bytes, self.named.part_len(n))
            .map_err(|why| format!("part {n} is refused: {why}"))?;
        self.digest.update(&part);
        self.held.extend_from_slice(&part);
        self.n = n;
        if n < self.named.parts() {
            self.part_by = Instant::now() + self.waits.part;
            return Ok(Taken::More(self, n));
        }
        if format!("{:x}", self.digest.finalize()) != self.named.sha256 {
            return Err("the stream is not of the digest its ask names".to_owned());
        }
        Ok(Taken::Whole(Collected {
            id: self.id,
            principal: self.principal,
            parts: n,
            replay: Held {
                named: self.named,
                bytes: self.held,
                one: self.one,
            },
        }))
    }
}
