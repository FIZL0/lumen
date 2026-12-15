//! Finding Hosts on the LAN through the system's Bonjour (DNS-SD) service, for iOS.
//!
//! Since iOS 14 an app may only open multicast sockets with Apple's restricted multicast entitlement, so the
//! mdns-sd crate (which sends and listens on 224.0.0.251 itself) finds nothing there. Bonjour asks the
//! system's mDNSResponder instead, which needs only the `_nvstream._tcp` entry in the app's
//! `NSBonjourServices` (and the person's Local Network permission). Moonlight does the same.
//!
//! [`Browser`] is the small trait over the platform's browser; [`DnsSd`] (Apple only) is the one built on
//! `DNSServiceBrowse`, `DNSServiceResolve` and `DNSServiceGetAddrInfo` from libSystem. Its answers become the
//! same [`Candidate`]s as mDNS on other platforms ([`Source::Mdns`]).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;

use crate::discover::{Candidate, Source};

/// The DNS-SD service type Hosts announce, as Bonjour names it (no domain).
pub const BONJOUR_SERVICE: &str = "_nvstream._tcp";

/// One announced service, resolved: its instance name, the host it runs on and its addresses.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BonjourService {
    /// The instance name (usually the Host's name), unescaped.
    pub instance: String,
    /// The target host name (`desk.local.`).
    pub host_target: String,
    /// The service port, in host byte order.
    pub port: u16,
    /// The target's addresses, as found.
    pub addresses: Vec<IpAddr>,
}

/// A platform's DNS-SD browser.
pub trait Browser {
    /// Browse for `service_type` for `wait`, resolving each instance found, and return the ones that
    /// resolved to at least one address by then.
    fn browse(&self, service_type: &str, wait: Duration) -> Result<Vec<BonjourService>, String>;
}

/// One candidate per usable address of each service, in the order found: IPv4 first within a service,
/// link-local IPv6 skipped (a URL here cannot carry its scope), a repeated address and port kept once.
pub fn candidates(services: &[BonjourService]) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();
    for service in services {
        let mut addrs = service.addresses.clone();
        addrs.sort_by_key(|a| !a.is_ipv4());
        for addr in addrs {
            if matches!(addr, IpAddr::V6(v6) if v6.is_unicast_link_local()) {
                continue;
            }
            let address = addr.to_string();
            if out.iter().any(|c| c.address == address && c.port == service.port) {
                continue;
            }
            let label = Some(service.instance.clone()).filter(|l| !l.is_empty());
            out.push(Candidate { address, port: service.port, source: Source::Mdns, label });
        }
    }
    out
}

/// Browse with `browser` on a blocking thread and turn the answers into candidates.
pub async fn bonjour_candidates<B: Browser + Send + 'static>(
    browser: B,
    wait: Duration,
) -> Result<Vec<Candidate>, String> {
    let services = tokio::task::spawn_blocking(move || browser.browse(BONJOUR_SERVICE, wait))
        .await
        .map_err(|e| e.to_string())??;
    Ok(candidates(&services))
}

/// `AF_INET` and `AF_INET6` in the BSD socket API (Apple's values).
const BSD_AF_INET: u8 = 2;
const BSD_AF_INET6: u8 = 30;

/// The address in a BSD `sockaddr` (`sa_len`, `sa_family`, then `sockaddr_in` or `sockaddr_in6`), as
/// `DNSServiceGetAddrInfo` hands it over. `None` for another family or a short buffer.
pub fn bsd_sockaddr_ip(sockaddr: &[u8]) -> Option<IpAddr> {
    match *sockaddr.get(1)? {
        // sockaddr_in: len, family, port (2), address (4).
        BSD_AF_INET => {
            let b: [u8; 4] = sockaddr.get(4..8)?.try_into().ok()?;
            Some(IpAddr::V4(Ipv4Addr::from(b)))
        }
        // sockaddr_in6: len, family, port (2), flow info (4), address (16), scope (4).
        BSD_AF_INET6 => {
            let b: [u8; 16] = sockaddr.get(8..24)?.try_into().ok()?;
            Some(IpAddr::V6(Ipv6Addr::from(b)))
        }
        _ => None,
    }
}

