//! WASI preview1 (WASIp1) interfaces.

#![allow(clippy::too_many_arguments)]

use std::{ffi::CString, path::Path};

use types::PrestatDir;
use wiggle::{GuestMemory, GuestPtr, GuestType};

use crate::{
    fs::{
        fd::{FdId, GuestFd, OpenFd, SpecialFd, SpecialFileType},
        file::{
            self, DescriptorFlags, DescriptorStat, DescriptorType, Lookupflags, OpenFlags,
            PathFlags,
        },
        server::{FsErrorCode, WalkError},
    },
    net::{socket, NetErrorCode},
};

use super::WasiCtx;

type Result<T, E = types::Error> = std::result::Result<T, E>;

wiggle::from_witx!({
    witx: ["witx/preview1/wasi_snapshot_preview1.witx"],
    async: {
        wasi_snapshot_preview1::{
            fd_advise, fd_close, fd_datasync, fd_fdstat_get, fd_filestat_get, fd_filestat_set_size,
            fd_filestat_set_times, fd_read, fd_pread, fd_seek, fd_sync, fd_readdir, fd_write,
            fd_pwrite, poll_oneoff, path_create_directory, path_filestat_get,
            path_filestat_set_times, path_link, path_open, path_readlink, path_remove_directory,
            path_rename, path_symlink, path_unlink_file,
            fd_fdstat_set_flags, fd_prestat_dir_name, fd_prestat_get, sock_setsockopt,
            sock_shutdown, sock_send, sock_recv, sock_connect, sock_bind, sock_open, sock_connect
        }
    },
    errors: { errno => trappable Error },
    // This flag enables add_to_linker to be generated.
    // TODO: add the feature flag (cfg) for use with wasmtime
    wasmtime: true,
});

// TODO: remove this once all the methods are implemented
#[allow(unused)]
#[wiggle::async_trait]
impl wasi_snapshot_preview1::WasiSnapshotPreview1 for WasiCtx {
    fn args_get(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        argv: wiggle::GuestPtr<wiggle::GuestPtr<u8>>,
        argv_buf: wiggle::GuestPtr<u8>,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 args_get: argv={:?}, argv_buf={:?}", argv, argv_buf);
        self.get_arguments().into_iter().try_fold(
            (argv, argv_buf),
            |(argv, argv_buf), arg| -> Result<_> {
                mem.write(argv, argv_buf)?;
                let argv = argv.add(1)?;

                let argv_buf = write_bytes(mem, argv_buf, arg.as_bytes())?;
                let argv_buf = write_byte(mem, argv_buf, 0)?;

                Ok((argv, argv_buf))
            },
        )?;
        Ok(())
    }

    fn args_sizes_get(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
    ) -> Result<(types::Size, types::Size), types::Error> {
        tracing::debug!("wasip1 args_sizes_get");
        let args = self.get_arguments();
        let num = args.len().try_into().map_err(|_| types::Errno::Overflow)?;
        // Each argument is expected to be `\0` terminated.
        let len = args
            .iter()
            .map(|buf| buf.len() + 1)
            .sum::<usize>()
            .try_into()
            .map_err(|_| types::Errno::Overflow)?;
        Ok((num, len))
    }

    fn clock_res_get(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        id: types::Clockid,
    ) -> Result<types::Timestamp, types::Error> {
        tracing::debug!("wasip1 clock_res_get: id={:?}", id);
        unimplemented!()
    }

    fn clock_time_get(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        id: types::Clockid,
        precision: types::Timestamp,
    ) -> Result<types::Timestamp, types::Error> {
        tracing::debug!(
            "wasip1 clock_time_get: id={:?}, precision={:?}",
            id,
            precision
        );
        match id {
            types::Clockid::Monotonic => {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap();
                Ok(now.as_nanos() as types::Timestamp)
            }
            _ => todo!(),
        }
    }

    fn environ_get(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        environ: wiggle::GuestPtr<wiggle::GuestPtr<u8>>,
        environ_buf: wiggle::GuestPtr<u8>,
    ) -> Result<(), types::Error> {
        tracing::debug!(
            "wasip1 environ_get: environ={:?}, environ_buf={:?}",
            environ,
            environ_buf
        );
        self.get_environment().into_iter().try_fold(
            (environ, environ_buf),
            |(environ, environ_buf), (k, v)| -> Result<_, types::Error> {
                mem.write(environ, environ_buf)?;
                let environ = environ.add(1)?;

                let environ_buf = write_bytes(mem, environ_buf, k.as_bytes())?;
                let environ_buf: GuestPtr<u8> = write_byte(mem, environ_buf, b'=')?;
                let environ_buf = write_bytes(mem, environ_buf, v.as_bytes())?;
                let environ_buf = write_byte(mem, environ_buf, 0)?;

                Ok((environ, environ_buf))
            },
        )?;
        Ok(())
    }

    fn environ_sizes_get(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
    ) -> Result<(types::Size, types::Size), types::Error> {
        tracing::debug!("wasip1 environ_sizes_get");
        let environ = self.get_environment();
        let num = environ.len().try_into()?;
        // Key/value pairs are expected to be joined with `=`s, and terminated with `\0`s.
        let len = environ
            .iter()
            .map(|(k, v)| k.len() + 1 + v.len() + 1)
            .sum::<usize>()
            .try_into()?;
        Ok((num, len))
    }

    async fn fd_advise(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        offset: types::Filesize,
        len: types::Filesize,
        advice: types::Advice,
    ) -> Result<(), types::Error> {
        tracing::debug!(
            "wasip1 fd_advise: fd={}, offset={}, len={}, advice={:?}",
            fd,
            offset,
            len,
            advice
        );
        unimplemented!()
    }

    fn fd_allocate(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        offset: types::Filesize,
        len: types::Filesize,
    ) -> Result<(), types::Error> {
        tracing::debug!(
            "wasip1 fd_allocate: fd={}, offset={}, len={}",
            fd,
            offset,
            len
        );
        unimplemented!()
    }

    async fn fd_close(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 fd_close: fd={}", fd);
        let fs = self.fs.as_mut().unwrap();
        let fd = FdId::from_guest_fd(fd);
        fs.server.close(fd).await?;
        Ok(())
    }

    async fn fd_datasync(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 fd_datasync: fd={}", fd);
        todo!()
    }

    async fn fd_read(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        iovs: wiggle::GuestPtr<[types::Iovec]>,
    ) -> Result<types::Size, types::Error> {
        tracing::debug!("fd_read: fd={}", fd);
        let fd = FdId::from_guest_fd(fd);

        unimplemented!()
    }

