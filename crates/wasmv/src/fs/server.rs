use std::path::{Path, PathBuf};
use std::{os::fd::FromRawFd, sync::Arc};

use crate::fs::fd::GuestFd;

use super::fd::{ControlFd, FdId, OpenFd};
use super::file::DescriptorType;
use super::resource::{ReadDirStream, Resource};
use super::{
    file::{DescriptorFlags, DescriptorStat, FileSize, OpenFlags, PathFlags},
    node::Node,
    rootfs,
};
use libc::{S_IFBLK, S_IFCHR, S_IFDIR, S_IFIFO, S_IFLNK, S_IFMT, S_IFREG, S_IFSOCK};
use nix::dir::Dir;
use nix::fcntl::OFlag;
use nix::sys::stat::Mode;
use std::os::fd::AsRawFd;
use tokio::sync::Mutex;
use tracing::Level;

pub type FsResult<T> = Result<T, FsErrorCode>;

pub type StreamResult<T> = Result<T, StreamError>;

/// Error in Wasi filesystem
/// https://github.com/WebAssembly/wasi-filesystem/blob/main/imports.md#enum-cases-1
#[derive(Debug)]
pub enum FsErrorCode {
    /// Permission denied, similar to `EACCES` in POSIX.
    Access,
    /// Resource unavailable, or operation would block, similar to `EAGAIN` and `EWOULDBLOCK` in POSIX.
    WouldBlock,
    /// Connection already in progress, similar to `EALREADY` in POSIX.
    Already,
    /// Bad descriptor, similar to `EBADF` in POSIX.
    BadDiscriptor,
    /// Not a directory, similar to `ENOTDIR` in POSIX.
    Notdir,
    /// File exists, similar to `EEXIST` in POSIX.
    FileExists,
    /// File too large, similar to `EFBIG` in POSIX.
    FileTooLarge,
    /// Illegal byte sequence, similar to `EILSEQ` in POSIX.
    IllegalByteSequence,
    /// Operation in progress, similar to `EINPROGRESS` in POSIX.
    InProgress,
    /// Interrupted function, similar to `EINTR` in POSIX.
    Interrupted,
    /// Invalid argument, similar to `EINVAL` in POSIX.
    InvalidArgument,
    /// I/O error, similar to `EIO` in POSIX.
    Io,
    /// Is a directory, similar to `EISDIR` in POSIX.
    IsDirectory,
    /// Too many levels of symbolic links, similar to `ELOOP` in POSIX.
    Loop,
    /// Too many links, similar to `EMLINK` in POSIX.
    TooManyLinks,
    /// Message too large, similar to `EMSGSIZE` in POSIX.
    MessageTooLarge,
    /// Filename too long, similar to `ENAMETOOLONG` in POSIX.
    Nametoolong,
    /// No such device, similar to `ENODEV` in POSIX.
    NoDevice,
    /// No such file or directory, similar to `ENOENT` in POSIX.
    NoEntry,
    /// No locks available, similar to `ENOLCK` in POSIX.
    NoLock,
    /// Not enough space, similar to `ENOMEM` in POSIX.
    NoSpace,
    /// No space left on device, similar to `ENOSPC` in POSIX.
    NoSpaceLeftOnDevice,
    /// Not a directory or a symbolic link to a directory, similar to `ENOTDIR` in POSIX.
    NotDirectory,
    /// Directory not empty, similar to `ENOTEMPTY` in POSIX.
    NotEmpty,
    /// State not recoverable, similar to `ENOTRECOVERABLE` in POSIX.
    NotRecoverable,
    /// Not supported, similar to `ENOTSUP` and `ENOSYS` in POSIX.
    Unsupported,
    /// No tty, similar to `ENOTTY` in POSIX.
    NoTty,
    /// No such device or address, similar to `ENXIO` in POSIX.
    NoSuchDeviceOrAddress,
    /// Value too large to be stored in data type, similar to `EOVERFLOW` in POSIX.
    Overflow,
    /// Operation not permitted, similar to `EPERM` in POSIX.
    NotPermitted,
    /// Broken pipe, similar to `EPIPE` in POSIX.
    Pipe,
    /// Read-only file system, similar to `EROFS` in POSIX.
    ReadOnlyFileSystem,
    /// Invalid seek, similar to `ESPIPE` in POSIX.
    InvalidSeek,
    /// Text file busy, similar to `ETXTBSY` in POSIX.
    TextFileBusy,
    /// Cross-device link, similar to `EXDEV` in POSIX.
    CrossDeviceLink,
}

