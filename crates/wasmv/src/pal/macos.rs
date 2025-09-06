use std::fs::remove_dir_all;

use nix::{dir::Dir, fcntl::OFlag, sys::stat::Mode};

use super::Pal;

type Result<T> = std::result::Result<T, nix::Error>;

pub struct MacOs {}

impl Pal for MacOs {
    fn create_and_mount_tmpfs(host_mount_point: &str) -> Result<()> {
        // MacOSでは、host_mount_pointを空のディレクトリにする
        match remove_dir_all(host_mount_point) {
            Ok(()) => {
                // Directory is removed.
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                // Directory does not exist.
            }
            Err(e) if e.kind() == std::io::ErrorKind::DirectoryNotEmpty => {
                panic!("directory is currently written to by another process?")
            }
            _ => todo!(),
        }
        nix::unistd::mkdir(host_mount_point, Mode::S_IRUSR | Mode::S_IWUSR)?;

        Ok(())
    }

    fn unmount_tmpfs(host_mount_point: &str) -> Result<()> {
        nix::mount::unmount(host_mount_point, nix::mount::MntFlags::empty())?;
        Ok(())
    }

    fn open_tmpfs_as_dir(host_mount_point: &str) -> Result<Dir> {
        Dir::open(
            host_mount_point,
            OFlag::O_RDONLY,
            Mode::S_IRUSR | Mode::S_IWUSR,
        )
    }
}