    async fn fd_fdstat_get(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
    ) -> Result<types::Fdstat, types::Error> {
        tracing::debug!("wasip1 fd_fdstat_get: fd={}", fd);
        let fs = self.fs.as_mut().unwrap();
        let fd = FdId::from_guest_fd(fd);
        let stat = fs.server.fdstat(fd).await?;
        Ok(stat.into())
    }

    async fn fd_fdstat_set_flags(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        flags: types::Fdflags,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 fd_fdstat_set_flags: fd={}, flags={:?}", fd, flags);
        let fs = self.fs.as_mut().unwrap();

        let Some(guest_fd) = GuestFd::lookup(FdId::from_guest_fd(fd)).await else {
            return Err(types::Errno::Badf.into());
        };
        let flags: DescriptorFlags = flags.into();
        guest_fd.set_flags(flags).await?;
        Ok(())
    }

    fn fd_fdstat_set_rights(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        fs_rights_base: types::Rights,
        fs_rights_inheriting: types::Rights,
    ) -> Result<(), types::Error> {
        tracing::debug!(
            "wasip1 fd_fdstat_set_rights: fd={}, fs_rights_base={:?}, fs_rights_inheriting={:?}",
            fd,
            fs_rights_base,
            fs_rights_inheriting
        );
        unimplemented!()
    }

    async fn fd_filestat_get(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
    ) -> Result<types::Filestat, types::Error> {
        tracing::debug!("wasip1 fd_filestat_get: fd={}", fd);
        unimplemented!()
    }

    async fn fd_filestat_set_size(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        size: types::Filesize,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 fd_filestat_set_size: fd={}, size={}", fd, size);
        unimplemented!()
    }

    async fn fd_filestat_set_times(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        atim: types::Timestamp,
        mtim: types::Timestamp,
        fst_flags: types::Fstflags,
    ) -> Result<(), types::Error> {
        tracing::debug!(
            "wasip1 fd_filestat_set_times: fd={}, atim={}, mtim={}, fst_flags={:?}",
            fd,
            atim,
            mtim,
            fst_flags
        );
        unimplemented!()
    }

    async fn fd_pread(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        iovs: wiggle::GuestPtr<[types::Iovec]>,
        offset: types::Filesize,
    ) -> Result<types::Size, types::Error> {
        tracing::debug!(
            "wasip1 fd_pread: fd={}, iovs={:?}, offset={}",
            fd,
            iovs,
            offset
        );
        unimplemented!()
    }

    async fn fd_prestat_get(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
    ) -> Result<types::Prestat, types::Error> {
        tracing::debug!("wasip1 fd_prestat_get: fd={}", fd);
        let fs = self.fs.as_mut().unwrap();
        let name = fs
            .server
            .get_prestat_dir_name(FdId::from_guest_fd(fd))
            .await?;
        Ok(types::Prestat::Dir(PrestatDir {
            pr_name_len: (name.len()) as types::Size,
        }))
    }

    async fn fd_prestat_dir_name(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        path: wiggle::GuestPtr<u8>,
        path_max_len: types::Size,
    ) -> Result<(), types::Error> {
        tracing::debug!(
            "wasip1 fd_prestat_dir_name: fd={}, path={:?}, path_max_len={:?}",
            fd,
            path,
            path_max_len
        );
        let path_max_len: usize = path_max_len.try_into()?;
        let fs = self.fs.as_mut().unwrap();
        match fs
            .server
            .get_prestat_dir_name(FdId::from_guest_fd(fd))
            .await
        {
            Ok(name) => {
                if name.len() > path_max_len {
                    return Err(types::Errno::Nametoolong.into());
                }

                write_bytes(mem, path, name.as_bytes())?;
                Ok(())
            }
            _ => todo!(),
        }
    }

    async fn fd_readdir(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        buf: wiggle::GuestPtr<u8>,
        buf_len: types::Size,
        cookie: types::Dircookie,
    ) -> Result<types::Size, types::Error> {
        tracing::debug!(
            "fd_readdir: fd={}, buf_len={}, cookie={}",
            fd,
            buf_len,
            cookie
        );
        let fs = self.fs.as_mut().unwrap();
        let fd = FdId::from_guest_fd(fd);
        let ents = fs.server.readdir(fd).await?;

        let mut entries: Vec<(types::Dirent, String)> = ents
            .into_iter()
            .zip(1..)
            .map(|(ent, d_next)| {
                let dirent = types::Dirent {
                    d_next: (d_next as u64).to_le(),
                    d_ino: ent.ino.to_le(),
                    d_namlen: (ent.name.len() as u32).to_le(),
                    d_type: ent.ty.into(),
                };
                (dirent, ent.name)
            })
            .collect();

        const DIRENT_SIZE: u32 = std::mem::size_of::<types::Dirent>() as _;
        assert_eq!(DIRENT_SIZE, types::Dirent::guest_size());

        let mut buf = buf;
        let mut cap = buf_len;
        let mut written = 0;

        for (ref entry, path) in entries.into_iter().skip(cookie as usize) {
            tracing::info!("entry: {}: {:?}", path, entry);

            // Write the directory entry
            let entry_len = cap.min(DIRENT_SIZE);
            let entry_bytes = unsafe {
                std::slice::from_raw_parts(entry as *const _ as *const u8, entry_len as usize)
            };
            mem.copy_from_slice(entry_bytes, buf.as_array(entry_len))?;
            buf = buf.add(entry_len)?;
            cap = cap.checked_sub(entry_len).unwrap();
            written += entry_len;

            if cap == 0 {
                return Ok(written);
            }

            // Write the path name
            let path_bytes = path.as_bytes();
            let path_len = cap.min(path_bytes.len() as u32);
            mem.copy_from_slice(&path_bytes[..path_len as usize], buf.as_array(path_len))?;
            buf = buf.add(path_len)?;
            cap = cap.checked_sub(path_len).unwrap();
            written += path_len;

            if cap == 0 {
                return Ok(written);
            }
        }

        Ok(written)
    }

    fn fd_renumber(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        from: types::Fd,
        to: types::Fd,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 fd_renumber: from={}, to={}", from, to);
        unimplemented!()
    }

    async fn fd_seek(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        offset: types::Filedelta,
        whence: types::Whence,
    ) -> Result<types::Filesize, types::Error> {
        tracing::debug!(
            "wasip1 fd_seek: fd={}, offset={}, whence={:?}",
            fd,
            offset,
            whence
        );
        unimplemented!()
    }

    async fn fd_sync(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 fd_sync: fd={}", fd);
        unimplemented!()
    }

    fn fd_tell(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
    ) -> Result<types::Filesize, types::Error> {
        tracing::debug!("wasip1 fd_tell: fd={}", fd);
        unimplemented!()
    }

