use nix::dir::Dir;

use crate::pal::{Host, Pal};

/// Mount point for the root filesystem of WasmV.
const MOUNT_POINT: &str = "/mnt/wasmv-rootfs";

type Result<T> = std::result::Result<T, nix::Error>;

pub fn mount_rootfs() -> Result<()> {
    Host::create_and_mount_tmpfs(MOUNT_POINT)?;

    tracing::info!("Mounted tmpfs at {}", MOUNT_POINT);
    Ok(())
}

pub fn unmount_rootfs() -> Result<()> {
    Host::unmount_tmpfs(MOUNT_POINT)?;

    tracing::info!("Unmounted tmpfs from {}", MOUNT_POINT);
    Ok(())
}

pub fn open_rootfs() -> Result<Dir> {
    Host::open_tmpfs_as_dir(MOUNT_POINT)
}