/// Bonjour through libSystem's DNS-SD API (iOS and macOS).
#[cfg(target_vendor = "apple")]
#[derive(Clone, Copy, Debug, Default)]
pub struct DnsSd;

#[cfg(target_vendor = "apple")]
impl Browser for DnsSd {
    fn browse(&self, service_type: &str, wait: Duration) -> Result<Vec<BonjourService>, String> {
        dnssd::browse(service_type, wait)
    }
}

#[cfg(target_vendor = "apple")]
mod dnssd {
    //! One thread, one `poll` loop over every open DNS-SD operation until the deadline. The callbacks run
    //! inside `DNSServiceProcessResult` on this thread and write into boxed state owned by the loop.

    use std::ffi::{CStr, CString, c_char, c_int, c_short, c_uint, c_void};
    use std::net::IpAddr;
    use std::time::{Duration, Instant};

    use super::{BonjourService, bsd_sockaddr_ip};

    type ServiceRef = *mut c_void;
    type ErrorType = i32;

    const FLAGS_ADD: u32 = 0x2;
    const PROTOCOL_IPV4: u32 = 0x1;
    const PROTOCOL_IPV6: u32 = 0x2;
    const POLLIN: c_short = 0x1;

    #[repr(C)]
    struct PollFd {
        fd: c_int,
        events: c_short,
        revents: c_short,
    }

    type BrowseReply = extern "C" fn(
        ServiceRef,
        u32,
        u32,
        ErrorType,
        *const c_char,
        *const c_char,
        *const c_char,
        *mut c_void,
    );
    type ResolveReply = extern "C" fn(
        ServiceRef,
        u32,
        u32,
        ErrorType,
        *const c_char,
        *const c_char,
        u16,
        u16,
        *const u8,
        *mut c_void,
    );
    type AddrInfoReply = extern "C" fn(ServiceRef, u32, u32, ErrorType, *const c_char, *const u8, u32, *mut c_void);

    unsafe extern "C" {
        fn DNSServiceBrowse(
            sd_ref: *mut ServiceRef,
            flags: u32,
            interface: u32,
            regtype: *const c_char,
            domain: *const c_char,
            callback: BrowseReply,
            context: *mut c_void,
        ) -> ErrorType;
        fn DNSServiceResolve(
            sd_ref: *mut ServiceRef,
            flags: u32,
            interface: u32,
            name: *const c_char,
            regtype: *const c_char,
            domain: *const c_char,
            callback: ResolveReply,
            context: *mut c_void,
        ) -> ErrorType;
        fn DNSServiceGetAddrInfo(
            sd_ref: *mut ServiceRef,
            flags: u32,
            interface: u32,
            protocol: u32,
            hostname: *const c_char,
            callback: AddrInfoReply,
            context: *mut c_void,
        ) -> ErrorType;
        fn DNSServiceRefSockFD(sd_ref: ServiceRef) -> c_int;
        fn DNSServiceProcessResult(sd_ref: ServiceRef) -> ErrorType;
        fn DNSServiceRefDeallocate(sd_ref: ServiceRef);
        fn poll(fds: *mut PollFd, nfds: c_uint, timeout: c_int) -> c_int;
    }

    /// An open operation, closed on drop.
    struct Op(ServiceRef);

    impl Drop for Op {
        fn drop(&mut self) {
            // SAFETY: the ref came from a successful DNSService* call and is deallocated once, here.
            unsafe { DNSServiceRefDeallocate(self.0) }
        }
    }

    /// An instance the browse found.
    struct Found {
        name: CString,
        regtype: CString,
        domain: CString,
        interface: u32,
    }

    /// What one resolve and address lookup learnt.
    #[derive(Default)]
    struct Answer {
        host: Option<CString>,
        port: u16,
        interface: u32,
        addresses: Vec<IpAddr>,
    }