    async fn fd_write(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        ciovs: types::CiovecArray,
    ) -> Result<types::Size, types::Error> {
        // TODO: remove this because it is too verbose
        //tracing::debug!("wasip1 fd_write: fd={}, ciovs={:?}", fd, ciovs);
        let fs = self.fs.as_mut().unwrap();
        let fd = FdId::from_guest_fd(fd);

        let buf = first_non_empty_ciovec(mem, ciovs)?;
        let buf = mem.to_vec(buf)?;

        let size = fs.server.write(fd, &buf).await?;
        Ok(size as u32)
    }

    async fn fd_pwrite(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        ciovs: types::CiovecArray,
        offset: types::Filesize,
    ) -> Result<types::Size, types::Error> {
        tracing::debug!(
            "wasip1 fd_pwrite: fd={}, ciovs={:?}, offset={}",
            fd,
            ciovs,
            offset
        );
        let fs = self.fs.as_mut().unwrap();
        let fd = FdId::from_guest_fd(fd);

        let buf = first_non_empty_ciovec(mem, ciovs)?;
        let buf = mem.to_vec(buf)?;

        let size = fs.server.pwrite(fd, &buf, offset).await?;
        Ok(size as u32)
    }

    /// The right to invoke `path_rename` with the file descriptor as the target directory.
    async fn path_create_directory(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        path: wiggle::GuestPtr<str>,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 path_create_directory: fd={}, path={:?}", fd, path);
        unimplemented!()
    }

    /// The right to invoke `path_filestat_get`.
    async fn path_filestat_get(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        flags: types::Lookupflags,
        path: wiggle::GuestPtr<str>,
    ) -> Result<types::Filestat, types::Error> {
        tracing::debug!(
            "wasip1 path_filestat_get: fd={}, flags={:?}, path={:?}",
            fd,
            flags,
            path
        );
        let fs = self.fs.as_mut().unwrap();
        let dir_fd = FdId::from_guest_fd(fd);
        // TODO: guest_fdをlookupすべき?
        let dir_open_fd = OpenFd::lookup(dir_fd).await.ok_or(types::Errno::Badf)?;
        let dir_control_fd = &dir_open_fd.get().control_fd;

        let walk_path = read_string(mem, path)?;

        // TODO: handle walk_path
        let flags: Lookupflags = flags.into();

        let node = fs
            .server
            .walk(&walk_path, dir_control_fd, &PathFlags::empty())
            .await?;

        let fs = self.fs.as_mut().unwrap();
        let stat = fs.server.fdstat(FdId::from_guest_fd(fd)).await?;

        Ok(types::Filestat {
            dev: 0,
            ino: 0,
            filetype: stat.ty.into(),
            nlink: stat.link_count,
            size: stat.size,
            atim: stat
                .data_access_timestamp
                .unwrap_or(chrono::DateTime::from_timestamp(0, 0).unwrap())
                .timestamp() as u64,
            mtim: stat
                .data_modification_timestamp
                .unwrap_or(chrono::DateTime::from_timestamp(0, 0).unwrap())
                .timestamp() as u64,
            ctim: stat
                .status_change_timestamp
                .unwrap_or(chrono::DateTime::from_timestamp(0, 0).unwrap())
                .timestamp() as u64,
        })
    }

    async fn path_filestat_set_times(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        flags: types::Lookupflags,
        path: wiggle::GuestPtr<str>,
        atim: types::Timestamp,
        mtim: types::Timestamp,
        fst_flags: types::Fstflags,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 path_filestat_set_times: fd={}, flags={:?}, path={:?}, atim={}, mtim={}, fst_flags={:?}", fd, flags, path, atim, mtim, fst_flags);
        unimplemented!()
    }

    async fn path_link(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        old_fd: types::Fd,
        old_flags: types::Lookupflags,
        old_path: wiggle::GuestPtr<str>,
        new_fd: types::Fd,
        new_path: wiggle::GuestPtr<str>,
    ) -> Result<(), types::Error> {
        tracing::debug!(
            "wasip1 path_link: old_fd={}, old_flags={:?}, old_path={:?}, new_fd={}, new_path={:?}",
            old_fd,
            old_flags,
            old_path,
            new_fd,
            new_path
        );
        unimplemented!()
    }

    async fn path_open(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        dirflags: types::Lookupflags,
        path: wiggle::GuestPtr<str>,
        oflags: types::Oflags,
        fs_rights_base: types::Rights,
        fs_rights_inheriting: types::Rights,
        fdflags: types::Fdflags,
    ) -> Result<types::Fd, types::Error> {
        tracing::debug!("wasip1 path_open: fd={}, dirflags={:?}, path={:?}, oflags={:?}, fs_rights_base={:?}, fs_rights_inheriting={:?}, fdflags={:?}", fd, dirflags, path, oflags, fs_rights_base, fs_rights_inheriting, fdflags);
        let fs = self.fs.as_mut().unwrap();
        let fd = FdId::from_guest_fd(fd);

        let guest_fd = GuestFd::lookup(fd).await.ok_or(types::Errno::Badf)?;
        let GuestFd::OpenFd(open_fd) = guest_fd else {
            return Err(types::Errno::Notdir.into());
        };

        let control_fd = &open_fd.get().control_fd;

        let path = read_string(mem, path)?;
        let oflags: OpenFlags = oflags.into();

        let open_fd = if oflags.contains(OpenFlags::CREATE) | oflags.contains(OpenFlags::TRUNCATE) {
            // FIXME: handle fs_rights_base and fs_rights_inheriting
            let path = Path::new(&path);
            let fname = path.file_name().unwrap().to_str().unwrap();
            let walk_path = path.parent().unwrap();

            let node = fs
                .server
                .walk(walk_path.to_str().unwrap(), control_fd, &PathFlags::empty())
                .await?;

            let flags = fdflags.into();
            fs.server.opencreateat(node, fname, oflags, flags).await?
        } else {
            // FIXME: handle fs_rights_base and fs_rights_inheriting
            let node = fs
                .server
                .walk(&path, control_fd, &PathFlags::empty())
                .await?;
            let node = node.lock().await;
            let node_control_fd = &node.control_fds[0];

            let flags = fdflags.into();
            fs.server.openat(node_control_fd, oflags, flags).await?
        };
        Ok(open_fd.get().fdid.into())
    }

    async fn path_readlink(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        path: wiggle::GuestPtr<str>,
        buf: wiggle::GuestPtr<u8>,
        buf_len: types::Size,
    ) -> Result<types::Size, types::Error> {
        tracing::debug!(
            "wasip1 path_readlink: fd={}, path={:?}, buf={:?}, buf_len={:?}",
            fd,
            path,
            buf,
            buf_len
        );
        unimplemented!()
    }

