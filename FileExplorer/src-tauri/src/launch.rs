//! Forward only an "open another window" notification, never a file path,
//! operation or document. Scope the rendezvous to this application's profile.
use std::{io, path::Path};

#[cfg(unix)]
mod platform {
    use super::*;
    use std::{
        ffi::CString,
        fs::{self, File},
        io::{Read, Write},
        os::unix::{
            ffi::OsStrExt,
            fs::{FileTypeExt, OpenOptionsExt},
        },
    };

    pub struct Inbox(File);

    impl Inbox {
        pub fn claim(dir: &Path) -> io::Result<Option<Self>> {
            fs::create_dir_all(dir)?;
            // Serialize discovery and opening the reader during simultaneous startup.
            let gate = File::options()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .mode(0o600)
                .open(dir.join("launch.lock"))?;
            gate.lock()?;
            let path = dir.join("launch.fifo");
            let name = CString::new(path.as_os_str().as_bytes())?;
            // SAFETY: name is NUL-terminated and valid throughout the call.
            if unsafe { libc::mkfifo(name.as_ptr(), 0o600) } != 0 {
                let e = io::Error::last_os_error();
                if e.kind() != io::ErrorKind::AlreadyExists
                    || !fs::symlink_metadata(&path)?.file_type().is_fifo()
                {
                    return Err(e);
                }
            }
            // A FIFO has no stale messages after all handles close. A
            // nonblocking writer can only connect while a reader is alive.
            match File::options()
                .write(true)
                .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
                .open(&path)
            {
                Ok(mut sender) => {
                    sender.write_all(b"+")?;
                    Ok(None)
                }
                Err(e) if e.raw_os_error() == Some(libc::ENXIO) => {
                    // Keep a writer on the primary's handle to avoid EOF when
                    // a secondary process exits between notifications.
                    let file = File::options()
                        .read(true)
                        .write(true)
                        .custom_flags(libc::O_NOFOLLOW)
                        .open(path)?;
                    Ok(Some(Self(file)))
                }
                Err(e) => Err(e),
            }
        }

        pub fn wait(&self) -> io::Result<()> {
            (&self.0).read_exact(&mut [0])
        }
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::{
        hash::{DefaultHasher, Hash, Hasher},
        os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
        ptr,
    };
    use windows_sys::Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS, WAIT_OBJECT_0},
        System::Threading::{CreateSemaphoreW, ReleaseSemaphore, WaitForSingleObject, INFINITE},
    };

    pub struct Inbox(OwnedHandle);

    impl Inbox {
        pub fn claim(dir: &Path) -> io::Result<Option<Self>> {
            let mut hash = DefaultHasher::new();
            dir.hash(&mut hash);
            let name: Vec<u16> = format!("Local\\OSLab-FileExplorer-{:016x}\0", hash.finish())
                .encode_utf16()
                .collect();
            // SAFETY: name is NUL-terminated and alive for this call. The handle
            // uses the current user's default security and is not inherited.
            let raw = unsafe { CreateSemaphoreW(ptr::null(), 0, i32::MAX, name.as_ptr()) };
            if raw.is_null() {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: check the creating call's last error before any other
            // OS call. Transfer ownership of this non-null handle exactly once.
            let existing = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
            let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
            if !existing {
                return Ok(Some(Self(handle)));
            }
            // Count each launch independently, even during the first startup.
            // SAFETY: handle stays open for the call, previous count is optional.
            if unsafe { ReleaseSemaphore(handle.as_raw_handle(), 1, ptr::null_mut()) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(None)
        }

        pub fn wait(&self) -> io::Result<()> {
            // SAFETY: self owns the handle throughout the wait.
            if unsafe { WaitForSingleObject(self.0.as_raw_handle(), INFINITE) } == WAIT_OBJECT_0 {
                Ok(())
            } else {
                Err(io::Error::last_os_error())
            }
        }
    }
}

pub use platform::Inbox;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn launch_requests_queue_and_a_restart_can_claim_the_profile() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        let dir = std::env::temp_dir().join(format!(
            "os-lab-launch-{}-{}",
            std::process::id(),
            now.as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let inbox = Inbox::claim(&dir).unwrap().unwrap();
        assert!(Inbox::claim(&dir).unwrap().is_none());
        assert!(Inbox::claim(&dir).unwrap().is_none());
        inbox.wait().unwrap();
        inbox.wait().unwrap();
        drop(inbox);
        assert!(Inbox::claim(&dir).unwrap().is_some());
        fs::remove_dir_all(dir).unwrap();
    }
}
