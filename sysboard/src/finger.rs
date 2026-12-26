//! A finger on the reader is as good as the password, while the screen is locked.
use crate::board::*;
use crate::lang::t;
use serde_json::{json, Value};

/// `n`: the number of the waiting that is under way (0: none).
#[derive(Default)]
pub struct Finger { n: i64, pub ready: bool, /// enough for now: the password is needed
    over: bool, pub said: String }
fn stamp() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_millis() as i64) }
impl Board {
    /// Asks the reader while somebody could be there to use it.
    pub fn finger_tick(&mut self) {
        if !self.lock.on { self.finger.over = false; self.finger.said.clear(); }
        let want = self.lock.on && self.conf.finger && !self.finger.over && !self.rest.on && self.power.is_none() && self.setup.is_none();
        if want == (self.finger.n != 0) { return; } let tx = self.host.tx.clone(); let demo = self.host.demo;
        if !want { let n = std::mem::take(&mut self.finger.n); self.finger.ready = false; self.stale = true; if !demo { self.host.job(move || { let _ = crate::host::root("finger.stop", json!({ "n": n })); }); } return; }
        let n = stamp().max(self.finger.n + 1); self.finger.n = n;
        self.host.job(move || {
            let say = |v: Value| { let _ = tx.send((0, 24, Ok(json!({ "n": n, "now": v })))); crate::wake(); };
            let r = if demo { match std::env::var("ASTRA_DEMO_FINGER").as_deref() { Ok(k @ ("yes" | "no")) => { say(json!({ "ready": true })); std::thread::sleep(std::time::Duration::from_millis(400)); if k == "no" { for i in 1..=5 { say(json!({ "miss": i })); std::thread::sleep(std::time::Duration::from_millis(300)); } Err("too many".into()) } else { Ok(true.into()) } } _ => Err("none".to_string()) } }
                else { crate::host::root_with("finger.wait", json!({ "n": n }), &mut |v| say(v)) };
            let _ = tx.send((0, 24, Ok(json!({ "n": n, "end": r.is_ok(), "why": r.err() })))); crate::wake();
        });
    }
    pub fn finger_says(&mut self, v: &Value) {
        if v["n"].as_i64() != Some(self.finger.n) || self.finger.n == 0 { return; } self.stale = true;
        if let Some(end) = v["end"].as_bool() {
            self.finger.n = 0; self.finger.ready = false; if end { self.wake_up(); self.finger.said.clear(); self.lock_answer(true); return; }
            // (what was stopped begins again when it is wanted; what cannot work is not tried until the next time)
            if v["why"] != "stopped" { self.finger.over = true; } self.finger.said = if v["why"] == "too many" { self.lock_wake(); t("Too many attempts. Type your password.") } else { String::new() }; return;
        }
        let n = &v["now"]; if n["ready"] == true { self.finger.ready = true; } if let Some(a) = n["again"].as_str() { self.finger.said = t(a); self.lock_wake(); } if n["miss"].is_i64() || n["miss"].is_u64() { self.finger.said = t("Fingerprint not recognised. Try again or enter your password."); self.lock_wake(); self.lock_no(); }
    }
}
#[cfg(test)]
mod tests {
    use crate::{board::Board, conf::Conf};
    use serde_json::json;
    fn go(b: &mut Board, s: f32) { for _ in 0..(s * 60.0) as usize { b.tick(1.0 / 60.0); } }
    #[test] fn a_finger_unlocks() {
        let mut b = Board::new(1440, 900, 1.0, Conf { done: true, saver: String::new(), screen_battery: 0, screen_plugged: 0, ..Default::default() }, true); b.setup = None; go(&mut b, 0.5); assert_eq!(b.finger.n, 0);
        b.lock_now(); b.finger_tick(); let n = b.finger.n; assert!(n > 0); b.finger_says(&json!({ "n": n, "now": { "ready": true } })); assert!(b.finger.ready);
        // an old answer is not for this waiting
        b.finger_says(&json!({ "n": n - 1, "end": true })); assert!(b.lock.on);
        b.finger_says(&json!({ "n": n, "now": { "miss": 1 } })); assert!(b.lock.on && !b.finger.said.is_empty());
        b.finger_says(&json!({ "n": n, "end": true })); assert!(!b.lock.on); b.finger_tick(); assert_eq!(b.finger.n, 0);
        // after too many of them only the password helps, until the next time
        b.lock_now(); b.finger_tick(); let n = b.finger.n; b.finger_says(&json!({ "n": n, "end": false, "why": "too many" })); b.finger_tick(); assert_eq!(b.finger.n, 0); assert!(b.lock.on); b.lock_answer(true); b.finger_tick(); b.lock_now(); b.finger_tick(); assert!(b.finger.n != 0);
        // nobody waits for a finger in the dark
        b.rest_now(); go(&mut b, 1.5); assert_eq!(b.finger.n, 0); b.conf.finger = false; b.wake_up(); go(&mut b, 0.5); assert_eq!(b.finger.n, 0);
    }
}
