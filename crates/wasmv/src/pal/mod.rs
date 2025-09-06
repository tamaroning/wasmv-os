#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "linux")]
pub use linux::Linux as Host;

#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "macos")]
pub use macos::MacOs as Host;
use nix::dir::Dir;

type Result<T> = std::result::Result<T, nix::Error>;

pub trait Pal {
    fn create_and_mount_tmpfs(host_mount_point: &str) -> Result<()>;
    fn unmount_tmpfs(host_mount_point: &str) -> Result<()>;
    fn open_tmpfs_as_dir(host_mount_point: &str) -> Result<Dir>;
}
