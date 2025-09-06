//! TUN/TAP device abstraction.

use std::os::fd::{AsRawFd, RawFd};

use tokio::io::unix::AsyncFd;

/// TUN device.
#[derive(Debug)]
pub(crate) struct Tun {
    name: String,
    fd: AsyncFd<TunFd>,
}

impl Tun {
    pub fn create() -> std::io::Result<Tun> {
        let (fd, name) = wasmv_tun::create_tun()?;

        let fd = AsyncFd::new(TunFd::new(fd))?;

        Ok(Tun { name, fd })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    #[cfg(target_os = "linux")]
    pub async fn recv(&self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.fd.get_ref().read(buf)?;
        Ok(n)
    }

    #[cfg(target_os = "linux")]
    pub async fn try_recv(&self, buf: &mut [u8]) -> std::io::Result<usize> {
        use tokio::io::Interest;
        let n = self
            .fd
            .try_io(Interest::READABLE, |inner| inner.read(buf))?;
        Ok(n)
    }

    #[cfg(target_os = "macos")]
    pub async fn recv(&self, buf: &mut [u8]) -> std::io::Result<usize> {
        // Extra 4 bytes are added on macOS and FreeBSD. It represents the protocol (AF_INET or AF_INET6).
        // It is duplicated in the IP header so we skip and discard this.
        // refs
        //  https://github.com/OpenVPN/openvpn/blob/43abb412dd211836086e27b55f1bcd77626ad6f2/src/openvpn/tun.c#L1787
        //  https://github.com/apple/darwin-xnu/blob/2ff845c2e033bd0ff64b5b6aa6063a1f8f65aa32/bsd/net/if_utun.c#L1325-L1328
        let n = self.fd.get_ref().read(buf)?;
        buf.copy_within(4..n, 0);
        Ok(n - 4)
    }

    #[cfg(target_os = "macos")]
    pub async fn try_recv(&self, buf: &mut [u8]) -> std::io::Result<usize> {
        // For the same reason as recv(), we skip the first 4 bytes.
        use tokio::io::Interest;
        let n = self
            .fd
            .try_io(Interest::READABLE, |inner| inner.read(buf))?;
        buf.copy_within(4..n, 0);
        Ok(n - 4)
    }

    #[cfg(target_os = "linux")]
    pub async fn send(&self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.fd.get_ref().write(buf)?;
        Ok(n)
    }
    #[cfg(target_os = "macos")]
    pub async fn send(&self, buf: &[u8]) -> std::io::Result<usize> {
        let mut buf2 = Vec::with_capacity(buf.len() + 4);
        // For the same reason as recv(), we insert 4 bytes.
        const AF_INET: u8 = 2;
        buf2.extend_from_slice(&[0, 0, 0, AF_INET]);
        buf2.extend_from_slice(buf);
        let n = self.fd.get_ref().write(buf)?;
        Ok(n)
    }
}

#[derive(Debug)]
struct TunFd {
    fd: RawFd,
}

impl TunFd {
    fn new(fd: RawFd) -> Self {
        Self { fd }
    }
}

impl AsRawFd for TunFd {
    fn as_raw_fd(&self) -> RawFd {
        self.fd
    }
}

impl TunFd {
    fn read(&self, buf: &mut [u8]) -> std::io::Result<usize> {
        use std::os::unix::io::AsRawFd;
        let fd = self.as_raw_fd();
        let n = unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
        if n < 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(n as usize)
        }
    }

    fn write(&self, buf: &[u8]) -> std::io::Result<usize> {
        use std::os::unix::io::AsRawFd;
        let fd = self.as_raw_fd();
        let n = unsafe { libc::write(fd, buf.as_ptr() as *const libc::c_void, buf.len()) };
        if n < 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(n as usize)
        }
    }
}