    async fn path_remove_directory(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        path: wiggle::GuestPtr<str>,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 path_remove_directory: fd={}, path={:?}", fd, path);
        unimplemented!()
    }

    async fn path_rename(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        old_fd: types::Fd,
        old_path: wiggle::GuestPtr<str>,
        new_fd: types::Fd,
        new_path: wiggle::GuestPtr<str>,
    ) -> Result<(), types::Error> {
        tracing::debug!(
            "wasip1 path_rename: old_fd={}, old_path={:?}, new_fd={}, new_path={:?}",
            old_fd,
            old_path,
            new_fd,
            new_path
        );
        unimplemented!()
    }

    async fn path_symlink(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        old_path: wiggle::GuestPtr<str>,
        fd: types::Fd,
        new_path: wiggle::GuestPtr<str>,
    ) -> Result<(), types::Error> {
        tracing::debug!(
            "wasip1 path_symlink: old_path={:?}, fd={}, new_path={:?}",
            old_path,
            fd,
            new_path
        );
        unimplemented!()
    }

    async fn path_unlink_file(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        path: wiggle::GuestPtr<str>,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 path_unlink_file: fd={}, path={:?}", fd, path);
        unimplemented!()
    }

    async fn poll_oneoff(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        subs: wiggle::GuestPtr<types::Subscription>,
        events: wiggle::GuestPtr<types::Event>,
        nsubscriptions: types::Size,
    ) -> Result<types::Size, types::Error> {
        tracing::debug!(
            "wasip1 poll_oneoff: in={:?}, out={:?}, nsubscriptions={}",
            subs,
            events,
            nsubscriptions
        );
        if nsubscriptions == 0 {
            // Indefinite sleeping is not supported in preview1.
            return Err(types::Errno::Inval.into());
        }

        // This is a special case where `poll_oneoff` is just sleeping
        // on a single relative timer event. This special case was added
        // after experimental observations showed that std::thread::sleep
        // results in more consistent sleep times. This design ensures that
        // wasmtime can handle real-time requirements more accurately.
        if nsubscriptions == 1 {
            let sub = mem.read(subs)?;
            if let types::SubscriptionU::Clock(clocksub) = sub.u {
                if !clocksub
                    .flags
                    .contains(types::Subclockflags::SUBSCRIPTION_CLOCK_ABSTIME)
                /*&& self.ctx().allow_blocking_current_thread */
                {
                    std::thread::sleep(std::time::Duration::from_nanos(clocksub.timeout));
                    mem.write(
                        events,
                        types::Event {
                            userdata: sub.userdata,
                            error: types::Errno::Success,
                            type_: types::Eventtype::Clock,
                            fd_readwrite: types::EventFdReadwrite {
                                flags: types::Eventrwflags::empty(),
                                nbytes: 1,
                            },
                        },
                    )?;
                    return Ok(1);
                }
            }
        }

        let subs = subs.as_array(nsubscriptions);
        let events = events.as_array(nsubscriptions);

        let n = usize::try_from(nsubscriptions).unwrap_or(usize::MAX);
        let mut pollables = Vec::with_capacity(n);
        for sub in subs.iter() {
            let sub = mem.read(sub?)?;
            let p = match sub.u {
                types::SubscriptionU::Clock(types::SubscriptionClock {
                    id,
                    timeout,
                    flags,
                    ..
                }) => {
                    tracing::debug!(
                        "-  clock, id={:?}, timeout={:?}, flags={:?}",
                        id,
                        timeout,
                        flags
                    );
                    /*
                    let absolute = flags.contains(types::Subclockflags::SUBSCRIPTION_CLOCK_ABSTIME);
                    let (timeout, absolute) = match id {
                        types::Clockid::Monotonic => (timeout, absolute),
                        types::Clockid::Realtime if !absolute => (timeout, false),
                        types::Clockid::Realtime => {
                            let now = todo!();

                            // Convert `timeout` to `Datetime` format.
                            let seconds = timeout / 1_000_000_000;
                            let nanoseconds = timeout % 1_000_000_000;

                            let timeout = if now.seconds < seconds
                                || now.seconds == seconds
                                    && u64::from(now.nanoseconds) < nanoseconds
                            {
                                // `now` is less than `timeout`, which is expressible as u64,
                                // subtract the nanosecond counts directly
                                now.seconds * 1_000_000_000 + u64::from(now.nanoseconds) - timeout
                            } else {
                                0
                            };
                            (timeout, false)
                        }
                        _ => return Err(types::Errno::Inval.into()),
                    };
                    if absolute {
                        monotonic_clock::Host::subscribe_instant(&mut self.as_wasi_impl(), timeout)
                            .context("failed to call `monotonic_clock::subscribe_instant`")
                            .map_err(types::Error::trap)?
                    } else {
                        monotonic_clock::Host::subscribe_duration(&mut self.as_wasi_impl(), timeout)
                            .context("failed to call `monotonic_clock::subscribe_duration`")
                            .map_err(types::Error::trap)?
                    }
                    */
                    todo!()
                }
                types::SubscriptionU::FdRead(types::SubscriptionFdReadwrite {
                    file_descriptor: fd,
                }) => {
                    tracing::debug!("- fd_read, fd={:?}", fd);
                    let fd = FdId::from_guest_fd(fd);
                    let guest_fd = GuestFd::lookup(fd).await.ok_or(types::Errno::Badf)?;

                    tracing::warn!("ignore poll_oneoff fd_read");
                    let mut buf = [0; 4096];
                    let n = guest_fd.read(&mut buf).await.unwrap();
                    return Ok(0);
                    //let mut buf = [0; 4096];
                    //guest_fd.read(&mut buf).await;
                    /*
                    let stream = {
                        let t = self.transact()?;
                        let desc = t.get_descriptor(file_descriptor)?;
                        match desc {
                            Descriptor::Stdin { stream, .. } => stream.borrowed(),
                            Descriptor::File(File { fd, position, .. }) => {
                                let pos = position.load(Ordering::Relaxed);
                                let fd = fd.borrowed();
                                drop(t);
                                self.as_wasi_impl().read_via_stream(fd, pos)?
                            }
                            // TODO: Support sockets
                            _ => return Err(types::Errno::Badf.into()),
                        }
                    };
                    streams::HostInputStream::subscribe(&mut self.as_io_impl(), stream)
                        .context("failed to call `subscribe` on `input-stream`")
                        .map_err(types::Error::trap)?
                    */
                }
                types::SubscriptionU::FdWrite(types::SubscriptionFdReadwrite {
                    file_descriptor: fd,
                }) => {
                    tracing::debug!("- poll_oneoff fd_write, fd={:?}", fd);
                    /*
                    let stream = {
                        let t = self.transact()?;
                        let desc = t.get_descriptor(file_descriptor)?;
                        match desc {
                            Descriptor::Stdout { stream, .. }
                            | Descriptor::Stderr { stream, .. } => stream.borrowed(),
                            Descriptor::File(File {
                                fd,
                                position,
                                append,
                                ..
                            }) => {
                                let fd = fd.borrowed();
                                let position = position.clone();
                                let append = *append;
                                drop(t);
                                if append {
                                    self.as_wasi_impl().append_via_stream(fd)?
                                } else {
                                    let pos = position.load(Ordering::Relaxed);
                                    self.as_wasi_impl().write_via_stream(fd, pos)?
                                }
                            }
                            // TODO: Support sockets
                            _ => return Err(types::Errno::Badf.into()),
                        }
                    };
                    streams::HostOutputStream::subscribe(&mut self.as_io_impl(), stream)
                        .context("failed to call `subscribe` on `output-stream`")
                        .map_err(types::Error::trap)?
                        */
                    todo!()
                }
            };
            pollables.push(p);
        }

        unimplemented!()
    }

