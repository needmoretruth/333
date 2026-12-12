//! The clock without a computer: SNTP from the time servers the computer put
//! in with the Wi-Fi (`n333_zero::settings::Wifi::time`).
//!
//! The chip keeps no clock through a power cut, and a node needs Unix time to
//! know its epoch. A board on Wi-Fi asks each server in turn until one answers,
//! then again every six hours so its timer's drift stays well under a second.
//! A server named by a host name is looked up only by a build that may dial
//! beyond the local network: the lab build takes addresses of a local network
//! only, as it does for nodes (`n333_zero::lab::allowed`).

use crate::net::{Event, Hub};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::net::{IpAddr, SocketAddr};
use embassy_net::udp::{PacketMetadata, UdpSocket};
use embassy_net::{IpAddress, Stack};
use embassy_sync::blocking_mutex::raw::NoopRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant, Timer, with_timeout};
use esp_println::println;
use sntpc::{NtpContext, NtpTimestampGenerator, get_time};
use sntpc_net_embassy::UdpSocketWrapper;

/// How often the time is asked again once it is known.
const AGAIN: Duration = Duration::from_secs(6 * 3600);
/// How long to wait before trying the list again when none answered.
const RETRY: Duration = Duration::from_secs(30);
/// How long one server has to answer.
const ANSWER: Duration = Duration::from_secs(5);
/// A time before this firmware was built: what the request carries before the
/// board knows better, so the answer's 32-bit seconds land in the right era.
const FLOOR: u64 = 1_764_547_200;

/// The request's own timestamp: the chip's timer from [`FLOOR`].
#[derive(Clone, Copy, Default)]
struct Since {
    us: u64,
}

impl NtpTimestampGenerator for Since {
    fn init(&mut self) {
        self.us = Instant::now().as_micros();
    }

    fn timestamp_sec(&self) -> u64 {
        FLOOR + self.us / 1_000_000
    }

    fn timestamp_subsec_micros(&self) -> u32 {
        u32::try_from(self.us % 1_000_000).unwrap_or(0)
    }
}

/// The address of `server` (`host:port`) as this build may ask it.
async fn resolve(stack: Stack<'static>, server: &str) -> Option<SocketAddr> {
    if let Ok(a) = server.parse::<SocketAddr>() {
        return n333_zero::lab::allowed(server).then_some(a);
    }
    if cfg!(feature = "lab") {
        return None;
    }
    let (host, port) = server.rsplit_once(':')?;
    let port = port.parse().ok()?;
    let found = stack.dns_query(host, embassy_net::dns::DnsQueryType::A).await.ok()?;
    found.into_iter().map(|IpAddress::Ipv4(v4)| SocketAddr::new(IpAddr::V4(v4), port)).next()
}

/// Asks the servers for the time until one answers, and again every six hours.
#[embassy_executor::task]
pub async fn keep_time(stack: Stack<'static>, servers: Vec<String>, hub: Rc<RefCell<Hub>>, wake: Rc<Signal<NoopRawMutex, ()>>) {
    let (mut rx_meta, mut tx_meta) = ([PacketMetadata::EMPTY; 2], [PacketMetadata::EMPTY; 2]);
    let (mut rx, mut tx) = (vec![0u8; 256], vec![0u8; 256]);
    let mut socket = UdpSocket::new(stack, &mut rx_meta, &mut rx, &mut tx_meta, &mut tx);
    if socket.bind(0).is_err() {
        return println!("zero: no socket for the time");
    }
    let socket = UdpSocketWrapper::new(socket);
    loop {
        stack.wait_config_up().await;
        let mut got = false;
        for server in &servers {
            let Some(addr) = resolve(stack, server).await else {
                println!("zero: time server {server} is not one this build asks");
                continue;
            };
            match with_timeout(ANSWER, get_time(addr, &socket, NtpContext::new(Since::default()))).await {
                Ok(Ok(t)) => {
                    hub.borrow_mut().push(Event::Time(t.sec(), server.clone()));
                    wake.signal(());
                    got = true;
                    break;
                }
                _ => println!("zero: time server {server} did not answer"),
            }
        }
        Timer::after(if got { AGAIN } else { RETRY }).await;
    }
}