    struct Instance {
        found: Found,
        answer: Box<Answer>,
        resolve: Option<Op>,
        lookup: Option<Op>,
    }

    fn c_str(p: *const c_char) -> Option<CString> {
        // SAFETY: DNS-SD passes NUL-terminated strings, valid for the callback's duration.
        (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_owned())
    }

    extern "C" fn on_browse(
        _: ServiceRef,
        flags: u32,
        interface: u32,
        error: ErrorType,
        name: *const c_char,
        regtype: *const c_char,
        domain: *const c_char,
        context: *mut c_void,
    ) {
        if error != 0 || flags & FLAGS_ADD == 0 {
            return;
        }
        // SAFETY: context is the loop's `Vec<Found>`, alive and not otherwise borrowed during the call.
        let found = unsafe { &mut *(context as *mut Vec<Found>) };
        if let (Some(name), Some(regtype), Some(domain)) = (c_str(name), c_str(regtype), c_str(domain)) {
            found.push(Found { name, regtype, domain, interface });
        }
    }

    extern "C" fn on_resolve(
        _: ServiceRef,
        _flags: u32,
        interface: u32,
        error: ErrorType,
        _fullname: *const c_char,
        host: *const c_char,
        port_network_order: u16,
        _txt_len: u16,
        _txt: *const u8,
        context: *mut c_void,
    ) {
        if error != 0 {
            return;
        }
        // SAFETY: context is the instance's boxed `Answer`, alive and not otherwise borrowed during the call.
        let answer = unsafe { &mut *(context as *mut Answer) };
        if answer.host.is_none() {
            answer.host = c_str(host);
            answer.port = u16::from_be(port_network_order);
            answer.interface = interface;
        }
    }

    extern "C" fn on_address(
        _: ServiceRef,
        flags: u32,
        _interface: u32,
        error: ErrorType,
        _host: *const c_char,
        address: *const u8,
        _ttl: u32,
        context: *mut c_void,
    ) {
        if error != 0 || flags & FLAGS_ADD == 0 || address.is_null() {
            return;
        }
        // SAFETY: a BSD sockaddr starts with its own length; it is at least 2 bytes long.
        let len = (unsafe { *address } as usize).clamp(2, 128);
        let bytes = unsafe { std::slice::from_raw_parts(address, len) };
        // SAFETY: as in on_resolve.
        let answer = unsafe { &mut *(context as *mut Answer) };
        if let Some(ip) = bsd_sockaddr_ip(bytes)
            && !answer.addresses.contains(&ip)
        {
            answer.addresses.push(ip);
        }
    }

    enum Which {
        Browse,
        Resolve(usize),
        Lookup(usize),
    }