/// Error in Wasi io
#[derive(Debug)]
pub enum StreamError {
    Unknown,
}

/// In-memory filesystem.
pub struct Server {
    /// Pre-opened file descriptors.
    preopens: Vec<OpenFd>,
    resource: Resource,

    // Use Arc and Mutex to make Server Send and Sync.
    rootfs: Option<Arc<Mutex<Dir>>>,
}

// check Server implements Send
const fn assert_send_sync<T: Send + Sync>() {}
const _: () = assert_send_sync::<Server>();

impl Default for Server {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server").finish()
    }
}

const USE_TMPFS: bool = false;

impl Server {
    pub fn new() -> Self {
        Self {
            preopens: vec![],
            resource: Resource::new(),
            rootfs: None,
        }
    }

    pub async fn preopen_dir(&mut self) {
        let mut rootfs = if USE_TMPFS {
            tracing::info!("Creating and using tmpfs as rootfs");
            rootfs::mount_rootfs().unwrap();
            rootfs::open_rootfs().unwrap()
        } else {
            // Use the current directory as the rootfs.
            tracing::info!("Using current directory as rootfs");
            Dir::open(".", OFlag::O_RDONLY, Mode::S_IRUSR | Mode::S_IWUSR).unwrap()
        };

        // TODO: remove this
        let ents = rootfs
            .iter()
            .map(|e| e.unwrap().file_name().to_owned())
            .collect::<Vec<_>>();
        tracing::info!("Rootfs entries: {:?}", ents);

        // Create a ControlFd and Node for the rootfs.
        let root_node = Arc::new(Mutex::new(Node::new(vec![], None, "")));
        let root_control_fd = ControlFd::create(
            DescriptorType::Directory,
            Some(Arc::clone(&root_node)),
            rootfs.as_raw_fd(),
        )
        .await;
        root_node
            .lock()
            .await
            .control_fds
            .push(root_control_fd.clone());

        let root_fd = FdId::new_min().await;
        // fd=3 is assigned to the rootfs.
        assert_eq!(root_fd, FdId::from_guest_fd(3));
        let preopens = vec![
            root_control_fd
                .open_and_pin(root_fd, rootfs.as_raw_fd())
                .await,
        ];

        self.preopens = preopens;
        self.rootfs = Some(Arc::new(Mutex::new(rootfs)));
    }

    pub async fn inherit_tty(&mut self) {
        tracing::info!("Intializing tty");
        // preopend socketはどこでfdに紐づけるんだろう
        // https://github.com/mewz-project/mewz/blob/10dac2bab10d92cf954b646d9b250c141c160681/src/stream.zig#L14-L21

        let stdin = ControlFd::create(DescriptorType::CharacterDevice, None, 0).await;
        let _ = stdin.open_and_pin(FdId::from_host_fd(0), 0).await;

        let stdout = ControlFd::create(DescriptorType::CharacterDevice, None, 1).await;
        let _ = stdout.open_and_pin(FdId::from_host_fd(1), 1).await;

        let stderr = ControlFd::create(DescriptorType::CharacterDevice, None, 2).await;
        let _ = stderr.open_and_pin(FdId::from_host_fd(2), 2).await;
    }

    /// Walk a specified path starting from a specified directory.
    /// Travarsal terminates if an intermediate path does not exist or is a symlink.
    // https://github.com/google/gvisor/blob/86abc85f37d555409273b38ca67dd47afe093857/pkg/lisafs/message.go#L87
    #[tracing::instrument]
    pub async fn walk(
        &mut self,
        path: &str,
        base_dir: &ControlFd,
        path_flags: &PathFlags,
    ) -> WalkResult<Arc<Mutex<Node>>> {
        let base_node = base_dir
            .get()
            .node
            .as_ref()
            .ok_or(WalkError::ComponentDoesNotExist)?;

        let mut current_node = Arc::clone(base_node);

        for segment in Path::new(path) {
            if segment == "." {
                continue;
            }

            let node_ref = Arc::clone(&current_node);
            let mut node = node_ref.lock().await;

            let next_node = if let Some(child) = node.children.get(segment) {
                // The path component has been visited before.
                Arc::clone(child)
            } else {
                // The path component has not been visited.
                let fd = &node.control_fds[0];

                if !fd.is_dir() {
                    tracing::debug!("Component is not a directory");
                    return Err(WalkError::ComponentDoesNotExist);
                }

                // TODO: should remove unwrap
                let child_raw_fd = nix::fcntl::openat(
                    Some(fd.as_raw_fd()),
                    segment,
                    OFlag::O_RDONLY,
                    Mode::S_IRUSR | Mode::S_IWUSR,
                )
                .unwrap();

                // Create a new ControlFd and Node
                let ftype = match get_filetype(child_raw_fd) {
                    S_IFDIR => DescriptorType::Directory,
                    S_IFLNK => {
                        tracing::debug!("Component is a symlink");
                        return Err(WalkError::ComponentIsSymLink);
                    }
                    S_IFREG => DescriptorType::RegularFile,
                    S_IFSOCK => DescriptorType::Socket,
                    S_IFIFO => DescriptorType::Fifo,
                    S_IFCHR => DescriptorType::CharacterDevice,
                    S_IFBLK => DescriptorType::BlockDevice,
                    _ => panic!("Unknown file type"),
                };

                let child_node = Arc::new(Mutex::new(Node::new(
                    vec![],
                    Some(Arc::clone(&node_ref)),
                    segment.to_str().unwrap(),
                )));
                let child_fd = ControlFd::create(ftype, None, child_raw_fd).await;
                child_node.lock().await.control_fds.push(child_fd);
                node.children
                    .insert(segment.to_os_string(), Arc::clone(&child_node));

                child_node
            };
            current_node = next_node;
        }
        Ok(current_node)
    }

