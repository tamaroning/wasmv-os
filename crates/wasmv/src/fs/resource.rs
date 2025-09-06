use std::{
    collections::HashMap,
    os::fd::AsRawFd as _,
    sync::{Arc, Mutex},
};

use nix::dir::Dir;

use super::{
    fd::{FdId, OpenFd},
    file::DirectoryEntry,
    server::{FsErrorCode, FsResult},
};

pub struct Resource {
    readdir_streams: HashMap<FdId, ReadDirStream>,
}

impl Resource {
    pub fn new() -> Self {
        Resource {
            readdir_streams: HashMap::new(),
        }
    }

    pub async fn read_directory(&mut self, fd: FdId) -> FsResult<ReadDirStream> {
        // Check if the fdid is opened.
        let open_fd = OpenFd::lookup(fd).await.ok_or(FsErrorCode::BadDiscriptor)?;

        // If the corresponding ReadDirStream already exists, return it.
        if let Some(s) = self.readdir_streams.get(&fd) {
            return Ok(s.clone());
        }

        // Create a new ReadDirStream.
        let control_fd = &open_fd.get().control_fd;
        if !control_fd.is_dir() {
            return Err(FsErrorCode::BadDiscriptor);
        }
        let dir_raw_fd = control_fd.as_raw_fd();
        let mut dir = Dir::from_fd(dir_raw_fd).unwrap();
        let stream = ReadDirStream::new(&mut dir)?;
        let ret = stream.clone();
        self.readdir_streams.insert(fd, stream);

        std::mem::forget(dir);

        Ok(ret)
    }
}

#[derive(Debug, Clone)]
pub struct ReadDirStream {
    inner: Arc<Mutex<ReadDirStreamInner>>,
}

impl ReadDirStream {
    pub fn new(dir: &mut Dir) -> FsResult<Self> {
        let inner = ReadDirStreamInner::new(dir)?;
        Ok(ReadDirStream {
            inner: Arc::new(Mutex::new(inner)),
        })
    }
}

impl Iterator for ReadDirStream {
    type Item = DirectoryEntry;

    fn next(&mut self) -> Option<Self::Item> {
        let mut inner = self.inner.lock().unwrap();
        inner.next()
    }
}

#[derive(Debug)]
struct ReadDirStreamInner {
    pos: usize,
    entries: Vec<DirectoryEntry>,
}

impl ReadDirStreamInner {
    pub fn new(dir: &mut Dir) -> FsResult<Self> {
        let mut entries = dir
            .iter()
            .map(|entry| {
                entry.map(|e| DirectoryEntry {
                    name: e.file_name().to_str().unwrap().to_owned(),
                    ty: e.file_type().unwrap().into(),
                    ino: e.ino(),
                })
            })
            .collect::<Result<Vec<_>, _>>()?;

        // ., .., othersの順にする
        entries.sort_by(|a, b| {
            if a.name == "." {
                std::cmp::Ordering::Less
            } else if b.name == "." {
                std::cmp::Ordering::Greater
            } else if a.name == ".." {
                std::cmp::Ordering::Less
            } else if b.name == ".." {
                std::cmp::Ordering::Greater
            } else {
                a.name.cmp(&b.name)
            }
        });

        Ok(ReadDirStreamInner { pos: 0, entries })
    }
}

// FIXME: IntoIterator
impl Iterator for ReadDirStreamInner {
    type Item = DirectoryEntry;

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos < self.entries.len() {
            let entry = self.entries[self.pos].clone();
            self.pos += 1;
            Some(entry)
        } else {
            None
        }
    }
}