    fn proc_exit(
        &mut self,
        _: &mut wiggle::GuestMemory<'_>,
        status: types::Exitcode,
    ) -> wiggle::anyhow::Error {
        tracing::debug!("wasip1 proc_exit: status={:?}", status);
        if status >= 126 {
            wiggle::anyhow::anyhow!("exit status {} is outside of [0..126)", status)
        } else {
            std::process::exit(status as i32)
        }
    }

    fn proc_raise(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        sig: types::Signal,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 proc_raise: sig={:?}", sig);
        unimplemented!()
    }

    fn sched_yield(&mut self, _: &mut wiggle::GuestMemory<'_>) -> Result<(), types::Error> {
        tracing::debug!("wasip1 sched_yield");
        // Do nothing. WASIp2 has not yet supported threading.
        // See https://github.com/WebAssembly/WASI/issues/582
        Ok(())
    }

    fn random_get(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        buf: wiggle::GuestPtr<u8>,
        buf_len: types::Size,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 random_get: buf={:?}, buf_len={:?}", buf, buf_len);
        let rand = self.get_random_bytes(buf_len.into());
        write_bytes(mem, buf, &rand)?;
        Ok(())
    }

    fn sock_accept(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        flags: types::Fdflags,
    ) -> Result<types::Fd, types::Error> {
        tracing::debug!("wasip1 sock_accept: fd={:?}, flags={:?}", fd, flags);
        todo!()
    }

    async fn sock_recv(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        sock: types::Fd,
        ri_data: types::IovecArray,
        ri_flags: types::Riflags,
    ) -> Result<(types::Size, types::Roflags), types::Error> {
        tracing::debug!(
            "wasip1 sock_recv: sock={:?}, ri_data={:?}, ri_flags={:?}",
            sock,
            ri_data,
            ri_flags
        );
        todo!()
    }

    async fn sock_send(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        sock: types::Fd,
        si_data: types::CiovecArray,
        si_flags: types::Siflags,
    ) -> Result<types::Size, types::Error> {
        tracing::debug!(
            "wasip1 sock_send: sock={:?}, si_data={:?}, si_flags={:?}",
            sock,
            si_data,
            si_flags
        );
        todo!()
    }

    async fn sock_shutdown(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        sock: types::Fd,
        how: types::Sdflags,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 sock_shutdown: sock={:?}, how={:?}", sock, how);
        let net = self.net.as_mut().unwrap();
        let fd = FdId::from_guest_fd(sock);
        let Some(guest_fd) = GuestFd::lookup(fd).await else {
            return Err(types::Errno::Badf.into());
        };
        let GuestFd::SpecialFd(special_fd) = guest_fd else {
            return Err(types::Errno::Notsock.into());
        };
        let special_fd = &mut *special_fd.get().lock().await;
        let SpecialFileType::Socket(socket) = &mut special_fd.ftype;

        net.socket_shutdown(socket)?;
        Ok(())
    }

    async fn sock_setsockopt(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        sock: types::Fd,
        level: types::SockOptLevel,
        name: types::SockOptSo,
        payload: GuestPtr<u8>,
        payload_len: types::Size,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 sock_setsockopt: sock={:?}, level={:?}, name={:?}, payload={:?}, payload_len={:?}", sock, level, name, payload, payload_len);
        let net = self.net.as_mut().unwrap();
        let fd = FdId::from_guest_fd(sock);
        let Some(guest_fd) = GuestFd::lookup(fd).await else {
            return Err(types::Errno::Badf.into());
        };
        let GuestFd::SpecialFd(special_fd) = guest_fd else {
            return Err(types::Errno::Notsock.into());
        };
        let special_fd = &mut *special_fd.get().lock().await;
        let SpecialFileType::Socket(socket) = &mut special_fd.ftype;

        // We do not check level because there is only one level in wasi_wasmedge_socket.
        assert_eq!(level, types::SockOptLevel::SolSocket);

        match name {
            types::SockOptSo::Keepalive => {
                // optval represents time in seconds to keep the connection alive.
                if payload_len != 4 {
                    return Err(types::Errno::Inval.into());
                }
                let ptr = GuestPtr::<i32>::new(payload.offset());
                let keepalive = mem.read(ptr)?;
                socket.set_keepalive(Some(keepalive));
            }
            _ => {
                todo!("unsupported sockopt: {:?}", name);
            }
        }

        Ok(())
    }

    fn sock_getsockopt(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        sock: types::Fd,
        level: types::SockOptLevel,
        name: types::SockOptSo,
        payload: GuestPtr<u8>,
        payload_len: types::Size,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 sock_getsockopt: sock={:?}, level={:?}, name={:?}, payload={:?}, payload_len={:?}", sock, level, name, payload, payload_len);
        todo!()
    }

