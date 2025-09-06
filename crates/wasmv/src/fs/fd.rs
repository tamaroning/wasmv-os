use libc::{S_IFBLK, S_IFCHR, S_IFDIR, S_IFIFO, S_IFLNK, S_IFMT, S_IFREG, S_IFSOCK};
use nix::{fcntl::OFlag, sys::stat::Mode};
use std::{
    collections::HashMap,
    os::fd::{AsFd, BorrowedFd},
    path::PathBuf,
    sync::{Arc, LazyLock},
};
use tokio::sync::Mutex;

use crate::{
    fs::{
        fd_allocator::FdAllocator,
        file::{DescriptorFlags, DescriptorStat},
        server::FsErrorCode,
    },
    net::socket::Socket,
};

use super::{file::DescriptorType, node::Node};

use std::os::fd::AsRawFd;

/// FdManager class instance.
static FD_MANAGER: LazyLock<FdManager> = LazyLock::new(FdManager::new);

/// File descriptor identifier.
/// This corresponds to fd used in the guest.
#[derive(Clone, Copy, Eq, PartialEq, PartialOrd, Ord, Hash)]
pub struct FdId {
    guest_fd: i32,
}

impl std::fmt::Debug for FdId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("FdId").field(&self.guest_fd).finish()
    }
}

impl From<i32> for FdId {
    fn from(fd: i32) -> Self {
        FdId { guest_fd: fd }
    }
}

impl Into<i32> for FdId {
    fn into(self) -> i32 {
        self.guest_fd
    }
}

impl FdId {
    /// Allocate a random unused fd.
    pub async fn new() -> Self {
        FD_MANAGER.new_random_fd_id().await
    }

    /// Allocate an minimum unused fd.
    pub async fn new_min() -> Self {
        FD_MANAGER.new_min_fd_id().await
    }

    pub(super) fn from_host_fd(host_fd: i32) -> Self {
        FdId { guest_fd: host_fd }
    }

    pub fn from_guest_fd(guest_fd: impl Into<i32>) -> Self {
        FdId {
            guest_fd: guest_fd.into(),
        }
    }

    pub fn as_guest_fd(&self) -> i32 {
        self.guest_fd
    }
}

struct FdManager(Arc<Mutex<FdManagerInner>>);

#[derive(Debug)]
pub enum GuestFd {
    OpenFd(OpenFd),
    SpecialFd(SpecialFd),
}

impl GuestFd {
    pub async fn lookup(fdid: FdId) -> Option<GuestFd> {
        if let Some(open_fd) = OpenFd::lookup(fdid).await {
            return Some(GuestFd::OpenFd(open_fd));
        }
        if let Some(special_fd) = SpecialFd::lookup(fdid).await {
            return Some(GuestFd::SpecialFd(special_fd));
        }
        None
    }

    pub async fn close(&self) {
        match self {
            GuestFd::OpenFd(open_fd) => open_fd.close().await,
            GuestFd::SpecialFd(special_fd) => special_fd.close().await,
        }
    }

    pub fn writable(&self) -> bool {
        match self {
            GuestFd::OpenFd(open_fd) => open_fd.get().writable,
            GuestFd::SpecialFd(_) => todo!(),
        }
    }

    pub fn readable(&self) -> bool {
        match self {
            GuestFd::OpenFd(open_fd) => open_fd.get().readable,
            GuestFd::SpecialFd(_) => todo!(),
        }
    }

    pub fn seekable(&self) -> bool {
        match self {
            GuestFd::OpenFd(_) => todo!(),
            GuestFd::SpecialFd(_) => todo!(),
        }
    }

    pub async fn write(&self, buf: &[u8]) -> Result<usize, FsErrorCode> {
        match self {
            GuestFd::OpenFd(open_fd) => open_fd.write(buf),
            GuestFd::SpecialFd(special_fd) => special_fd.write(buf).await,
        }
    }

    pub async fn pwrite(&self, buf: &[u8], offset: i64) -> Result<usize, FsErrorCode> {
        match self {
            GuestFd::OpenFd(open_fd) => open_fd.pwrite(buf, offset),
            GuestFd::SpecialFd(_) => todo!(),
        }
    }

    pub async fn read(&self, buf: &mut [u8]) -> Result<usize, FsErrorCode> {
        match self {
            GuestFd::OpenFd(open_fd) => open_fd.read(buf),
            GuestFd::SpecialFd(special_fd) => special_fd.read(buf).await,
        }
    }

    pub async fn set_flags(&self, flags: DescriptorFlags) -> Result<(), FsErrorCode> {
        match self {
            GuestFd::OpenFd(open_fd) => todo!(),
            GuestFd::SpecialFd(special_fd) => special_fd.set_flags(flags).await,
        }
    }

