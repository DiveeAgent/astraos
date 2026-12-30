//! Where sound comes out and goes in: what PipeWire knows, with the outputs of
//! screens (HDMI, DisplayPort) that share a card with the speakers. Those are
//! only there once the card is told to use them: such a one is called
//! "card:DEVICE:PROFILE", the others by the number of their node.
use crate::host::{ok, run};
use serde_json::Value;

pub type Way = (String, String, bool);
fn has<'a>(o: &'a Value, k: &str) -> &'a Value { &o["info"]["params"][k] }
fn list(v: &Value) -> impl Iterator<Item = &Value> { v.as_array().into_iter().flatten() }
fn text(v: &Value) -> &str { v.as_str().unwrap_or("") }
/// The name of the screen that hangs on it, from the pairs "name, value, name, value".
fn screen(route: &Value) -> String { let v: Vec<&str> = list(&route["info"]).filter_map(|x| x.as_str()).collect(); v.iter().position(|x| *x == "device.product.name").and_then(|i| v.get(i + 1)).map_or(String::new(), |s| s.trim().to_string()) }
fn shown(route: &Value) -> bool { let n = text(&route["name"]).to_lowercase(); n.contains("hdmi") || n.contains("displayport") }
fn named(route: &Value) -> String { let s = screen(route); let d = text(&route["description"]); if s.is_empty() { if shown(route) { "HDMI / DisplayPort".into() } else { d.into() } } else { format!("{s} (HDMI / DisplayPort)") } }

