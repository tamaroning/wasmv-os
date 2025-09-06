use std::os::fd::AsRawFd;

use chrono::Utc;
use nix::fcntl::OFlag;

/// File kinds in POSIX systems. (st_mode)
/// This can be used to determine if the file is seekable.
/// https://pubs.opengroup.org/onlinepubs/009695399/functions/lseek.html
#[derive(Debug)]
pub enum FileType {
    /// Regular file.
    Regular(std::fs::File),
    /// Directory.
    Directory(nix::dir::Dir),
    /// Symbolic link.
    Symlink(/* TODO: */),
    /// Character device.
    CharDevice(CharDevice),
    /// Block device.
    BlockDevice(/* TODO: */),
    /// FIFO.
    Fifo(/* TODO: */),
    /// Socket.
    Socket(/* TODO: */),
}

impl FileType {
    pub fn is_dir(&self) -> bool {
        matches!(self, FileType::Directory(_))
    }

    pub fn as_raw_fd(&self) -> i32 {
        match self {
            FileType::Regular(f) => f.as_raw_fd(),
            FileType::Directory(d) => d.as_raw_fd(),
            FileType::CharDevice(c) => match c {
                CharDevice::Stdin => std::io::stdin().as_raw_fd(),
                CharDevice::Stdout => std::io::stdout().as_raw_fd(),
                CharDevice::Stderr => std::io::stderr().as_raw_fd(),
            },
            _ => todo!(),
        }
    }
}

#[derive(Debug)]
pub enum CharDevice {
    Stdin,
    Stdout,
    Stderr,
}

/// File size or length of a region within a file.
/// https://github.com/WebAssembly/wasi-filesystem/blob/main/imports.md#filesize
pub type FileSize = u64;

bitflags::bitflags! {
    /// Open flags used by open-at.
    /// https://github.com/WebAssembly/wasi-filesystem/blob/main/imports.md#open_flags
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
    pub struct OpenFlags: u32 {
        /// Create file if it does not exist, similar to `O_CREAT` in POSIX.
        const CREATE = 0b00000001;
        /// Fail if not a directory, similar to `O_DIRECTORY` in POSIX.
        const DIRECTIORY = 0b00000010;
        /// Fail if file already exists, similar to `O_EXCL` in POSIX.
        const EXCLUSIVE = 0b00000100;
        /// Truncate file to size 0, similar to `O_TRUNC` in POSIX.
        const TRUNCATE = 0b00001000;
    }

    /// Descriptor flags.
    /// Note: This was called fdflags in earlier versions of WASI.
    /// https://github.com/WebAssembly/wasi-filesystem/blob/main/imports.md#flags-descriptor-flags
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
    pub struct DescriptorFlags: u32 {
        const READABLE = 0b00000001;
        const WRITABLE= 0b00000010;
        const FILE_INTEGRITY_SYNC = 0b00000100;
        const DATA_INTRGRITY_SYNC = 0b00001000;
        const REQUESTED_WRITE_SYNC = 0b00010000;
        const MUTATE_DIRECTORY = 0b00100000;

        /// Extra flag to support legacy WASIp1 sockets.
        const NONBLOCK = 0b01000000;
    }

    /// Path flags.
    /// https://github.com/WebAssembly/wasi-filesystem/blob/main/imports.md#flags-path-flags
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
    pub struct PathFlags: u32 {
        const SYMLINK_FOLLOW = 0b00000001;
    }

    /// Lookup flags.
    /// This is only used in WASI preview1.
    #[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Lookupflags: u32 {
        const SYMLINK_FOLLOW = 0b00000001;
    }
}

#[derive(Debug, Clone)]
pub struct DescriptorStat {
    /// File type.
    pub(crate) ty: DescriptorType,
    /// Number of hard links to the file.
    pub(crate) link_count: u64,
    /// For regular files, the file size in bytes. For symbolic links, the length in bytes of the pathname contained in the symbolic link.
    pub(crate) size: FileSize,
    /// Last data access timestamp.
    pub(crate) data_access_timestamp: Option<chrono::DateTime<Utc>>,
    /// Last data modification timestamp.
    pub(crate) data_modification_timestamp: Option<chrono::DateTime<Utc>>,
    /// Last file status-change timestamp.
    pub(crate) status_change_timestamp: Option<chrono::DateTime<Utc>>,
}