    /// Analogous to fcntl(2) and fstat(2).
    /// Corresponds to [method]descriptor.stat
    /// Corresponds to preview1 fd_fdstat_get
    #[tracing::instrument]
    pub async fn fdstat(&mut self, fd: FdId) -> FsResult<DescriptorStat> {
        let guest_fd = GuestFd::lookup(fd)
            .await
            .ok_or(FsErrorCode::BadDiscriptor)?;
        guest_fd.stat().await
    }

    /// OpenAt is analogous to openat(2). It does not perform any walk. It merely
    /// duplicates the control FD with the open flags passed.
    /// Corresponds to [method]descriptor.open-at
    #[tracing::instrument]
    pub async fn openat(
        &mut self,
        fd: &ControlFd,
        open_flags: OpenFlags,
        flags: DescriptorFlags,
    ) -> FsResult<OpenFd> {
        tracing::debug!("openat: {:?}", fd);
        let oflag = OFlag::from(&flags);
        let open_fd = fd.open(oflag).await;
        // https://github.com/google/gvisor/blob/156f457e28d230b7f32db3750d830b86dbeeaf4b/runsc/fsgofer/lisafs.go#L510
        Ok(open_fd)
    }

    /// OpenCreateAt is analogous to openat(2) with O_CREAT|O_EXCL added to flags.
    /// It also returns the newly created file inode.
    /// Corresponds to [method]descriptor.open-at with open-flags:create|execlusive
    #[tracing::instrument]
    pub async fn opencreateat(
        &mut self,
        dir: Arc<Mutex<Node>>,
        name: &str,
        open_flags: OpenFlags,
        flags: DescriptorFlags,
    ) -> FsResult<OpenFd> {
        tracing::debug!("opencreateat: {:?}", dir.lock().await.get_path().await);

        let dir_raw_fd = dir.lock().await.control_fds[0].as_raw_fd();

        // ControlFD用のraw_fdを作成する

        // 新規作成するためO_CREATを指定。
        // 本来は、メタデータのみのアクセスを許可するO_PATHが望ましいが、macOSでは使えないので、
        // ワークアラウンドとしてO_WRONLYを指定している。
        // TODO: linuxではO_PATHを使用する。
        let mut oflag = OFlag::O_WRONLY | OFlag::O_CREAT;
        if open_flags.contains(OpenFlags::EXCLUSIVE) {
            oflag |= OFlag::O_EXCL;
        }
        if open_flags.contains(OpenFlags::TRUNCATE) {
            oflag |= OFlag::O_TRUNC;
        }
        if open_flags.contains(OpenFlags::DIRECTIORY) {
            oflag |= OFlag::O_DIRECTORY;
        }

        let control_rawfd =
            nix::fcntl::openat(Some(dir_raw_fd), name, oflag, Mode::S_IRUSR | Mode::S_IWUSR)?;

        let cfd = ControlFd::create(DescriptorType::RegularFile, Some(dir), control_rawfd).await;
        let oflag = OFlag::from(&flags);
        let open_fd = cfd.open(oflag).await;

        Ok(open_fd)
    }

    #[tracing::instrument(ret(level = Level::DEBUG))]
    pub async fn close(&mut self, fd: FdId) -> FsResult<()> {
        let guest_fd = GuestFd::lookup(fd)
            .await
            .ok_or(FsErrorCode::BadDiscriptor)?;
        guest_fd.close().await;
        Ok(())
    }