    pub(super) fn browse(service_type: &str, wait: Duration) -> Result<Vec<BonjourService>, String> {
        let deadline = Instant::now() + wait;
        let regtype = CString::new(service_type).map_err(|e| e.to_string())?;
        let domain = c"local.";
        let mut found: Box<Vec<Found>> = Box::default();
        let mut sd_ref: ServiceRef = std::ptr::null_mut();
        // SAFETY: the out-pointer and strings are valid; the context outlives the operation (dropped first).
        let err = unsafe {
            DNSServiceBrowse(
                &mut sd_ref,
                0,
                0,
                regtype.as_ptr(),
                domain.as_ptr(),
                on_browse,
                &mut *found as *mut Vec<Found> as *mut c_void,
            )
        };
        if err != 0 {
            return Err(format!("DNSServiceBrowse failed: {err}"));
        }
        let browse_op = Op(sd_ref);
        let mut instances: Vec<Instance> = Vec::new();

        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            // Start a resolve for each instance found since the last turn (once per name).
            for f in found.drain(..) {
                if instances.iter().any(|i| i.found.name == f.name && i.found.domain == f.domain) {
                    continue;
                }
                let mut answer: Box<Answer> = Box::default();
                let mut r: ServiceRef = std::ptr::null_mut();
                // SAFETY: as for the browse; the boxed answer outlives the resolve (both owned by Instance,
                // and callbacks only run inside DNSServiceProcessResult below).
                let err = unsafe {
                    DNSServiceResolve(
                        &mut r,
                        0,
                        f.interface,
                        f.name.as_ptr(),
                        f.regtype.as_ptr(),
                        f.domain.as_ptr(),
                        on_resolve,
                        &mut *answer as *mut Answer as *mut c_void,
                    )
                };
                let resolve = (err == 0).then_some(Op(r));
                instances.push(Instance { found: f, answer, resolve, lookup: None });
            }
            // A resolved instance: stop resolving, look up its host's addresses.
            for inst in &mut instances {
                if inst.resolve.is_some() && inst.answer.host.is_some() && inst.lookup.is_none() {
                    inst.resolve = None;
                    let host = inst.answer.host.clone().unwrap_or_default();
                    let mut r: ServiceRef = std::ptr::null_mut();
                    // SAFETY: as for the resolve.
                    let err = unsafe {
                        DNSServiceGetAddrInfo(
                            &mut r,
                            0,
                            inst.answer.interface,
                            PROTOCOL_IPV4 | PROTOCOL_IPV6,
                            host.as_ptr(),
                            on_address,
                            &mut *inst.answer as *mut Answer as *mut c_void,
                        )
                    };
                    if err == 0 {
                        inst.lookup = Some(Op(r));
                    }
                }
            }

            let mut which = vec![Which::Browse];
            // SAFETY: each ref is open.
            let mut fds = vec![PollFd { fd: unsafe { DNSServiceRefSockFD(browse_op.0) }, events: POLLIN, revents: 0 }];
            for (i, inst) in instances.iter().enumerate() {
                for (op, w) in [(&inst.resolve, Which::Resolve(i)), (&inst.lookup, Which::Lookup(i))] {
                    if let Some(op) = op {
                        which.push(w);
                        fds.push(PollFd { fd: unsafe { DNSServiceRefSockFD(op.0) }, events: POLLIN, revents: 0 });
                    }
                }
            }
            let ms = left.as_millis().clamp(1, c_int::MAX as u128) as c_int;
            // SAFETY: fds is a valid array of fds.len() entries.
            let ready = unsafe { poll(fds.as_mut_ptr(), fds.len() as c_uint, ms) };
            if ready < 0 {
                let e = std::io::Error::last_os_error();
                if e.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(format!("poll failed: {e}"));
            }
            for (fd, w) in fds.iter().zip(which) {
                if fd.revents == 0 {
                    continue;
                }
                let op = match w {
                    Which::Browse => Some(browse_op.0),
                    Which::Resolve(i) => instances[i].resolve.as_ref().map(|o| o.0),
                    Which::Lookup(i) => instances[i].lookup.as_ref().map(|o| o.0),
                };
                let Some(op) = op else { continue };
                // SAFETY: the ref is open; its callback writes only into state this loop owns.
                let err = unsafe { DNSServiceProcessResult(op) };
                if err != 0 {
                    match w {
                        Which::Browse => return Err(format!("DNSServiceProcessResult failed: {err}")),
                        Which::Resolve(i) => instances[i].resolve = None,
                        Which::Lookup(i) => instances[i].lookup = None,
                    }
                }
            }
        }
        // Close every operation before its state goes.
        drop(browse_op);
        Ok(instances
            .into_iter()
            .filter_map(|mut inst| {
                inst.resolve = None;
                inst.lookup = None;
                let answer = *inst.answer;
                (!answer.addresses.is_empty()).then(|| BonjourService {
                    instance: inst.found.name.to_string_lossy().into_owned(),
                    host_target: answer.host.map(|h| h.to_string_lossy().into_owned()).unwrap_or_default(),
                    port: answer.port,
                    addresses: answer.addresses,
                })
            })
            .collect())
    }
}
