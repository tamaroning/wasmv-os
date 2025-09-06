use std::io::Result;

#[cfg(target_os = "macos")]
extern "C" {
    fn open_utun(num: u64) -> i32;
}

#[cfg(target_os = "macos")]
/// Create a new utun device
pub fn create_tun() -> Result<(i32, String)> {
    // FIXME: non-blocking modeにしてもブロックされる
    // Claude曰く、UdpSocketではなく、
    // tokio::net::UdpSocketは使えません
    // 代わりにtokio::net::unix::AsyncFdまたはtokio::fs::Fileを使う必要があります

    for utun_n in 0..255 {
        let fd = unsafe { open_utun(utun_n) };
        if fd < 0 {
            continue;
        }
        let name = format!("utun{}", utun_n);
        return Ok((fd, name));
    }
    Err(std::io::Error::last_os_error())
}

#[cfg(target_os = "linux")]
extern "C" {
    fn open_tun(dev_name: *const std::ffi::c_char) -> i32;
}

#[cfg(target_os = "linux")]
/// Create a new tun device
pub fn create_tun() -> Result<(i32, String)> {
    use std::ffi::{c_char, CString};

    for tun_n in 0..255 {
        let name = format!("tun{}", tun_n);
        let cname = CString::new(name.clone()).unwrap();
        let fd = unsafe { open_tun(cname.as_ptr() as *const c_char) };
        if fd < 0 {
            continue;
        }
        return Ok((fd, name));
    }
    Err(std::io::Error::last_os_error())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::process::Command;

    fn get_interfaces() -> String {
        let output = Command::new("ifconfig")
            .arg("-l")
            .output()
            .expect("failed to execute ifconfig");
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn it_works() {
        let iflist_before = get_interfaces();
        let res = crate::create_tun();
        assert!(res.is_ok());
        let (_, if_name) = res.unwrap();
        let iflist_after = get_interfaces();
        assert!(!iflist_before.contains(&if_name));
        assert!(iflist_after.contains(&if_name));
    }
}