/// Headphones, loudspeakers: sockets of one card that share one node. None: something else.
fn socket(route: &Value) -> Option<&'static str> { let n = text(&route["name"]).to_lowercase(); if n.contains("headphone") { Some("Headphones") } else if n.contains("headset") { Some("Headset") } else if n.contains("speaker") { Some("Speakers") } else if n.contains("lineout") || n.contains("line-out") { Some("Line out") } else { None } }
/// Outputs, inputs, and how loud the microphone is.
pub fn read(all: &Value) -> (Vec<Way>, Vec<Way>, Option<f32>) {
    let kind = |o: &Value, t: &str| text(&o["type"]).ends_with(t); let props = |o: &'_ Value| o["info"]["props"].clone(); let mut first = (String::new(), String::new());
    for m in list(all).filter(|o| kind(o, "Metadata") && o["props"]["metadata.name"] == "default") { for x in list(&m["metadata"]) { match text(&x["key"]) { "default.audio.sink" => first.0 = text(&x["value"]["name"]).into(), "default.audio.source" => first.1 = text(&x["value"]["name"]).into(), _ => {} } } }
    let (mut outs, mut ins, mut mic): (Vec<Way>, Vec<Way>, Option<f32>) = (vec![], vec![], None); let devs: Vec<&Value> = list(all).filter(|o| kind(o, "Device") && o["info"]["props"]["media.class"] == "Audio/Device").collect();
    for n in list(all).filter(|o| kind(o, "Node")) {
        let p = props(n); let out = match text(&p["media.class"]) { "Audio/Sink" => true, "Audio/Source" | "Audio/Source/Virtual" => false, _ => continue }; let name = text(&p["node.name"]); if name == "auto_null" { continue; } let mut show = [&p["node.description"], &p["node.nick"], &p["node.name"]].iter().map(|x| text(x)).find(|x| !x.is_empty()).unwrap_or("").to_string();
        // the socket it belongs to: nothing in it, and it is not shown
        if let Some(d) = devs.iter().find(|d| d["id"] == p["device.id"]) { let at = &p["card.profile.device"]; let dir = if out { "Output" } else { "Input" }; let r: Vec<&Value> = list(has(d, "EnumRoute")).filter(|r| r["direction"] == dir && list(&r["devices"]).any(|x| x == at)).collect(); if !r.is_empty() { if r.iter().all(|r| r["available"] == "no") { continue; }
            // (headphones and loudspeakers of a computer are one for PipeWire: each is a choice of its own here, also when the socket does not know whether something is in it)
            let l: Vec<(&&Value, &str)> = r.iter().filter(|r| r["available"] != "no").filter_map(|r| Some((r, socket(r)?))).collect(); let many = r.iter().filter(|r| socket(r).is_some()).count() > 1;
            if out && many && !l.is_empty() { let now = list(has(d, "Route")).find(|x| x["device"] == *at && x["direction"] == "Output").map(|x| x["index"].clone()); for (r, called) in &l { outs.push((format!("route:{}:{at}:{}:{}", d["id"], r["index"], n["id"]), crate::lang::t(called), name == first.0 && now.as_ref().is_none_or(|i| *i == r["index"]))); } continue; }
             if let Some(r) = r.iter().find(|r| shown(r) && r["available"] != "no") { show = named(r); } } }
        let on = name == if out { &first.0 } else { &first.1 }; let id = n["id"].as_u64().unwrap_or(0).to_string(); if out { outs.push((id, show, on)); } else { if on { mic = list(has(n, "Props")).find_map(|p| list(&p["channelVolumes"]).next().and_then(|v| v.as_f64())).map(|v| v.cbrt() as f32); } ins.push((id, show, on)); }
    }
    for d in devs {
        let now = has(d, "Profile")[0]["index"].clone(); let mut seen: Vec<String> = vec![];
        for r in list(has(d, "EnumRoute")).filter(|r| r["direction"] == "Output" && shown(r) && r["available"] == "yes" && !list(&r["profiles"]).any(|p| *p == now)) {
            // of its profiles the best: that with the microphone too, and never more than two loudspeakers by itself
            let best = list(has(d, "EnumProfile")).filter(|p| list(&r["profiles"]).any(|x| *x == p["index"]) && p["available"] != "no" && text(&p["name"]) != "pro-audio").max_by_key(|p| (text(&p["name"]).contains("stereo") && !text(&p["name"]).contains("surround"), p["priority"].as_u64().unwrap_or(0)));
            let Some(p) = best else { continue }; let id = format!("card:{}:{}", d["id"], p["index"]); if !seen.contains(&id) { seen.push(id.clone()); outs.push((id, named(r), false)); }
        }
    }
    (outs, ins, mic)
}
pub fn look() -> (Vec<Way>, Vec<Way>, Option<f32>) { read(&serde_json::from_str(&run("pw-dump", &["-N"])).unwrap_or_default()) }
/// Sound goes there from now on.
pub fn take(id: &str) {
    if let Some(l) = id.strip_prefix("route:").map(|x| x.split(':').collect::<Vec<_>>()).filter(|l| l.len() == 4) { ok("wpctl", &["set-default", l[3]]); ok("pw-cli", &["set-param", l[0], "Route", &format!("{{ index: {}, device: {}, save: true }}", l[2], l[1])]); ok("wpctl", &["set-mute", l[3], "0"]); return; }
    let Some((d, p)) = id.strip_prefix("card:").and_then(|x| x.split_once(':')) else { ok("wpctl", &["set-default", id]); return }; ok("wpctl", &["set-profile", d, p]);
    for _ in 0..12 { std::thread::sleep(std::time::Duration::from_millis(150)); let all: Value = serde_json::from_str(&run("pw-dump", &["-N"])).unwrap_or_default(); let d: u64 = d.parse().unwrap_or(0); let n = list(&all).find(|o| { let p = &o["info"]["props"]; p["media.class"] == "Audio/Sink" && p["device.id"] == d && text(&p["node.name"]).to_lowercase().contains("hdmi") }).map(|n| n["id"].to_string()); if let Some(n) = n { ok("wpctl", &["set-default", &n]); return; } }
}
/// Something was put into the headphone socket: sound goes there, whatever was chosen before.
pub fn put_in(old: &[Way], new: &[Way]) -> Option<String> { if old.is_empty() { return None; } let ear = |w: &&Way| w.1 == crate::lang::t("Headphones") || w.1 == crate::lang::t("Headset") || w.1.to_lowercase().contains("headphone"); new.iter().filter(ear).find(|w| !w.2 && !old.iter().any(|o| o.0 == w.0)).map(|w| w.0.clone()) }
#[cfg(test)]
mod tests {
    #[test] fn a_screen_with_sound() {
        let route = |i: u32, dir: &str, n: &str, d: &str, av: &str, pr: &str, dev: u32, info: &str| format!(r#"{{"index":{i},"direction":"{dir}","name":"{n}","description":"{d}","available":"{av}","info":[1,{info}],"profiles":[{pr}],"devices":[{dev}]}}"#);
        let card = |now: u32| format!(r#"{{"id":50,"type":"PipeWire:Interface:Device","info":{{"props":{{"media.class":"Audio/Device"}},"params":{{"Profile":[{{"index":{now}}}],"EnumProfile":[{{"index":0,"name":"off","priority":0,"available":"yes"}},{{"index":1,"name":"output:analog-stereo+input:analog-stereo","priority":6565,"available":"yes"}},{{"index":2,"name":"output:hdmi-stereo","priority":5900,"available":"yes"}},{{"index":3,"name":"output:hdmi-stereo+input:analog-stereo","priority":5965,"available":"yes"}},{{"index":4,"name":"output:hdmi-surround","priority":9000,"available":"yes"}}],"EnumRoute":[{},{},{}]}}}}}}"#,
            route(0, "Output", "analog-output-speaker", "Speakers", "unknown", "1", 1, r#""port.type","speaker""#), route(1, "Output", "hdmi-output-0", "HDMI / DisplayPort", "yes", "2,3,4", 4, r#""port.type","hdmi","device.product.name","LG TV\n""#), route(2, "Output", "hdmi-output-1", "HDMI / DisplayPort 2", "no", "2", 5, r#""port.type","hdmi""#));
        let node = |id: u32, c: &str, n: &str, d: &str, at: u32| format!(r#"{{"id":{id},"type":"PipeWire:Interface:Node","info":{{"props":{{"media.class":"{c}","node.name":"{n}","node.description":"{d}","device.id":50,"card.profile.device":{at}}},"params":{{"Props":[{{"channelVolumes":[0.125]}}]}}}}}}"#);
        let meta = |s: &str| format!(r#"{{"id":9,"type":"PipeWire:Interface:Metadata","props":{{"metadata.name":"default"}},"metadata":[{{"key":"default.audio.sink","value":{{"name":"{s}"}}}},{{"key":"default.audio.source","value":{{"name":"mic"}}}}]}}"#);
        let go = |v: Vec<String>| super::read(&serde_json::from_str(&format!("[{}]", v.join(","))).unwrap());
        let (o, i, m) = go(vec![card(1), node(60, "Audio/Sink", "speak", "Built-in Audio", 1), node(61, "Audio/Source", "mic", "Microphone", 7), meta("speak")]); assert_eq!(o, [("60".into(), "Built-in Audio".into(), true), ("card:50:3".into(), "LG TV (HDMI / DisplayPort)".into(), false)]); assert_eq!((i.len(), i[0].2, m), (1, true, Some(0.5)));
        // headphones and loudspeakers on one node
        let two = |hp: &str, now: u32| format!(r#"{{"id":50,"type":"PipeWire:Interface:Device","info":{{"props":{{"media.class":"Audio/Device"}},"params":{{"Profile":[{{"index":1}}],"EnumProfile":[],"Route":[{{"index":{now},"direction":"Output","device":1}}],"EnumRoute":[{},{}]}}}}}}"#, route(0, "Output", "analog-output-speaker", "Speakers", "unknown", "1", 1, r#""port.type","speaker""#), route(1, "Output", "analog-output-headphones", "Headphones", hp, "1", 1, r#""port.type","headphones""#));
        let l = |hp: &str, now: u32| go(vec![two(hp, now), node(60, "Audio/Sink", "speak", "Built-in Audio", 1), meta("speak")]).0; let (a, b) = (l("no", 0), l("yes", 0)); assert_eq!(a, [("route:50:1:0:60".into(), "Speakers".into(), true)]); assert_eq!(b[1], ("route:50:1:1:60".into(), "Headphones".into(), false));
        assert_eq!(super::put_in(&a, &b), Some("route:50:1:1:60".into())); assert_eq!((super::put_in(&b, &b), super::put_in(&[], &b), super::put_in(&a, &l("yes", 1))), (None, None, None)); assert!(l("unknown", 1)[1].2);
        // the card uses it now; and one whose socket is empty is not shown
        let (o, ..) = go(vec![card(3), node(62, "Audio/Sink", "hdmi", "Built-in Audio Digital", 4), node(63, "Audio/Sink", "hdmi2", "Built-in Audio Digital 2", 5), meta("hdmi")]); assert_eq!(o, [("62".into(), "LG TV (HDMI / DisplayPort)".into(), true)]);
    }
}
