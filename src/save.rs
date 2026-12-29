//! Reading and writing the settings file without ever losing it: a file that
//! cannot be read is left alone, and a write replaces it in one step.
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// How long after a failed write it is tried again.
const RETRY: Duration = Duration::from_secs(30);

pub enum Loaded {
    /// No file yet: a new player.
    New,
    Data(String),
    /// It is there but cannot be read, so it must not be written over.
    Broken(io::Error),
}

fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

/// Reads the file, keeping a `.bak` copy of one that is whole.
pub fn read(path: &Path) -> Loaded {
    match std::fs::read_to_string(path) {
        Ok(data) => {
            // One cut off or filled with NULs must not replace the good copy.
            if !data.trim().is_empty() && data.ends_with('\n') && !data.contains('\0') {
                // A missing backup only matters if the file is lost too.
                let _ = std::fs::copy(path, beside(path, ".bak"));
            }
            Loaded::Data(data)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Loaded::New,
        Err(e) => Loaded::Broken(e),
    }
}

/// Writes beside the file, then renames over it. On failure the old file stays.
pub fn write(path: &Path, data: &str) -> io::Result<()> {
    let tmp = beside(path, ".tmp");
    let done = std::fs::File::create(&tmp)
        .and_then(|mut f| io::Write::write_all(&mut f, data.as_bytes()).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&tmp, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

/// Writes snapshots of the whole file on a thread of its own, since syncing
/// phone storage would stall the game. A failed write is tried again later.
/// Dropping it writes what is left.
pub struct Writer {
    path: PathBuf,
    queue: Option<Sender<String>>,
    thread: Option<JoinHandle<()>>,
    /// The first failure, until the game thread takes it.
    failed: Arc<Mutex<Option<String>>>,
}

/// Writes, and tells the first failure since the last success. True if written.
fn attempt(path: &Path, data: &str, told: &mut bool, failed: &Mutex<Option<String>>) -> bool {
    let done = write(path, data);
    if let Err(error) = &done {
        if !*told {
            *failed.lock().unwrap_or_else(|e| e.into_inner()) = Some(error.to_string());
        }
    }
    *told = done.is_err();
    done.is_ok()
}

impl Writer {
    pub fn new(path: PathBuf) -> Self {
        Self::retrying(path, RETRY)
    }

    fn retrying(path: PathBuf, wait: Duration) -> Self {
        let (queue, snapshots) = channel::<String>();
        let failed = Arc::new(Mutex::new(None));
        let (to, report) = (path.clone(), failed.clone());
        let thread = std::thread::Builder::new().name("odin-save".into()).spawn(move || {
            let mut told = false;
            // The last snapshot, while it could not be written.
            let mut unwritten: Option<String> = None;
            loop {
                let next = match &unwritten {
                    None => snapshots.recv().map_err(|_| RecvTimeoutError::Disconnected),
                    Some(_) => snapshots.recv_timeout(wait),
                };
                let mut data = match next {
                    Ok(data) => data,
                    Err(RecvTimeoutError::Timeout) => unwritten.take().unwrap_or_default(),
                    Err(RecvTimeoutError::Disconnected) => break,
                };
                // Only the newest snapshot waiting is worth writing.
                while let Ok(newer) = snapshots.try_recv() {
                    data = newer;
                }
                unwritten = (!attempt(&to, &data, &mut told, &report)).then_some(data);
            }
            // Closing: one last try.
            if let Some(data) = unwritten {
                attempt(&to, &data, &mut told, &report);
            }
        });
        let thread = thread.ok();
        Self { path, queue: thread.is_some().then_some(queue), thread, failed }
    }

    pub fn send(&self, data: String) {
        let unsent = match &self.queue {
            Some(queue) => queue.send(data).err().map(|e| e.0),
            None => Some(data),
        };
        // No thread: write here rather than lose the settings.
        if let Some(data) = unsent {
            attempt(&self.path, &data, &mut false, &self.failed);
        }
    }

    pub fn failure(&self) -> Option<String> {
        self.failed.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.queue = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
pub fn test_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("odin-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_write_keeps_the_old_file() {
        let folder = test_folder("write");
        let path = folder.join("s.txt");
        write(&path, "old\n").unwrap();
        // The temporary file cannot be made.
        std::fs::create_dir(folder.join("s.txt.tmp")).unwrap();
        assert!(write(&path, "new").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old\n");
        assert!(matches!(read(&path), Loaded::Data(d) if d == "old\n"));
        assert_eq!(std::fs::read_to_string(folder.join("s.txt.bak")).unwrap(), "old\n");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn writer_ends_on_the_latest_and_tells_a_failure_once() {
        let folder = test_folder("writer");
        let path = folder.join("s.txt");
        let writer = Writer::new(path.clone());
        for i in 0..50 {
            writer.send(i.to_string());
        }
        drop(writer);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "49");
        std::fs::create_dir(folder.join("s.txt.tmp")).unwrap();
        let writer = Writer::new(path.clone());
        writer.send("new".into());
        let told = std::iter::repeat_with(|| writer.failure())
            .take(1000)
            .inspect(|_| std::thread::sleep(std::time::Duration::from_millis(1)))
            .find_map(|f| f);
        assert!(told.is_some());
        writer.send("newer".into());
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(writer.failure(), None);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "49");
        drop(writer);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_damaged_file_does_not_replace_the_backup() {
        let folder = test_folder("damaged");
        let path = folder.join("s.txt");
        std::fs::write(&path, "paul\ttrue\n").unwrap();
        read(&path);
        for damaged in ["paul\ttr", "paul\ttrue\n\0\0\n", ""] {
            std::fs::write(&path, damaged).unwrap();
            assert!(matches!(read(&path), Loaded::Data(d) if d == damaged));
            assert_eq!(std::fs::read_to_string(folder.join("s.txt.bak")).unwrap(), "paul\ttrue\n", "{damaged:?}");
        }
        let _ = std::fs::remove_dir_all(folder);
    }

    /// Waits a few seconds at most.
    fn until<T>(mut ready: impl FnMut() -> Option<T>) -> T {
        for _ in 0..5000 {
            if let Some(value) = ready() {
                return value;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("it never happened");
    }

    #[test]
    fn a_failed_write_is_tried_again_when_closing() {
        let folder = test_folder("closing");
        let path = folder.join("s.txt");
        std::fs::create_dir(folder.join("s.txt.tmp")).unwrap();
        let writer = Writer::new(path.clone());
        writer.send("kept".into());
        until(|| writer.failure());
        std::fs::remove_dir(folder.join("s.txt.tmp")).unwrap();
        drop(writer);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "kept");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_failed_write_is_tried_again_and_the_next_failure_is_told() {
        let folder = test_folder("retry");
        let path = folder.join("s.txt");
        let tmp = folder.join("s.txt.tmp");
        std::fs::create_dir(&tmp).unwrap();
        let writer = Writer::retrying(path.clone(), Duration::from_millis(5));
        writer.send("first".into());
        until(|| writer.failure());
        std::fs::remove_dir(&tmp).unwrap();
        until(|| std::fs::read_to_string(&path).ok().filter(|d| d == "first"));
        std::fs::create_dir(&tmp).unwrap();
        writer.send("second".into());
        until(|| writer.failure());
        drop(writer);
        let _ = std::fs::remove_dir_all(folder);
    }
}