    fn sock_getaddrinfo(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        node: wiggle::GuestPtr<str>,
        service: wiggle::GuestPtr<str>,
        hints: wiggle::GuestPtr<types::Addrinfo>,
        out_res: wiggle::GuestPtr<types::Addrinfo>,
        max_len: types::Size,
        out_res_len: wiggle::GuestPtr<types::Size>,
    ) -> Result<(), types::Error> {
        tracing::debug!("wasip1 sock_getaddrinfo: node={:?}, service={:?}, hints={:?}, out_res={:?}, max_len={:?}, out_res_len={:?}", node, service, hints, out_res, max_len, out_res_len);
        todo!();

        // We do not support getaddrinfo because it is complex and may introduce security issues, thus it is avoided in WASIp2.
        // https://github.com/WebAssembly/wasi-sockets

        // TODO: remove unwrap
        let mut node = read_string(mem, node)?;
        assert!(node.pop() == Some('\0'), "node must be null-terminated");
        let node_cstr = CString::new(node).unwrap();
        let mut service = read_string(mem, service)?;
        assert!(
            service.pop() == Some('\0'),
            "service must be null-terminated"
        );
        let service_cstr = CString::new(service).unwrap();

        tracing::warn!(
            "sock_getaddrinfo called with node: {}, service: {}, max_len: {}, out_res: {:?}",
            node_cstr.to_str().unwrap(),
            service_cstr.to_str().unwrap(),
            max_len,
            out_res,
        );

        let mut hint_vec = vec![];
        let mut ptr = hints.offset();
        while ptr != 0 {
            let hint = mem.read(GuestPtr::<types::Addrinfo>::new(ptr))?;
            ptr = hint.ai_next.offset();

            tracing::warn!("hint: {:?}", hint);

            let ai_canonname_ptr = hint.ai_canonname.as_array(hint.ai_canonname_len);
            let ai_cannonname = read_bytes(mem, ai_canonname_ptr).unwrap();
            let ai_canonname = CString::new(ai_cannonname).unwrap();

            hint_vec.push(types::Addrinfo {
                ai_flags: hint.ai_flags,
                ai_family: hint.ai_family,
                ai_socktype: hint.ai_socktype,
                ai_protocol: hint.ai_protocol,
                ai_addrlen: hint.ai_addrlen,
                ai_canonname: hint.ai_canonname,
                ai_canonname_len: hint.ai_canonname_len,
                ai_addr: hint.ai_addr,
                ai_next: hint.ai_next,
            });
        }

        /*
        // out_resにダミーデータをAddrInfoを書き込む
        let first_hint = hint_vec.first().unwrap();
        // addressは74.125.200.102をダミーとしてセットする
        let addr = [74, 125, 200, 102];

        let res = types::Addrinfo {
            ai_flags: first_hint.ai_flags,
            ai_family: types::AddressFamily::Inet4,
            ai_socktype: types::SockType::SockStream,
            ai_protocol: types::Protocol::IpprotoTcp,
            ai_addrlen: 16,                 // IPv4のアドレス長
            ai_canonname: GuestPtr::new(0), // キャノニカル名は設定しない
            ai_canonname_len: 0,
            ai_addr: GuestPtr::new(0), // アドレスは設定しない
            ai_next: GuestPtr::new(0), // 次のAddrInfoはなし
        };


        let res = &res;
        let res_bytes = unsafe {
            std::slice::from_raw_parts(
                res as *const _ as *const u8,
                std::mem::size_of::<types::Addrinfo>()
            )
        };
        let res_bytes_len = res_bytes.len() as types::Size;
        let ptr = GuestPtr::<[u8]>::new(out_res.base());
        mem.copy_from_slice(res_bytes,out_res.base())?;
        */

        mem.write(out_res_len, 0)?;

        Ok(())
    }

    async fn sock_open(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        af: types::AddressFamily,
        socktype: types::SockType,
        out_fd: wiggle::GuestPtr<types::Fd>,
    ) -> Result<(), types::Error> {
        tracing::debug!(
            "wasip1 sock_open: af={:?}, socktype={:?}, fd={:?}",
            af,
            socktype,
            out_fd
        );

        // fdについて調べてる人 (日本語)
        // https://qiita.com/Nanai10a/items/0bbd60bf8215c006f3e4

        // ここで0が来るが、これをそのまま使わないといけないらしい
        // path_openのみがFdを新しく作る
        // https://wasmlabs.dev/articles/php-dev-server-on-wasm/

        let net = self.net.as_mut().unwrap();
        let fd = FdId::new().await;
        let af = af.into();
        let socktype = socktype.into();
        let sockfd = net.socket_create(fd, af, socktype).await?;
        let guest_fd = types::Fd::from(sockfd.as_guest_fd());

        mem.write(out_fd, guest_fd)?;

        Ok(())
    }

    async fn sock_connect(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        addr: wiggle::GuestPtr<u8>,
        port: types::Size,
    ) -> Result<(), types::Error> {
        tracing::debug!(
            "wasip1 sock_connect: fd={:?}, addr={:?}, port={:?}",
            fd,
            addr,
            port
        );
        let net = self.net.as_mut().unwrap();
        let fd = FdId::from_guest_fd(fd);
        let Some(guest_fd) = GuestFd::lookup(fd).await else {
            return Err(types::Errno::Badf.into());
        };
        let GuestFd::SpecialFd(special_fd) = guest_fd else {
            return Err(types::Errno::Notsock.into());
        };
        let special_fd = &mut *special_fd.get().lock().await;
        let SpecialFileType::Socket(socket) = &mut special_fd.ftype;

        let addr = read_sock_addr_in(mem, addr)?;

        if port > u16::MAX as u32 {
            return Err(types::Errno::Inval.into());
        }

        socket.connect(&addr, port as u16)?;

        Ok(())
    }

    async fn sock_bind(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        addr: wiggle::GuestPtr<u8>,
        port: types::Size,
    ) -> Result<(), types::Error> {
        tracing::debug!(
            "wasip1 sock_bind: fd={:?}, addr={:?}, port={:?}",
            fd,
            addr,
            port
        );
        let net = self.net.as_mut().unwrap();
        let fd = FdId::from_guest_fd(fd);
        let Some(guest_fd) = GuestFd::lookup(fd).await else {
            return Err(types::Errno::Badf.into());
        };
        let GuestFd::SpecialFd(special_fd) = guest_fd else {
            return Err(types::Errno::Notsock.into());
        };
        let special_fd = &mut *special_fd.get().lock().await;
        let SpecialFileType::Socket(socket) = &mut special_fd.ftype;

        let addr = read_sock_addr_in(mem, addr)?;

        if port > u16::MAX as u32 {
            return Err(types::Errno::Inval.into());
        }

        socket.bind(&addr, port as u16)?;

        Ok(())
    }

    fn sock_getlocaladdr(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        addr: wiggle::GuestPtr<u8>,
        addr_family: wiggle::GuestPtr<types::AddressFamily>,
        port: wiggle::GuestPtr<u32>,
    ) -> Result<(), types::Error> {
        tracing::debug!(
            "wasip1 sock_getlocaladdr: fd={:?}, addr={:?}, addr_family={:?}, port={:?}",
            fd,
            addr,
            addr_family,
            port
        );
        todo!()
    }