    /// Analogous to pwrite(2)
    /// Corresponds to [method]descriptor.write
    #[tracing::instrument(ret(level = Level::DEBUG))]
    pub async fn pwrite(&mut self, fd: FdId, buf: &[u8], offset: FileSize) -> FsResult<usize> {
        let guest_fd = GuestFd::lookup(fd)
            .await
            .ok_or(FsErrorCode::BadDiscriptor)?;
        if !guest_fd.writable() {
            return Err(FsErrorCode::Access);
        }
        if !guest_fd.seekable() {
            return Err(FsErrorCode::InvalidSeek);
        }
        // FIXME: cast u64 to i64 may cause panic?
        let size = guest_fd.pwrite(buf, offset as i64).await?;
        Ok(size)
    }

    /// Analogous to write(2)
    /// This is slightly differs from stream_write in that this returns FsResult.
    /// Corresponds to preview1 fd_write.
    //#[tracing::instrument(ret(level = Level::DEBUG))]
    pub async fn write(&mut self, fd: FdId, buf: &[u8]) -> FsResult<usize> {
        let guest_fd = GuestFd::lookup(fd)
            .await
            .ok_or(FsErrorCode::BadDiscriptor)?;
        if !guest_fd.writable() {
            return Err(FsErrorCode::Access);
        }
        let size = guest_fd.write(buf).await?;
        Ok(size)
    }

    /// Analogous to write(2)
    /// Corresponds to [method]output-stream.write
    //#[tracing::instrument(ret(level = Level::DEBUG))]
    pub async fn stream_write(&mut self, _: FdId, _: &[u8]) -> StreamResult<()> {
        /*
        let mut f = self.get_raw_file(fd).unwrap();
        let _ = f.write(buf).await.unwrap();
        std::mem::forget(f);
        Ok(())
        */
        todo!()
    }

    #[tracing::instrument(ret(level = Level::DEBUG))]
    pub async fn pread(&mut self, fd: FdId, length: FileSize, offset: FileSize) -> FsResult<()> {
        let guest_fd = GuestFd::lookup(fd)
            .await
            .ok_or(FsErrorCode::BadDiscriptor)?;
        if !guest_fd.readable() {
            return Err(FsErrorCode::Access);
        }
        if !guest_fd.seekable() {
            return Err(FsErrorCode::InvalidSeek);
        }
        todo!()
    }

    /// Analogous to mkdirat(2) but without mode
    /// Corresponds to [method]descriptor.create-directory-at
    #[tracing::instrument(ret(level = Level::DEBUG))]
    pub fn mkdirat(&mut self, dirfd: FdId, name: &str) {
        todo!()
    }

    /// Corresponds to preview1 fd_prestat_get and fd_prestat_dir_name
    #[tracing::instrument(ret(level = Level::DEBUG))]
    pub async fn get_prestat_dir_name(&self, fd: FdId) -> FsResult<String> {
        // wasi-libcは、fd=3からbadfdになるまでカウントアップしながら、全てのfdをpreopenとみなす
        // ルートにファイルシステムをマウントする場合は、3のみpreopenになる
        // https://github.com/WebAssembly/wasi-libc/blob/e9524a0980b9bb6bb92e87a41ed1055bdda5bb86/libc-bottom-half/sources/preopens.c#L248

        // TODO: preopened socketに対応させないといけない

        // 今の感じではpreopen-dirとpreopen-socketを両方指定するとどちらも3になりぶっこわれる
        // https://github.com/bytecodealliance/wasmtime/issues/3936#issuecomment-1088393681

        let guest_fd = GuestFd::lookup(fd)
            .await
            .ok_or(FsErrorCode::BadDiscriptor)?;
        let GuestFd::OpenFd(open_fd) = guest_fd else {
            return Err(FsErrorCode::BadDiscriptor);
        };

        if !self.preopens.contains(&open_fd) {
            tracing::warn!("Not a preopened file");
            return Err(FsErrorCode::BadDiscriptor);
        }

        let control_fd = &open_fd.get().control_fd;

        if !control_fd.is_dir() {
            tracing::warn!("Not a directory");
            return Err(FsErrorCode::Notdir);
        }

        let Some(node) = &control_fd.get().node else {
            // Is this error code correct?
            return Err(FsErrorCode::BadDiscriptor);
        };
        let node = node.lock().await;
        Ok(node.name.clone())
    }

    #[tracing::instrument(ret(level = Level::DEBUG))]
    pub async fn readdir(&mut self, fd: FdId) -> FsResult<ReadDirStream> {
        let stream = self.resource.read_directory(fd).await?;
        Ok(stream)
    }
}

