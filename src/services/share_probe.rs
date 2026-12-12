use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::util::{is_unc, share_host};

pub fn can_reach(share: &str) -> bool {
    if !is_unc(share) {
        return true;
    }
    let host = share_host(share);
    if host.is_empty() {
        return false;
    }
    probe_host(&host)
}

fn probe_host(host: &str) -> bool {
    let host = host.to_string();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let ok = host_answers(&host);
        let _ = tx.send(ok);
    });
    rx.recv_timeout(Duration::from_secs(3)).unwrap_or(false)
}

fn host_answers(host: &str) -> bool {
    let Ok(addrs) = format!("{host}:445").to_socket_addrs() else {
        return false;
    };
    for addr in addrs {
        if TcpStream::connect_timeout(&addr, Duration::from_secs(2)).is_ok() {
            return true;
        }
    }
    false
}
