//! Reading and writing the settings file without ever losing it: a file that
//! cannot be read is left alone, and a write replaces it in one step.
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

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

/// Reads the file, keeping a `.bak` copy of one that reads well.
pub fn read(path: &Path) -> Loaded {
    match std::fs::read_to_string(path) {
        Ok(data) => {
            if !data.trim().is_empty() {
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
/// phone storage would stall the game. Dropping it writes what is left.
pub struct Writer {
    path: PathBuf,
    queue: Option<Sender<String>>,
    thread: Option<JoinHandle<()>>,
    /// The first failure, until the game thread takes it.
    failed: Arc<Mutex<Option<String>>>,
}

/// Keeps the first failure only, so it is told once.
fn attempt(path: &Path, data: &str, told: &mut bool, failed: &Mutex<Option<String>>) {
    if let Err(error) = write(path, data) {
        if !std::mem::replace(told, true) {
            *failed.lock().unwrap_or_else(|e| e.into_inner()) = Some(error.to_string());
        }
    }
}

impl Writer {
    pub fn new(path: PathBuf) -> Self {
        let (queue, snapshots) = channel::<String>();
        let failed = Arc::new(Mutex::new(None));
        let (to, report) = (path.clone(), failed.clone());
        let thread = std::thread::Builder::new().name("odin-save".into()).spawn(move || {
            let mut told = false;
            while let Ok(mut data) = snapshots.recv() {
                // Only the newest snapshot waiting is worth writing.
                while let Ok(newer) = snapshots.try_recv() {
                    data = newer;
                }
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
        write(&path, "old").unwrap();
        // The temporary file cannot be made.
        std::fs::create_dir(folder.join("s.txt.tmp")).unwrap();
        assert!(write(&path, "new").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
        assert!(matches!(read(&path), Loaded::Data(d) if d == "old"));
        assert_eq!(std::fs::read_to_string(folder.join("s.txt.bak")).unwrap(), "old");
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
}

