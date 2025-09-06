use nix::{dir::Dir, fcntl::OFlag, sys::stat::Mode};

use super::Pal;

type Result<T> = std::result::Result<T, nix::Error>;

pub struct Linux {}

impl Pal for Linux {
    fn create_and_mount_tmpfs(host_mount_point: &str) -> Result<()> {
        // Create the mount point directory if it doesn't exist
        nix::unistd::mkdir(host_mount_point, Mode::S_IRUSR | Mode::S_IWUSR)?;

        nix::mount::mount(
            Some("tmpfs"),
            host_mount_point,
            Some("tmpfs"),
            nix::mount::MsFlags::empty(),
            Some("size=100M"),
        )?;
        Ok(())
    }

    fn unmount_tmpfs(host_mount_point: &str) -> Result<()> {
        nix::mount::umount(host_mount_point)
    }

    fn open_tmpfs_as_dir(host_mount_point: &str) -> Result<Dir> {
        Dir::open(
            host_mount_point,
            OFlag::O_RDONLY,
            Mode::S_IRUSR | Mode::S_IWUSR,
        )
    }
}