    pub async fn stat(&self) -> Result<DescriptorStat, FsErrorCode> {
        match self {
            GuestFd::OpenFd(open_fd) => open_fd.stat(),
            GuestFd::SpecialFd(special_fd) => special_fd.stat().await,
        }
    }
}

/// ControlFd is associated with a specific node in the filesystem tree.
/// To access the file contents, call `open()` to get an `OpenFd`.
#[derive(Clone)]
pub struct ControlFd(Arc<ControlFdInner>);

impl ControlFd {
    fn new(ftype: DescriptorType, node: Option<Arc<Mutex<Node>>>, raw_fd: i32) -> Self {
        ControlFd(Arc::new(ControlFdInner {
            ftype,
            open_fds: Mutex::new(vec![]),
            node,
            raw_fd,
        }))
    }

    // Note: This function does not set the node's control_fd.
    pub async fn create(
        ftype: DescriptorType,
        node: Option<Arc<Mutex<Node>>>,
        raw_fd: i32,
    ) -> ControlFd {
        FD_MANAGER.new_control_fd(ftype, node, raw_fd).await
    }

    pub fn get(&self) -> &ControlFdInner {
        &self.0
    }

    pub async fn open(&self, mut oflag: OFlag) -> OpenFd {
        let fdid = FdId::new().await;

        // FIXME: currently we lack fs_rights_base and fs_rights_inheriting
        // so we set all permissions to true
        let is_dir = self.is_dir();
        if is_dir {
            oflag |= OFlag::O_DIRECTORY;
        } else {
            oflag.remove(OFlag::O_RDONLY);
            oflag.remove(OFlag::O_WRONLY);
            oflag |= OFlag::O_RDWR;
        }

        // macではfcntlでパスを取得して、そのパスを用いてファイルを開き直す
        #[cfg(target_os = "macos")]
        let raw_fd = {
            let mut buf = PathBuf::new();
            let res =
                nix::fcntl::fcntl(self.get().raw_fd, nix::fcntl::FcntlArg::F_GETPATH(&mut buf))
                    .unwrap();
            assert_eq!(res, 0);
            let raw_fd = nix::fcntl::open(&buf, oflag, Mode::S_IRUSR | Mode::S_IWUSR).unwrap();
            assert!(raw_fd >= 0);
            tracing::debug!("Reopened {:?} as {:?}", buf, raw_fd);
            raw_fd
        };
        // linuxでは、/proc/self/fd/raw_fdを用いてファイルを開き直す
        #[cfg(target_os = "linux")]
        let raw_fd = {
            let raw_fd = nix::fcntl::open(
                &PathBuf::new().join(format!("/proc/self/fd/{}", self.get().raw_fd)),
                oflag,
                Mode::S_IRUSR | Mode::S_IWUSR,
            )
            .unwrap();
            assert!(raw_fd >= 0);
            tracing::debug!("Reopened {:?} as {:?}", "/proc/self/fd/{}", raw_fd);
            raw_fd
        };

        let readable = oflag.contains(OFlag::O_RDONLY) || oflag.contains(OFlag::O_RDWR);
        let writable = oflag.contains(OFlag::O_WRONLY) || oflag.contains(OFlag::O_RDWR);
        let open_fd = FD_MANAGER
            .new_open_fd(fdid, self, raw_fd, readable, writable)
            .await;
        self.get().open_fds.lock().await.push(open_fd.clone());
        open_fd
    }

    /// Open the file descriptor and pin it to the specific FdId.
    /// This function should only be used for stdin, stdout, and stderr.
    pub async fn open_and_pin(&self, fd: FdId, raw_fd: i32) -> OpenFd {
        // TODO: set read/write permission
        let open_fd = FD_MANAGER.new_open_fd(fd, self, raw_fd, true, true).await;
        self.get().open_fds.lock().await.push(open_fd.clone());
        open_fd
    }

    async fn remove_open_fd(&self, fdid: FdId) -> Option<OpenFd> {
        let mut open_fds = self.get().open_fds.lock().await;
        let idx = open_fds.iter().position(|fd| fd.get().fdid == fdid);
        idx.map(|idx| open_fds.remove(idx))
    }

    pub fn is_dir(&self) -> bool {
        self.get().ftype == DescriptorType::Directory
    }
}

impl AsRawFd for ControlFd {
    fn as_raw_fd(&self) -> i32 {
        self.get().raw_fd
    }
}

impl std::fmt::Debug for ControlFd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ControlFd").field(&self.get()).finish()
    }
}

#[derive(Debug)]
pub struct ControlFdInner {
    /// The file type of the backing inode
    pub(super) ftype: DescriptorType,
    /// OpenFds that are associated with this ControlFd.
    pub(super) open_fds: Mutex<Vec<OpenFd>>,
    /// For regular files and directories, this is set to the corresponding node in the filesystem tree.
    /// See `Server::walk` for more details.
    pub(super) node: Option<Arc<Mutex<Node>>>,
    /// Raw file descriptor.
    raw_fd: i32,
}

