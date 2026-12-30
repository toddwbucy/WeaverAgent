//! **What the tests of the commands on the appliance stand on**: an output
//! that refuses, and the name of the test's own group.

use std::io::Write;

/// A standard output that refuses its writes or its flushes.
pub struct Refusing {
    pub at_flush: bool,
}

impl Write for Refusing {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.at_flush {
            Ok(buf.len())
        } else {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        if self.at_flush {
            Err(std::io::ErrorKind::StorageFull.into())
        } else {
            Ok(())
        }
    }
}

/// **The name of the test's own effective group**, which `request
/// --group` takes: the system's group database, read here alone.
pub fn own_group() -> String {
    // SAFETY: getegid takes nothing and cannot fail; an all-zero group
    // is valid for getgrgid_r to fill, with a buffer of its stated
    // length and a result pointer.
    unsafe {
        let mut group: libc::group = std::mem::zeroed();
        let mut buf = vec![0 as libc::c_char; 16 * 1024];
        let mut found: *mut libc::group = std::ptr::null_mut();
        let rc = libc::getgrgid_r(
            libc::getegid(),
            &mut group,
            buf.as_mut_ptr(),
            buf.len(),
            &mut found,
        );
        assert!(
            rc == 0 && !found.is_null(),
            "the test's own group has a name"
        );
        std::ffi::CStr::from_ptr(group.gr_name)
            .to_str()
            .unwrap()
            .to_owned()
    }
}