impl Server {
    /// Make sure to call `std::mem::forget(f)` after using the returned file.
    fn get_raw_file(&self, fd: OpenFd) -> FsResult<tokio::fs::File> {
        let raw_fd = fd.as_raw_fd();
        let f = unsafe { std::fs::File::from_raw_fd(raw_fd) };
        let f = tokio::fs::File::from(f);
        Ok(f)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        //let root = std::mem::take(&mut self.root);
        //std::mem::drop(root);
        //let rootfs_raw_fd = self._rootfs.as_raw_fd();
        //nix::unistd::close(rootfs_raw_fd).unwrap();
        if USE_TMPFS {
            let _ = rootfs::unmount_rootfs();
        }
    }
}

pub type WalkResult<FdId> = Result<FdId, WalkError>;

#[derive(Debug)]
pub enum WalkError {
    /// Walk terminated early because an intermediate path component does not exist.
    ComponentDoesNotExist,
    /// Walk terminated early because an intermediate path component is not a directory.s
    ComponentIsSymLink,
}

#[cfg(target_os = "linux")]
fn get_filetype(rawfd: i32) -> u32 {
    let res = nix::sys::stat::fstat(rawfd).unwrap();
    (res.st_mode & S_IFMT) as u32
}

#[cfg(target_os = "macos")]
fn get_filetype(rawfd: i32) -> u16 {
    let res = nix::sys::stat::fstat(rawfd).unwrap();
    res.st_mode & S_IFMT
}

impl From<nix::errno::Errno> for FsErrorCode {
    fn from(value: nix::errno::Errno) -> Self {
        match value {
            nix::errno::Errno::EACCES => FsErrorCode::Access,
            nix::errno::Errno::EAGAIN => FsErrorCode::WouldBlock,
            nix::errno::Errno::EALREADY => FsErrorCode::Already,
            nix::errno::Errno::EBADF => FsErrorCode::BadDiscriptor,
            nix::errno::Errno::EEXIST => FsErrorCode::Already,
            nix::errno::Errno::ENOENT => FsErrorCode::NoEntry,
            nix::errno::Errno::ENOTDIR => FsErrorCode::Notdir,
            nix::errno::Errno::ENAMETOOLONG => FsErrorCode::Nametoolong,
            nix::errno::Errno::EINPROGRESS => FsErrorCode::InProgress,
            nix::errno::Errno::EINTR => FsErrorCode::Interrupted,
            nix::errno::Errno::EINVAL => FsErrorCode::InvalidArgument,
            nix::errno::Errno::EIO => FsErrorCode::Io,
            _ => todo!("{:?}", value),
        }
    }
}

fn debug_raw_fd_list() {
    // /dev/fd/をダンプ
    #[cfg(target_os = "macos")]
    let dir = std::fs::read_dir("/dev/fd").unwrap();
    #[cfg(target_os = "linux")]
    let dir = std::fs::read_dir("/proc/self/fd").unwrap();
    for entry in dir {
        let entry = entry.unwrap();
        let path = entry.path();
        let fd = path
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .parse::<i32>()
            .unwrap();
        #[cfg(target_os = "macos")]
        let path = {
            let mut buf = PathBuf::new();
            let _ = nix::fcntl::fcntl(fd, nix::fcntl::FcntlArg::F_GETPATH(&mut buf));
            buf
        };
        #[cfg(target_os = "linux")]
        let path = {
            let path = format!("/proc/self/fd/{}", fd);
            // readlink
            let link = std::fs::read_link(path).unwrap();
            link
        };
        let res = nix::fcntl::fcntl(fd, nix::fcntl::FcntlArg::F_GETFD).unwrap();
        let validity = match res {
            0 => "valid",
            _ => "invalid",
        };
        // filetype
        let res = nix::sys::stat::fstat(fd).unwrap();
        let filetype = match res.st_mode & S_IFMT {
            S_IFDIR => "dir",
            S_IFLNK => "link",
            S_IFREG => "file",
            S_IFBLK => "block",
            S_IFCHR => "char",
            S_IFSOCK => "socket",
            S_IFIFO => "fifo",
            _ => todo!("unsupported file type {}", res.st_mode),
        };
        // is closed?
        //let is_closed = nix::unistd::isatty(fd).is_err();
        // RWXを調べる
        let perms = entry.metadata().map(|m| m.permissions());
        println!(
            "/proc/self/fd/{:?}-> {:?} ({}, {}, {:?})",
            fd, path, filetype, validity, perms
        );
    }
}