    fn sock_getpeeraddr(
        &mut self,
        mem: &mut wiggle::GuestMemory<'_>,
        fd: types::Fd,
        addr: wiggle::GuestPtr<u8>,
        addr_family: wiggle::GuestPtr<types::AddressFamily>,
        port: wiggle::GuestPtr<u32>,
    ) -> Result<(), types::Error> {
        tracing::debug!(
            "wasip1 sock_getpeeraddr: fd={:?}, addr={:?}, addr_family={:?}, port={:?}",
            fd,
            addr,
            addr_family,
            port
        );
        todo!()
    }
}

impl wiggle::GuestErrorType for types::Errno {
    fn success() -> Self {
        Self::Success
    }
}

impl From<std::num::TryFromIntError> for types::Error {
    fn from(_: std::num::TryFromIntError) -> Self {
        types::Errno::Overflow.into()
    }
}

impl From<wiggle::GuestError> for types::Error {
    fn from(err: wiggle::GuestError) -> Self {
        use wiggle::GuestError::*;
        match err {
            InvalidFlagValue { .. } => types::Errno::Inval.into(),
            InvalidEnumValue { .. } => types::Errno::Inval.into(),
            // As per
            // https://github.com/WebAssembly/wasi/blob/main/legacy/tools/witx-docs.md#pointers
            //
            // > If a misaligned pointer is passed to a function, the function
            // > shall trap.
            // >
            // > If an out-of-bounds pointer is passed to a function and the
            // > function needs to dereference it, the function shall trap.
            //
            // so this turns OOB and misalignment errors into traps.
            PtrOverflow { .. } | PtrOutOfBounds { .. } | PtrNotAligned { .. } => {
                types::Error::trap(err.into())
            }
            PtrBorrowed { .. } => types::Errno::Fault.into(),
            InvalidUtf8 { .. } => types::Errno::Ilseq.into(),
            TryFromIntError { .. } => types::Errno::Overflow.into(),
            SliceLengthsDiffer { .. } => types::Errno::Fault.into(),
            BorrowCheckerOutOfHandles { .. } => types::Errno::Fault.into(),
            InFunc { err, .. } => types::Error::from(*err),
        }
    }
}

impl From<FsErrorCode> for types::Error {
    fn from(err: FsErrorCode) -> Self {
        match err {
            FsErrorCode::Access => types::Errno::Acces.into(),
            FsErrorCode::Already => types::Errno::Already.into(),
            FsErrorCode::BadDiscriptor => types::Errno::Badf.into(),
            FsErrorCode::WouldBlock => types::Errno::Again.into(),
            FsErrorCode::Notdir => types::Errno::Notdir.into(),
            FsErrorCode::NoEntry => types::Errno::Noent.into(),
            FsErrorCode::Nametoolong => types::Errno::Nametoolong.into(),
            FsErrorCode::InProgress => types::Errno::Again.into(),
            FsErrorCode::Interrupted => types::Errno::Again.into(),
            FsErrorCode::InvalidArgument => types::Errno::Inval.into(),
            FsErrorCode::Io => types::Errno::Io.into(),
            _ => todo!("{:?}", err),
        }
    }
}

impl From<WalkError> for types::Error {
    fn from(err: WalkError) -> Self {
        match err {
            WalkError::ComponentDoesNotExist => types::Errno::Noent.into(),
            WalkError::ComponentIsSymLink => types::Errno::Noent.into(),
        }
    }
}

impl From<NetErrorCode> for types::Error {
    fn from(err: NetErrorCode) -> Self {
        match err {
            NetErrorCode::Unknown => types::Errno::Io.into(),
            NetErrorCode::AccessDenied => types::Errno::Acces.into(),
            NetErrorCode::NotSupported => types::Errno::Notsup.into(),
            NetErrorCode::OutOfMemory => types::Errno::Nomem.into(),
            NetErrorCode::ConcurrencyConflict => types::Errno::Again.into(),
            NetErrorCode::InvalidArgument => types::Errno::Inval.into(),
            NetErrorCode::Timeout => types::Errno::Timedout.into(),
            NetErrorCode::NotInProgress => types::Errno::Inval.into(),
            NetErrorCode::WouldBlock => types::Errno::Again.into(),
            // OK?
            NetErrorCode::InvalidState => types::Errno::Notconn.into(),
            NetErrorCode::NewSocketLimit => types::Errno::Mfile.into(),
            NetErrorCode::AddressNotBindable => types::Errno::Inval.into(),
            NetErrorCode::AddressInUse => types::Errno::Addrinuse.into(),
            NetErrorCode::RemoteUnreachable => types::Errno::Hostunreach.into(),
            NetErrorCode::ConnectionRefused => types::Errno::Connrefused.into(),
            NetErrorCode::ConnectionReset => types::Errno::Connreset.into(),
            NetErrorCode::ConnectionAborted => types::Errno::Connaborted.into(),
            NetErrorCode::DatagramTooLarge => types::Errno::Msgsize.into(),
            NetErrorCode::NameUnresolvable => types::Errno::Noent.into(),
            NetErrorCode::TemporaryResolverFailure => types::Errno::Again.into(),
            NetErrorCode::PermanentResolverFailure => types::Errno::Noent.into(),
        }
    }
}

// Returns the first non-empty buffer in `ciovs` or a single empty buffer if
// they're all empty.
fn first_non_empty_ciovec(
    memory: &wiggle::GuestMemory<'_>,
    ciovs: types::CiovecArray,
) -> Result<wiggle::GuestPtr<[u8]>> {
    for iov in ciovs.iter() {
        let iov = memory.read(iov?)?;
        if iov.buf_len == 0 {
            continue;
        }
        return Ok(iov.buf.as_array(iov.buf_len));
    }
    Ok(wiggle::GuestPtr::new((0, 0)))
}

// Returns the first non-empty buffer in `iovs` or a single empty buffer if
// they're all empty.
fn first_non_empty_iovec(
    memory: &wiggle::GuestMemory<'_>,
    iovs: types::IovecArray,
) -> Result<wiggle::GuestPtr<[u8]>> {
    for iov in iovs.iter() {
        let iov = memory.read(iov?)?;
        if iov.buf_len == 0 {
            continue;
        }
        return Ok(iov.buf.as_array(iov.buf_len));
    }
    Ok(wiggle::GuestPtr::new((0, 0)))
}

fn write_bytes(
    memory: &mut GuestMemory<'_>,
    ptr: GuestPtr<u8>,
    buf: &[u8],
) -> Result<GuestPtr<u8>, types::Error> {
    // NOTE: legacy implementation always returns Inval errno

    let len = u32::try_from(buf.len())?;

    memory.copy_from_slice(buf, ptr.as_array(len))?;
    let next = ptr.add(len)?;
    Ok(next)
}

