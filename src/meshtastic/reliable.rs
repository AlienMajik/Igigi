//! Reliable delivery for packets the app sent with want_ack: transmit up to
//! three times until an acknowledgement is seen (the destination's routing
//! ACK, or a neighbour rebroadcasting the packet), then report failure.
//! Mirrors stock `ReliableRouter` (NUM_RELIABLE_RETX = 3).

use heapless::Vec;

/// Transmissions in total, including the first.
pub const NUM_TRANSMISSIONS: u8 = 3;
const MAX_PENDING: usize = 6;

struct Pending {
    id: u32,
    frame: Vec<u8, 256>,
    next_ms: u32,
    sends_left: u8,
}

pub enum Due {
    /// Send this frame again.
    Resend(Vec<u8, 256>),
    /// No acknowledgement after every attempt: tell the app.
    GiveUp(u32),
}

pub struct Reliable {
    items: Vec<Pending, MAX_PENDING>,
}

impl Default for Reliable {
    fn default() -> Self {
        Self::new()
    }
}

impl Reliable {
    pub const fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Start tracking a frame that was just transmitted for the first time.
    pub fn track(&mut self, id: u32, frame: &[u8], now_ms: u32, wait_ms: u32) {
        if id == 0 || self.items.iter().any(|p| p.id == id) {
            return;
        }
        let frame = match Vec::from_slice(frame) {
            Ok(f) => f,
            Err(_) => return,
        };
        if self.items.is_full() {
            // Oldest entry makes room; it has had the longest to be heard.
            self.items.remove(0);
        }
        let _ = self.items.push(Pending {
            id,
            frame,
            next_ms: now_ms.wrapping_add(wait_ms),
            sends_left: NUM_TRANSMISSIONS - 1,
        });
    }

    /// An acknowledgement (or refusal) for `id` arrived. True if we were
    /// still waiting for it.
    pub fn acked(&mut self, id: u32) -> bool {
        match self.items.iter().position(|p| p.id == id) {
            Some(i) => {
                self.items.remove(i);
                true
            }
            None => false,
        }
    }

    /// The next overdue action, if any. `wait_ms` is the interval to the
    /// following attempt.
    pub fn due(&mut self, now_ms: u32, wait_ms: u32) -> Option<Due> {
        let i = self
            .items
            .iter()
            .position(|p| (now_ms.wrapping_sub(p.next_ms) as i32) >= 0)?;
        if self.items[i].sends_left == 0 {
            let p = self.items.remove(i);
            return Some(Due::GiveUp(p.id));
        }
        let p = &mut self.items[i];
        p.sends_left -= 1;
        p.next_ms = now_ms.wrapping_add(wait_ms);
        Some(Due::Resend(p.frame.clone()))
    }

    /// Put off the next attempt (channel busy).
    pub fn defer(&mut self, id: u32, now_ms: u32, ms: u32) {
        if let Some(p) = self.items.iter_mut().find(|p| p.id == id) {
            p.sends_left += 1;
            p.next_ms = now_ms.wrapping_add(ms);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_transmissions_then_give_up() {
        let mut r = Reliable::new();
        r.track(42, &[1, 2, 3], 0, 1000);
        assert!(r.due(999, 1000).is_none());
        assert!(matches!(r.due(1000, 1000), Some(Due::Resend(f)) if f[..] == [1, 2, 3]));
        assert!(r.due(1500, 1000).is_none());
        assert!(matches!(r.due(2000, 1000), Some(Due::Resend(_))));
        assert!(matches!(r.due(3000, 1000), Some(Due::GiveUp(42))));
        assert_eq!(r.len(), 0);
    }

    #[test]
    fn an_ack_stops_retransmission() {
        let mut r = Reliable::new();
        r.track(7, &[9], 0, 1000);
        r.track(7, &[9], 0, 1000);
        assert_eq!(r.len(), 1, "same id is tracked once");
        assert!(r.acked(7));
        assert!(!r.acked(7));
        assert!(r.due(5000, 1000).is_none());
    }

    #[test]
    fn deferral_does_not_use_up_an_attempt() {
        let mut r = Reliable::new();
        r.track(1, &[1], 0, 1000);
        assert!(matches!(r.due(1000, 1000), Some(Due::Resend(_))));
        r.defer(1, 1000, 100);
        assert!(matches!(r.due(1100, 1000), Some(Due::Resend(_))));
        assert!(matches!(r.due(2100, 1000), Some(Due::Resend(_))));
        assert!(matches!(r.due(3100, 1000), Some(Due::GiveUp(1))));
    }

    #[test]
    fn works_across_millisecond_counter_wrap() {
        let mut r = Reliable::new();
        r.track(5, &[1], u32::MAX - 100, 1000);
        assert!(r.due(u32::MAX - 50, 1000).is_none());
        assert!(matches!(r.due(900, 1000), Some(Due::Resend(_))));
    }
}
