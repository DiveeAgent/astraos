//! The connections in use, and how each gets its address and asks for names:
//! by itself, or as it is written here. NetworkManager keeps it.
use crate::host::run;
use serde_json::{json, Value};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// A line of `nmcli -t`: parts between colons, "\:" is one of them.
fn parts(l: &str) -> Vec<String> { let mut v = vec![String::new()]; let mut c = l.chars(); while let Some(x) = c.next() { match x { '\\' => if let Some(y) = c.next() { v.last_mut().unwrap().push(y); }, ':' => v.push(String::new()), _ => v.last_mut().unwrap().push(x) } } v }
/// "KEY[2]:value" in many lines: all values of KEY.
fn all(t: &str, k: &str) -> Vec<String> { t.lines().filter_map(|l| { let (a, b) = l.split_once(':')?; (a == k || a.strip_prefix(k).is_some_and(|r| r.starts_with('['))).then(|| b.replace("\\:", ":").trim().to_string()) }).filter(|v| !v.is_empty() && v != "--").collect() }
fn list(s: &str) -> Vec<String> { s.split([',', ' ', ';', '|']).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect() }
const OF: &str = "ipv4.method,ipv4.addresses,ipv4.gateway,ipv4.dns,ipv6.dns,ipv6.method,802-11-wireless.cloned-mac-address";