/// OpenFd represents an open file descriptor.
/// It is used to access the file contents.
/// To create an OpenFd, call `ControlFd::open()`.
#[derive(Clone)]
pub struct OpenFd(Arc<OpenFdInner>);

impl OpenFd {
    fn new(fdid: FdId, control_fd: ControlFd, raw_fd: i32, readable: bool, writable: bool) -> Self {
        OpenFd(Arc::new(OpenFdInner {
            fdid,
            control_fd,
            readable,
            writable,
            raw_fd,
        }))
    }

    pub async fn lookup(fdid: FdId) -> Option<OpenFd> {
        FD_MANAGER.lookup_open_fd(fdid).await
    }

    pub fn get(&self) -> &OpenFdInner {
        &self.0
    }

    pub async fn close(&self) {
        FD_MANAGER.remove_open_fd(self.0.fdid).await;
        let control_fd = &self.0.control_fd;
        control_fd.remove_open_fd(self.0.fdid).await;
    }

    pub fn write(&self, buf: &[u8]) -> Result<usize, FsErrorCode> {
        let res = nix::unistd::write(self.as_fd(), buf).unwrap();
        Ok(res)
    }

    pub fn pwrite(&self, buf: &[u8], offset: i64) -> Result<usize, FsErrorCode> {
        let res = nix::sys::uio::pwrite(self.as_fd(), buf, offset)?;
        Ok(res)
    }

    pub fn read(&self, buf: &mut [u8]) -> Result<usize, FsErrorCode> {
        todo!()
    }

    pub fn pread(&self, buf: &mut [u8], offset: i64) -> Result<usize, FsErrorCode> {
        let res = nix::sys::uio::pread(self.as_fd(), buf, offset)?;
        Ok(res)
    }

    pub fn stat(&self) -> Result<DescriptorStat, FsErrorCode> {
        let mut stat = nix::sys::stat::fstat(self.as_raw_fd()).unwrap();

        let ty = match stat.st_mode & S_IFMT {
            S_IFDIR => DescriptorType::Directory,
            S_IFLNK => DescriptorType::SymbolicLink,
            S_IFCHR => DescriptorType::CharacterDevice,
            S_IFREG => DescriptorType::RegularFile,
            S_IFSOCK => DescriptorType::Socket,
            S_IFIFO => DescriptorType::Fifo,
            S_IFBLK => DescriptorType::BlockDevice,
            _ => todo!("unsupported file type: {}", stat.st_mode & S_IFMT),
        };

        if ty == DescriptorType::Directory {
            stat.st_nlink += 2;
        }

        let atim = chrono::DateTime::from_timestamp(stat.st_atime, 0).unwrap();
        let mtim = chrono::DateTime::from_timestamp(stat.st_mtime, 0).unwrap();
        let ctim = chrono::DateTime::from_timestamp(stat.st_ctime, 0).unwrap();

        Ok(DescriptorStat {
            ty,
            link_count: stat.st_nlink as u64,
            size: stat.st_size as u64,
            data_access_timestamp: Some(atim),
            data_modification_timestamp: Some(mtim),
            status_change_timestamp: Some(ctim),
        })
    }
}

impl AsRawFd for OpenFd {
    fn as_raw_fd(&self) -> i32 {
        self.get().raw_fd
    }
}

impl AsFd for OpenFd {
    fn as_fd(&self) -> BorrowedFd<'_> {
        unsafe { BorrowedFd::borrow_raw(self.as_raw_fd()) }
    }
}

impl PartialEq for OpenFd {
    fn eq(&self, other: &Self) -> bool {
        self.get().fdid == other.get().fdid
    }
}

impl Eq for OpenFd {}

impl std::fmt::Debug for OpenFd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("OpenFd")
            .field(&self.get().fdid)
            .field(&self.get().raw_fd)
            .finish()
    }
}

#[derive(Debug)]
pub struct OpenFdInner {
    pub(crate) fdid: FdId,
    pub(crate) control_fd: ControlFd,
    pub(super) readable: bool,
    pub(super) writable: bool,
    raw_fd: i32,
}

/// SpecialFd is associated with a specific file such as sockets, fifo, etc.
#[derive(Debug, Clone)]
pub struct SpecialFd(Arc<Mutex<SpecialFdInner>>);

impl SpecialFd {
    fn new(fdid: FdId, ftype: SpecialFileType) -> Self {
        let special_fd = SpecialFd(Arc::new(Mutex::new(SpecialFdInner { fdid, ftype })));
        special_fd
    }

    pub async fn create(fdid: FdId, ftype: SpecialFileType) -> Self {
        FD_MANAGER.new_special_fd(fdid, ftype).await
    }

