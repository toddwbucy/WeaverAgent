//! **A forked child changes its domain without the allocator**
//! (`weaver_types::domain::Change::take`): between a fork and an exec the
//! allocator's lock may be held by a thread that the child does not have. A
//! program of its own, since the count is of the whole process.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

thread_local! {
    static ASKED: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: every call is the system allocator's own, counted.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ASKED.try_with(|asked| asked.set(asked.get() + 1));
        // SAFETY: the caller's.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        // SAFETY: the caller's.
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Removes the folder where the test fails before it does so itself.
struct Removed(std::path::PathBuf);

impl Drop for Removed {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The change is taken and refused with no allocation: written whole to a
/// file standing for the kernel's, and to one that is not there. Perturbation:
/// build the name in `take`.
#[test]
fn a_change_is_taken_and_refused_with_no_allocation() {
    let folder = std::env::temp_dir().join(format!("weaver-domain-change-{}", std::process::id()));
    let _removed = Removed(folder.clone());
    std::fs::create_dir_all(&folder).unwrap();
    let own = folder.join("current");
    std::fs::write(&own, "u:r:weaver_gate_t:s0").unwrap();
    let change = weaver_types::domain::change_in(&folder, weaver_types::domain::Domain::Shell)
        .expect("a domain of ours");
    let counted = |step: &dyn Fn() -> std::io::Result<()>| {
        let before = ASKED.get();
        let ended = step().map_err(|error| error.raw_os_error());
        (ended, ASKED.get() - before)
    };
    assert_eq!(counted(&|| change.take()), (Ok(()), 0));
    let written = std::fs::read_to_string(&own).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(written, "u:r:weaver_shell_t:s0");
    assert_eq!(counted(&|| change.take()), (Err(Some(2)), 0));
    // The count counts.
    let one = || {
        drop(std::hint::black_box(Box::new(1)));
        Ok(())
    };
    assert_eq!(counted(&one).1, 1);
}
