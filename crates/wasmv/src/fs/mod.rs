//! WebAssembly SAndbox FileSystem (WASAFS).

pub mod fd;
pub mod fd_allocator;
pub mod file;
pub mod node;
pub mod resource;
pub mod rootfs;
pub mod server;

/// Filesystem context.
pub(crate) struct FsCtx {
    pub server: server::Server,
}

impl FsCtx {
    pub async fn new() -> Self {
        let mut server = server::Server::new();
        server.inherit_tty().await;
        FsCtx { server }
    }
}