impl From<&DescriptorFlags> for OFlag {
    fn from(flags: &DescriptorFlags) -> Self {
        let mut o = OFlag::empty();

        // read and write
        if flags.contains(DescriptorFlags::WRITABLE) && flags.contains(DescriptorFlags::READABLE) {
            o.insert(OFlag::O_RDWR);
        } else if flags.contains(DescriptorFlags::WRITABLE) {
            o.insert(OFlag::O_WRONLY);
        } else if flags.contains(DescriptorFlags::READABLE) {
            o.insert(OFlag::O_RDONLY);
        }
        // FILE_INTEGRITY_SYNC
        if flags.contains(DescriptorFlags::FILE_INTEGRITY_SYNC) {
            o.insert(OFlag::O_SYNC);
        }
        // DATA_INTRGRITY_SYNC
        if flags.contains(DescriptorFlags::DATA_INTRGRITY_SYNC) {
            o.insert(OFlag::O_DSYNC);
        }
        // REQUESTED_WRITE_SYNC
        if flags.contains(DescriptorFlags::REQUESTED_WRITE_SYNC) {
            todo!();
        }
        // MUTATE_DIRECTORY
        if flags.contains(DescriptorFlags::MUTATE_DIRECTORY) {
            o.insert(OFlag::O_DIRECTORY);
        }
        o
    }
}

/// Descriptor type
/// https://github.com/WebAssembly/wasi-filesystem/blob/main/imports.md#descriptor_type
/// Corresponds to descriptor-type.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum DescriptorType {
    Unknown,
    BlockDevice,
    CharacterDevice,
    Directory,
    Fifo,
    SymbolicLink,
    RegularFile,
    Socket,
}

impl From<&FileType> for DescriptorType {
    fn from(kind: &FileType) -> DescriptorType {
        match kind {
            FileType::Regular(_) => DescriptorType::RegularFile,
            FileType::Directory(_) => DescriptorType::Directory,
            FileType::CharDevice(_) => DescriptorType::CharacterDevice,
            FileType::Symlink() => DescriptorType::SymbolicLink,
            FileType::BlockDevice() => DescriptorType::BlockDevice,
            FileType::Fifo() => DescriptorType::Fifo,
            FileType::Socket() => DescriptorType::Socket,
        }
    }
}

impl From<nix::dir::Type> for DescriptorType {
    fn from(kind: nix::dir::Type) -> DescriptorType {
        match kind {
            nix::dir::Type::Directory => DescriptorType::Directory,
            nix::dir::Type::BlockDevice => DescriptorType::BlockDevice,
            nix::dir::Type::CharacterDevice => DescriptorType::CharacterDevice,
            nix::dir::Type::Fifo => DescriptorType::Fifo,
            nix::dir::Type::Socket => DescriptorType::Socket,
            nix::dir::Type::Symlink => DescriptorType::SymbolicLink,
            nix::dir::Type::File => DescriptorType::RegularFile,
        }
    }
}

impl Into<OFlag> for OpenFlags {
    fn into(self) -> OFlag {
        let mut flags = OFlag::empty();
        if self.contains(OpenFlags::CREATE) {
            flags.insert(OFlag::O_CREAT);
        }
        if self.contains(OpenFlags::DIRECTIORY) {
            flags.insert(OFlag::O_DIRECTORY);
        }
        if self.contains(OpenFlags::EXCLUSIVE) {
            flags.insert(OFlag::O_EXCL);
        }
        if self.contains(OpenFlags::TRUNCATE) {
            flags.insert(OFlag::O_TRUNC);
        }
        flags
    }
}

/// A directory entry.
/// https://github.com/WebAssembly/wasi-cli/blob/main/imports.md#record-directory-entry
#[derive(Debug, Clone)]
pub struct DirectoryEntry {
    pub(crate) name: String,
    pub(crate) ty: DescriptorType,
    pub(crate) ino: u64,
}

#[derive(Debug)]
pub struct FileStat {
    pub(crate) dev: u64,
    pub(crate) ino: u64,
    pub(crate) ty: FileType,
    pub(crate) nlink: u64,
    pub(crate) size: u64,
    /// Last access time.
    pub(crate) atim: chrono::DateTime<Utc>,
    /// Last modification time.
    pub(crate) mtim: chrono::DateTime<Utc>,
    /// Last status change time.
    pub(crate) ctim: chrono::DateTime<Utc>,
}
