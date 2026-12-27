//! Reading and writing the settings file without ever losing it: a file that
//! cannot be read is left alone, and a write replaces it in one step.
use std::io;
use std::path::{Path, PathBuf};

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
}
