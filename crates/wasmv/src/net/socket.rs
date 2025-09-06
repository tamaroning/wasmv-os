use crate::{
    fs::{
        fd::FdId,
        file::{DescriptorFlags, DescriptorStat, DescriptorType},
        server::FsErrorCode,
    },
    net::{NetErrorCode, NetState},
};

#[derive(Debug)]
pub struct Socket {
    /// Associated file descriptor.
    fd: FdId,
    /// Socket type.
    pub sock_type: SocketType,
    /// Address family.
    address_family: AddressFamily,
    /// Address.
    addr: Option<Vec<u8>>,
    /// Port.
    port: Option<u16>,

    /// Non-blocking mode.
    nonblock: bool,

    /// Used for wasi_wasmedge_socket sock_setsockopt.
    /// Used for wasi-sockets tcp-socket::(set-)keep-alive-enabled.
    /// Corresponds to SO_KEEPALIVE in Linux.
    keepalive: Option<i32>,

    /// Reference to the network state instance.
    net_state: NetState,
}

impl Socket {
    pub fn new(
        net_state: NetState,
        fd: FdId,
        sock_type: SocketType,
        address_family: AddressFamily,
    ) -> Self {
        Self {
            fd,
            sock_type,
            address_family,
            addr: None,
            port: None,
            nonblock: false,
            keepalive: None,
            net_state,
        }
    }

    pub async fn read(&self, buf: &mut [u8]) -> Result<usize, FsErrorCode> {
        let state = self.net_state.get();
        let state = state.lock().await;
        tracing::warn!("socket read");
        Ok(0)
    }

    pub fn write(&self, buf: &[u8]) -> Result<usize, FsErrorCode> {
        todo!()
    }

    pub fn bind(&mut self, addr: &[u8], port: u16) -> Result<(), NetErrorCode> {
        self.addr = Some(addr.to_vec());
        self.port = Some(port);
        Ok(())
    }

    pub fn connect(&mut self, addr: &[u8], port: u16) -> Result<(), NetErrorCode> {
        self.addr = Some(addr.to_vec());
        self.port = Some(port);
        todo!("socket connect");
        Ok(())
    }

    pub fn shutdown(&mut self) -> Result<(), NetErrorCode> {
        if self.sock_type == SocketType::Stream {
            Ok(())
        } else {
            todo!()
        }
    }

    pub fn set_flags(&mut self, flags: DescriptorFlags) -> Result<(), FsErrorCode> {
        if flags.contains(DescriptorFlags::NONBLOCK) {
            self.nonblock = true;
        }
        // if other flags are set, return error
        if !flags.difference(DescriptorFlags::NONBLOCK).is_empty() {
            return Err(FsErrorCode::InvalidArgument);
        }

        Ok(())
    }

    pub fn stat(&self) -> Result<DescriptorStat, FsErrorCode> {
        Ok(DescriptorStat {
            ty: DescriptorType::Socket,
            link_count: 1,
            size: 0,
            // TODO: add timestamp
            data_access_timestamp: None,
            data_modification_timestamp: None,
            status_change_timestamp: None,
        })
    }

    pub fn set_keepalive(&mut self, keepalive: Option<i32>) {
        self.keepalive = keepalive;
    }
}

/// Socket type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SocketType {
    Stream,
    Datagram,
}

/// Address family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressFamily {
    Inet4,
    Inet6,
}
