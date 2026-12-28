//! astra-init: what the kernel starts, and what ends the system again.
//!
//! As number one it prepares the ground (one.rs), starts the services and the
//! desktop, and looks after them. Under its other names (poweroff, reboot,
//! halt, shutdown, runlevel, service, systemctl) it asks number one for something.
//! `astra-init splash | live | move | kernel`: parts of the start
//! (early.rs, boot.rs).
mod boot;
mod early;
mod one;

fn main() {
    let v: Vec<String> = std::env::args().collect(); let me = v[0].rsplit('/').next().unwrap_or("").to_string(); let a: Vec<&str> = v[1..].iter().map(|s| s.as_str()).collect();
    if std::process::id() == 1 { one::first(); }
    let end = match me.as_str() {
        "poweroff" | "halt" | "reboot" | "shutdown" | "telinit" | "init" | "runlevel" | "systemctl" | "service" | "invoke-rc.d" => one::ask(&me, &a),
        _ => match a[..] {
            ["splash", at] => { ground::splash::run(at); 0 } ["splash-last", at] => { one::last_picture(at); 0 } ["tell", ref w @ ..] => { ground::splash::tell(&w.join(" ")); 0 }
            ["live", root] => early::live(root), ["move", root] => early::moves(root), ["kernel", ref w @ ..] => boot::kernel(w),
            [ref w @ ..] if !w.is_empty() => one::ask("systemctl", w), _ => { eprintln!("astra-init status | start | stop | restart NAME"); 2 }
        }
    }; std::process::exit(end);
}