fn write_byte(memory: &mut GuestMemory<'_>, ptr: GuestPtr<u8>, byte: u8) -> Result<GuestPtr<u8>> {
    memory.write(ptr, byte)?;
    let next = ptr.add(1)?;
    Ok(next)
}

fn read_string<'a>(memory: &'a GuestMemory<'_>, ptr: GuestPtr<str>) -> Result<String> {
    Ok(memory.as_cow_str(ptr)?.into_owned())
}

fn read_bytes(memory: &mut GuestMemory<'_>, ptr: GuestPtr<[u8]>) -> Result<Vec<u8>> {
    let buf = memory.as_slice(ptr)?;
    if let Some(buf) = buf {
        Ok(buf.to_vec())
    } else {
        Err(types::Error::trap(
            wiggle::GuestError::PtrOutOfBounds(wiggle::Region {
                start: ptr.offset_base(),
                len: ptr.len(),
            })
            .into(),
        ))
    }
}

fn read_bytes_from_ptr(
    memory: &mut GuestMemory<'_>,
    ptr: GuestPtr<u8>,
    len: u32,
) -> Result<Vec<u8>> {
    let ptr = ptr.as_array(len);
    let buf = memory.as_slice(ptr)?;
    if let Some(buf) = buf {
        Ok(buf.to_vec())
    } else {
        Err(types::Error::trap(
            wiggle::GuestError::PtrOutOfBounds(wiggle::Region {
                start: ptr.offset_base(),
                len: len,
            })
            .into(),
        ))
    }
}

/// Read address of wasmedge_wasi_socket's addrin struct from a pointer.
fn read_sock_addr_in(mem: &mut GuestMemory<'_>, addr: GuestPtr<u8>) -> Result<Vec<u8>> {
    // struct wasi_address{
    //  char* buf;
    //  size_t buf_len;
    // }
    // https://github.com/second-state/wasmedge_wasi_socket/blob/2bfe3f26248da6c07a29b30604be7554ca55e64b/src/socket.rs#L957-L959

    let addr_len_ptr = GuestPtr::<u32>::new(addr.offset() + 4);
    let addr_len = mem.read(addr_len_ptr)?;

    let addr_ptr_ptr = GuestPtr::<GuestPtr<u8>>::new(addr.offset());
    let addr_ptr = mem.read(addr_ptr_ptr)?;
    let addr_ptr = addr_ptr.as_array(addr_len);
    let addr = read_bytes(mem, addr_ptr)?;

    // TODO: remove this
    if addr_len == 4 {
        // print IPv4 address
        tracing::info!("addr_in: {}.{}.{}.{}", addr[0], addr[1], addr[2], addr[3]);
    } else if addr_len == 16 {
        todo!()
    }

    Ok(addr)
}

impl From<DescriptorStat> for types::Fdstat {
    fn from(stat: DescriptorStat) -> Self {
        types::Fdstat {
            fs_filetype: stat.ty.into(),
            // TODO:
            fs_rights_base: types::Rights::all(),
            // TODO:
            fs_rights_inheriting: types::Rights::all(),
            // TODO:
            fs_flags: types::Fdflags::empty(),
        }
    }
}

impl From<DescriptorType> for types::Filetype {
    fn from(t: DescriptorType) -> Self {
        match t {
            DescriptorType::RegularFile => types::Filetype::RegularFile,
            DescriptorType::Directory => types::Filetype::Directory,
            DescriptorType::SymbolicLink => types::Filetype::SymbolicLink,
            DescriptorType::CharacterDevice => types::Filetype::CharacterDevice,
            DescriptorType::BlockDevice => types::Filetype::BlockDevice,
            DescriptorType::Fifo => types::Filetype::SocketStream,
            DescriptorType::Socket => types::Filetype::SocketDgram,
            DescriptorType::Unknown => types::Filetype::Unknown,
        }
    }
}

impl From<types::Oflags> for file::OpenFlags {
    fn from(val: types::Oflags) -> Self {
        let mut f = OpenFlags::empty();
        if val.contains(types::Oflags::CREAT) {
            f |= OpenFlags::CREATE;
        }
        if val.contains(types::Oflags::DIRECTORY) {
            f |= OpenFlags::DIRECTIORY;
        }
        if val.contains(types::Oflags::EXCL) {
            f |= OpenFlags::EXCLUSIVE;
        }
        if val.contains(types::Oflags::TRUNC) {
            f |= OpenFlags::TRUNCATE;
        }
        f
    }
}

impl Into<DescriptorFlags> for types::Fdflags {
    fn into(self) -> DescriptorFlags {
        let mut flags = DescriptorFlags::empty();
        if self.contains(types::Fdflags::APPEND) {
            // TODO:
        }
        if self.contains(types::Fdflags::DSYNC) {
            flags |= DescriptorFlags::DATA_INTRGRITY_SYNC;
        }
        if self.contains(types::Fdflags::NONBLOCK) {
            // TODO:
        }
        if self.contains(types::Fdflags::RSYNC) {
            // TODO: correct?
            flags |= DescriptorFlags::FILE_INTEGRITY_SYNC;
        }
        if self.contains(types::Fdflags::SYNC) {
            // TODO: correct?
            flags |= DescriptorFlags::REQUESTED_WRITE_SYNC;
        }
        flags
    }
}

impl Into<Lookupflags> for types::Lookupflags {
    fn into(self) -> Lookupflags {
        let mut flags = Lookupflags::empty();
        if self.contains(types::Lookupflags::SYMLINK_FOLLOW) {
            flags |= Lookupflags::SYMLINK_FOLLOW;
        }
        flags
    }
}

impl From<FdId> for types::Fd {
    fn from(fd: FdId) -> Self {
        types::Fd::from(fd.as_guest_fd())
    }
}

impl Into<FdId> for types::Fd {
    fn into(self) -> FdId {
        FdId::from_guest_fd(self)
    }
}

impl Into<socket::SocketType> for types::SockType {
    fn into(self) -> socket::SocketType {
        match self {
            types::SockType::SockStream => socket::SocketType::Stream,
            types::SockType::SockDgram => socket::SocketType::Datagram,
            types::SockType::SockAny => {
                tracing::debug!("wasip1 SocketType::SockAny conversion: {:?}", self);
                todo!()
            }
        }
    }
}

impl Into<socket::AddressFamily> for types::AddressFamily {
    fn into(self) -> socket::AddressFamily {
        match self {
            types::AddressFamily::Inet4 => socket::AddressFamily::Inet4,
            types::AddressFamily::Inet6 => socket::AddressFamily::Inet6,
            types::AddressFamily::Unspec => todo!(),
        }
    }
}