pub fn look() -> Value {
    let mut o = vec![]; for l in run("nmcli", &["-t", "-f", "NAME,UUID,TYPE,DEVICE", "con", "show", "--active"]).lines() {
        let p = parts(l); if p.len() < 4 || !(p[2].contains("wireless") || p[2].contains("ethernet") || p[2] == "gsm" || p[2] == "vpn" || p[2] == "wireguard" || p[2] == "bluetooth") { continue; }
        let d = run("nmcli", &["-t", "-f", "GENERAL,CAPABILITIES,IP4,IP6", "dev", "show", &p[3]]); let g = run("nmcli", &["-g", OF, "con", "show", &p[1]]).replace("\\:", ":"); let g: Vec<&str> = g.split('\n').collect(); let at = |i: usize| g.get(i).copied().unwrap_or("").trim(); let one = |k: &str| all(&d, k).into_iter().next().unwrap_or_default();
        let (ip, net) = at(1).split(',').next().unwrap_or("").split_once('/').unwrap_or(("", "24")); let mut dns = list(at(3)); dns.extend(list(at(4))); let mut now = all(&d, "IP4.DNS"); now.extend(all(&d, "IP6.DNS"));
        o.push(json!({ "id": p[1], "name": p[0], "kind": if p[2].contains("wireless") { "wifi" } else if p[2].contains("ethernet") { "cable" } else { "other" }, "device": p[3], "mac": one("GENERAL.HWADDR"), "speed": one("CAPABILITIES.SPEED").trim_start_matches("unknown"), "ip": all(&d, "IP4.ADDRESS"), "router": one("IP4.GATEWAY"), "dns": now, "ip6": all(&d, "IP6.ADDRESS"),
            "set": { "way": if at(0) == "manual" { "manual" } else { "auto" }, "ip": ip, "mask": mask(net.parse().unwrap_or(24)), "router": at(2), "dns": dns, "six": at(5) != "disabled" && at(5) != "ignore", "real": !matches!(at(6), "stable" | "random" | "stable-ssid") } }));
    }
    o.into()
}
fn mask(n: u8) -> String { Ipv4Addr::from(if n == 0 { 0 } else { u32::MAX << (32 - n.min(32) as u32) }).to_string() }
/// "255.255.255.0", "24" and "/24" are the same.
fn bits(m: &str) -> Option<u8> { let m = m.trim().trim_start_matches('/'); if m.is_empty() { return Some(24); } if let Ok(n) = m.parse::<u8>() { return (1..=32).contains(&n).then_some(n); } let a = u32::from(m.parse::<Ipv4Addr>().ok()?); (a != 0 && a.leading_ones() + a.trailing_zeros() == 32).then(|| a.leading_ones() as u8) }
/// What NetworkManager is told; an error says what is wrong in it.
fn told(v: &Value) -> Result<Vec<String>, &'static str> {
    let s = |k: &str| v[k].as_str().unwrap_or("").trim().to_string(); let mut o: Vec<String> = vec![]; let mut put = |k: &str, x: String| { o.push(k.into()); o.push(x); };
    if v["way"] == "manual" { let ip: Ipv4Addr = s("ip").parse().map_err(|_| "This IP address is not valid.")?; if ip.is_unspecified() || ip.is_broadcast() || ip.is_multicast() || ip.is_loopback() { return Err("This IP address is not valid."); } let n = bits(&s("mask")).ok_or("This subnet mask is not valid.")?; let r = s("router"); if !r.is_empty() && r.parse::<Ipv4Addr>().is_err() { return Err("The address of the router is not valid."); }
        put("ipv4.addresses", format!("{ip}/{n}")); put("ipv4.gateway", r); put("ipv4.method", "manual".into()); } else { put("ipv4.method", "auto".into()); put("ipv4.addresses", String::new()); put("ipv4.gateway", String::new()); }
    let (mut four, mut six) = (vec![], vec![]); for d in v["dns"].as_array().into_iter().flatten().filter_map(|d| d.as_str()).flat_map(list) { match d.parse::<IpAddr>() { Ok(IpAddr::V4(a)) => four.push(a.to_string()), Ok(IpAddr::V6(a)) => six.push(Ipv6Addr::to_string(&a)), Err(_) => return Err("This DNS server is not valid.") } }
    // (with servers of one's own those of the network are not asked, not over the other kind of address either)
    let own = if four.is_empty() && six.is_empty() { "no" } else { "yes" }; let on = v["six"] != false; put("ipv4.dns", four.join(",")); put("ipv4.ignore-auto-dns", own.into()); put("ipv6.method", if on { "auto" } else { "disabled" }.into()); put("ipv6.dns", if on { six.join(",") } else { String::new() }); put("ipv6.ignore-auto-dns", own.into());
    if v["kind"] == "wifi" { put("802-11-wireless.cloned-mac-address", if v["real"] == false { "stable" } else { "" }.into()); } Ok(o)
}
fn nm(a: &[&str]) -> Result<(), String> { let o = std::process::Command::new("nmcli").args(a).env("LC_ALL", "C").output().map_err(|e| e.to_string())?; if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().trim_start_matches("Error: ").into()) } }
pub fn set(v: &Value) -> Result<Value, String> {
    let id = v["id"].as_str().filter(|i| i.len() == 36 && i.chars().all(|c| c.is_ascii_hexdigit() || c == '-')).ok_or("which?")?; let l = told(v).map_err(crate::lang::t)?; let old = look().as_array().and_then(|l| l.iter().find(|x| x["id"] == id).cloned());
    let go = |l: &[String]| { let mut a = vec!["con", "modify", id]; a.extend(l.iter().map(String::as_str)); nm(&a).and_then(|_| nm(&["--wait", "30", "con", "up", id])) };
    go(&l).map_err(|e| { // (it does not work like this: as it was before)
        if let Some(o) = old { let mut s = o["set"].clone(); s["kind"] = o["kind"].clone(); if let Ok(l) = told(&s) { let _ = go(&l); } } crate::log(&format!("net: {e}")); crate::lang::t("It does not work with these settings. The previous ones are in use again.") })?; Ok(json!(true))
}
/// A new address from the router.
pub fn again(id: &str) -> Result<Value, String> { nm(&["--wait", "30", "con", "up", id]).map(|_| json!(true)) }
/// A network that does not say its name.
pub fn hidden(name: &str, pass: &str) -> Result<Value, String> { let mut a = vec!["--wait", "30", "dev", "wifi", "connect", name]; if !pass.is_empty() { a.extend(["password", pass]); } a.extend(["hidden", "yes"]); nm(&a).map(|_| json!(true)) }
pub fn demo() -> Value { json!([{ "id": "0a1b2c3d-0000-0000-0000-000000000000", "name": "Aurora", "kind": "wifi", "device": "wlan0", "mac": "3C:22:FB:10:20:30", "speed": "866 Mb/s", "ip": ["192.168.1.24/24"], "router": "192.168.1.1", "dns": ["192.168.1.1"], "ip6": ["fe80::1c2/64"], "set": { "way": "auto", "ip": "", "mask": "255.255.255.0", "router": "", "dns": [], "six": true, "real": true } }]) }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn addresses() {
        assert_eq!(parts(r"My\:Net:ab-c:802-11-wireless:wlan0"), ["My:Net", "ab-c", "802-11-wireless", "wlan0"]); assert_eq!(all("IP4.DNS[1]:1.1.1.1\nIP4.DNS[2]:8.8.8.8\nIP4.DNSX:3\nGENERAL.HWADDR:3C\\:22\n", "IP4.DNS"), ["1.1.1.1", "8.8.8.8"]); assert_eq!(all("GENERAL.HWADDR:3C\\:22", "GENERAL.HWADDR"), ["3C:22"]);
        assert_eq!((bits("255.255.255.0"), bits("/16"), bits(""), bits("255.0.255.0"), bits("33"), bits("0.0.0.0")), (Some(24), Some(16), Some(24), None, None, None)); assert_eq!((mask(24), mask(0), mask(32)), ("255.255.255.0".into(), "0.0.0.0".into(), "255.255.255.255".into()));
        let o = told(&json!({ "way": "manual", "ip": "192.168.1.50", "mask": "255.255.255.0", "router": "192.168.1.1", "dns": ["1.1.1.1, 2606:4700:4700::1111"], "kind": "wifi" })).unwrap(); let g = |k: &str| o.iter().position(|x| x == k).map(|i| o[i + 1].as_str()); assert_eq!((g("ipv4.addresses"), g("ipv4.method"), g("ipv4.dns"), g("ipv6.dns"), g("ipv4.ignore-auto-dns")), (Some("192.168.1.50/24"), Some("manual"), Some("1.1.1.1"), Some("2606:4700:4700::1111"), Some("yes")));
        for (k, v) in [("ip", "300.1.1.1"), ("ip", ""), ("mask", "x"), ("router", "home")] { let mut j = json!({ "way": "manual", "ip": "10.0.0.2", "mask": "24" }); j[k] = json!(v); assert!(told(&j).is_err(), "{k}"); } assert!(told(&json!({ "dns": ["dns.example"] })).is_err()); let o = told(&json!({ "way": "auto" })).unwrap(); assert_eq!(&o[..2], ["ipv4.method", "auto"]);
    }
}