    pub async fn lookup(fdid: FdId) -> Option<SpecialFd> {
        FD_MANAGER.lookup_special_fd(fdid).await
    }

    pub fn get(&self) -> &Arc<Mutex<SpecialFdInner>> {
        &self.0
    }

    pub async fn close(&self) {
        FD_MANAGER.remove_special_fd(self.0.lock().await.fdid).await;
    }

    pub async fn write(&self, buf: &[u8]) -> Result<usize, FsErrorCode> {
        match &mut self.0.lock().await.ftype {
            SpecialFileType::Socket(socket) => socket.write(buf),
        }
    }

    pub async fn read(&self, buf: &mut [u8]) -> Result<usize, FsErrorCode> {
        match &mut self.0.lock().await.ftype {
            SpecialFileType::Socket(socket) => socket.read(buf).await,
        }
    }

    pub async fn pwrite(&self, buf: &[u8], offset: i64) -> Result<usize, FsErrorCode> {
        match &mut self.0.lock().await.ftype {
            SpecialFileType::Socket(socket) => Err(FsErrorCode::InvalidSeek),
        }
    }

    pub async fn pread(&self, buf: &mut [u8], offset: i64) -> Result<usize, FsErrorCode> {
        match &mut self.0.lock().await.ftype {
            SpecialFileType::Socket(socket) => Err(FsErrorCode::InvalidSeek),
        }
    }

    pub async fn set_flags(&self, flags: DescriptorFlags) -> Result<(), FsErrorCode> {
        match &mut self.0.lock().await.ftype {
            SpecialFileType::Socket(socket) => socket.set_flags(flags),
        }
    }

    pub async fn stat(&self) -> Result<DescriptorStat, FsErrorCode> {
        match &mut self.0.lock().await.ftype {
            SpecialFileType::Socket(socket) => socket.stat(),
        }
    }
}

#[derive(Debug)]
pub struct SpecialFdInner {
    pub(crate) fdid: FdId,
    pub(crate) ftype: SpecialFileType,
}

#[derive(Debug)]
pub enum SpecialFileType {
    Socket(Socket),
}

struct FdManagerInner {
    // TODO: Use better data structure for removing control fd
    control_fds: Vec<ControlFd>,
    open_fds: HashMap<FdId, OpenFd>,
    special_fds: HashMap<FdId, SpecialFd>,
    fd_allocator: FdAllocator<FdId>,
}

impl FdManager {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(FdManagerInner {
            control_fds: Vec::new(),
            open_fds: HashMap::new(),
            special_fds: HashMap::new(),
            fd_allocator: FdAllocator::new(3, 1024),
        })))
    }

    async fn new_control_fd(
        &self,
        ftype: DescriptorType,
        node: Option<Arc<Mutex<Node>>>,
        raw_fd: i32,
    ) -> ControlFd {
        let control_fd = ControlFd::new(ftype, node, raw_fd);
        self.0.lock().await.control_fds.push(control_fd.clone());
        control_fd
    }

    async fn new_open_fd(
        &self,
        fdid: FdId,
        control_fd: &ControlFd,
        raw_fd: i32,
        readable: bool,
        writable: bool,
    ) -> OpenFd {
        let open_fd = OpenFd::new(fdid, control_fd.clone(), raw_fd, readable, writable);
        self.0.lock().await.open_fds.insert(fdid, open_fd.clone());
        open_fd
    }

    async fn new_special_fd(&self, fdid: FdId, ftype: SpecialFileType) -> SpecialFd {
        let special_fd = SpecialFd::new(fdid, ftype);
        self.0
            .lock()
            .await
            .special_fds
            .insert(fdid, special_fd.clone());
        special_fd
    }

    async fn remove_open_fd(&self, fdid: FdId) {
        self.0.lock().await.open_fds.remove(&fdid);
    }

    async fn remove_special_fd(&self, fdid: FdId) {
        self.0.lock().await.special_fds.remove(&fdid);
    }

    async fn lookup_open_fd(&self, fdid: FdId) -> Option<OpenFd> {
        self.0.lock().await.open_fds.get(&fdid).cloned()
    }

    async fn lookup_special_fd(&self, fdid: FdId) -> Option<SpecialFd> {
        self.0.lock().await.special_fds.get(&fdid).cloned()
    }

    async fn new_random_fd_id(&self) -> FdId {
        self.0
            .lock()
            .await
            .fd_allocator
            .allocate_random_fd()
            .unwrap_or_else(|| {
                panic!("fd exhausted");
            })
    }

    async fn new_min_fd_id(&self) -> FdId {
        self.0
            .lock()
            .await
            .fd_allocator
            .allocate_min_fd()
            .unwrap_or_else(|| {
                panic!("fd exhausted");
            })
    }
}
