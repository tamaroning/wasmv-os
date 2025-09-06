pub mod icmp;
pub mod ip;
pub mod ipv4;
pub mod socket;
pub mod tun;

use std::sync::Arc;
use tokio::sync::Mutex;

use crate::{
    fs::fd::{FdId, SpecialFd, SpecialFileType},
    net::socket::Socket,
    result::WasmVResult,
};

/// Mount point for the sockfs of WasmV.
pub type NetResult<T> = Result<T, NetErrorCode>;

/// Error codes for the WASI network API (i.e. WASI Sockets).
/// https://github.com/WebAssembly/wasi-sockets/blob/main/imports.md#enum-error-code
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetErrorCode {
    // Errors that can always be returned.
    /// Unknown error
    Unknown,
    /// Access denied.
    /// POSIX equivalent: EACCES, EPERM
    AccessDenied,
    /// The operation is not supported.
    /// POSIX equivalent: EOPNOTSUPP
    NotSupported,
    /// Out of memory
    /// POSIX equivalent: ENOMEM, ENOBUFS, EAI_MEMORY
    OutOfMemory,
    /// This operation is incompatible with another asynchronous operation that is already in progress.
    /// POSIX equivalent: EALREADY
    ConcurrencyConflict,

    // Errors that are not always possible to return.
    // These errors are documented per function.
    /// Invalid argument.
    /// POSIX equivalent: EINVAL
    InvalidArgument,
    /// The operation timed out before it could finish completely.
    Timeout,
    /// Trying to finish an asynchronous operation that: - has not been started yet, or: - was already finished by a previous `finish-*` call.
    /// Note: this is scheduled to be removed when futures are natively supported.
    NotInProgress,
    /// The operation has been aborted because it could not be completed immediately.
    /// Note: this is scheduled to be removed when futures are natively supported.
    WouldBlock,
    /// The operation is not valid in the socket's current state.
    InvalidState,
    /// A new socket resource could not be created because of a system limit.
    NewSocketLimit,
    /// A bind operation failed because the provided address is not an address that the `network` can bind to.
    AddressNotBindable,
    /// A bind operation failed because the provided address is already in use or because there are no ephemeral ports available.
    AddressInUse,
    /// The remote address is not reachable
    RemoteUnreachable,
    /// The TCP connection was forcefully rejected
    ConnectionRefused,
    /// The TCP connection was reset.
    ConnectionReset,
    /// The TCP connection was aborted.
    ConnectionAborted,
    /// The size of a datagram sent to a UDP socket exceeded the maximum supported size.
    DatagramTooLarge,
    /// Name does not exist or has no suitable associated IP addresses.
    NameUnresolvable,
    /// A temporary failure in name resolution occurred.
    TemporaryResolverFailure,
    /// A permanent failure in name resolution occurred.
    PermanentResolverFailure,
}

impl From<nix::errno::Errno> for NetErrorCode {
    fn from(value: nix::errno::Errno) -> Self {
        match value {
            _ => todo!("{:?}", value),
        }
    }
}

/// The network context.
#[derive(Debug)]
pub(crate) struct NetCtx {
    state: NetState,
    ip_input: tokio::task::JoinHandle<()>,
}

impl NetCtx {
    pub(crate) fn init() -> WasmVResult<NetCtx> {
        let tun = tun::Tun::create()?;
        tracing::info!("Opened TUN device: {}", tun.name());
        let state = NetState::new(tun);

        let state_ = state.clone();
        let ip_input = tokio::task::spawn(async {
            ip::ip_input(state_).await;
        });

        Ok(NetCtx { state, ip_input })
    }

    /// Analogous to `socket(2)`.
    /// Corresponds to wasi_wasmedge_socket sock_open.
    pub(crate) async fn socket_create(
        &mut self,
        fd: FdId,
        af: socket::AddressFamily,
        socktype: socket::SocketType,
    ) -> NetResult<FdId> {
        // FIXME: 現在、preopen-dirとpreopen-socketを両方指定することはできない (preview1)
        // https://github.com/bytecodealliance/wasmtime/issues/3936
        let socket = Socket::new(self.state.clone(), fd, socktype, af);
        let _ = SpecialFd::create(fd, SpecialFileType::Socket(socket)).await;

        Ok(fd)
    }

    pub(crate) fn socket_shutdown(&mut self, sock: &mut Socket) -> NetResult<()> {
        sock.shutdown()?;
        Ok(())
    }
}

impl Drop for NetCtx {
    fn drop(&mut self) {
        // TODO: kill the thread?
        self.ip_input.abort();
    }
}

/// The network state
#[derive(Debug, Clone)]
pub struct NetState {
    inner: Arc<Mutex<NetStateInner>>,
}

impl NetState {
    fn new(tun: tun::Tun) -> Self {
        Self {
            inner: Arc::new(Mutex::new(NetStateInner { tun })),
        }
    }

    pub(crate) fn get(&self) -> Arc<Mutex<NetStateInner>> {
        self.inner.clone()
    }
}

#[derive(Debug)]
pub struct NetStateInner {
    pub(crate) tun: tun::Tun,
}
