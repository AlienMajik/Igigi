//! Frames waiting for one Meshtastic app on Bluetooth.
//!
//! The app is told that something is waiting, then reads frame after frame
//! until it gets an empty one. Each connection has its own queue, so two
//! apps never take frames from each other.
//!
//! Called with interrupts off: nothing here allocates or frees. Buffers are
//! made up front, and frames that leave are handed back to the caller.

extern crate alloc;

use alloc::collections::VecDeque;
use alloc::sync::Arc;

/// A whole setup answer (some 38 frames) plus the node list being paced in.
const MAX_REPLIES: usize = 64;
const MAX_PACKETS: usize = 32;
/// The node list only tops the queue up to here.
const ROOM: usize = 24;
const NUDGE_MS: u32 = 2_000;
/// An app that sleeps is not woken for ever.
const MAX_NUDGES: u8 = 5;

pub type Frame = Arc<[u8]>;

pub struct PhoneQueue {
    replies: VecDeque<Frame>,
    packets: VecDeque<Frame>,
    /// The frame handed out last: long ones are read in several pieces.
    current: Option<Frame>,
    in_setup: bool,
    wake_failed: bool,
    waiting_since: Option<u32>,
    nudges: u8,
}

impl PhoneQueue {
    pub fn new() -> Self {
        Self {
            replies: VecDeque::with_capacity(MAX_REPLIES),
            packets: VecDeque::with_capacity(MAX_PACKETS),
            current: None,
            in_setup: false,
            wake_failed: false,
            waiting_since: None,
            nudges: 0,
        }
    }

    /// For a new connection.
    pub fn clear(&mut self) {
        self.replies.clear();
        self.packets.clear();
        self.current = None;
        self.in_setup = false;
        self.fresh();
    }

    fn fresh(&mut self) {
        self.wake_failed = false;
        self.waiting_since = None;
        self.nudges = 0;
    }

    /// Queue a frame; the oldest one is returned if it had to make room.
    #[must_use]
    pub fn push_reply(&mut self, f: Frame) -> Option<Frame> {
        let old = if self.replies.len() >= MAX_REPLIES { self.replies.pop_front() } else { None };
        self.replies.push_back(f);
        self.nudges = 0;
        old
    }

    #[must_use]
    pub fn push_packet(&mut self, f: Frame) -> Option<Frame> {
        let old = if self.packets.len() >= MAX_PACKETS { self.packets.pop_front() } else { None };
        self.packets.push_back(f);
        self.nudges = 0;
        old
    }

    /// Call until it returns None: hands back replies of an earlier setup.
    #[must_use]
    pub fn begin_setup(&mut self) -> Option<Frame> {
        self.in_setup = true;
        self.fresh();
        self.replies.pop_front()
    }

    /// The closing frame of the setup is queued: packets may follow it.
    pub fn end_setup(&mut self) {
        self.in_setup = false;
    }

    fn has_frames(&self) -> bool {
        !self.replies.is_empty() || (!self.in_setup && !self.packets.is_empty())
    }

    /// Next frame for the app, and the previous one for the caller to free.
    pub fn next(&mut self) -> (Option<Frame>, Option<Frame>) {
        let f = match self.replies.pop_front() {
            None if !self.in_setup => self.packets.pop_front(),
            f => f,
        };
        self.fresh();
        (f.clone(), core::mem::replace(&mut self.current, f))
    }

    /// The same frame again, for the rest of a long read.
    pub fn current(&self) -> Option<Frame> {
        self.current.clone()
    }

    pub fn has_room(&self) -> bool {
        self.replies.len() < ROOM
    }

    pub fn wake_failed(&mut self) {
        self.wake_failed = true;
    }

    /// Should the app be told (again) that frames are waiting?
    pub fn needs_nudge(&mut self, now: u32) -> bool {
        if !self.has_frames() {
            self.waiting_since = None;
            return false;
        }
        let since = *self.waiting_since.get_or_insert(now);
        if core::mem::take(&mut self.wake_failed) {
            return true;
        }
        if self.nudges >= MAX_NUDGES || now.wrapping_sub(since) < NUDGE_MS {
            return false;
        }
        self.nudges += 1;
        self.waiting_since = Some(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(n: u8) -> Frame {
        Arc::from(&[n][..])
    }
    fn read(q: &mut PhoneQueue) -> Option<u8> {
        q.next().0.map(|f| f[0])
    }

    #[test]
    fn a_long_read_does_not_eat_the_next_frame() {
        let mut q = PhoneQueue::new();
        assert!(q.push_reply(f(1)).is_none());
        assert!(q.push_reply(f(2)).is_none());
        assert_eq!(read(&mut q), Some(1));
        assert_eq!(q.current().unwrap()[0], 1);
        assert_eq!(q.current().unwrap()[0], 1);
        assert_eq!(read(&mut q), Some(2));
        assert_eq!(read(&mut q), None);
        assert!(q.current().is_none());
    }

    #[test]
    fn packets_wait_for_the_end_of_the_setup_and_are_kept() {
        let mut q = PhoneQueue::new();
        let _ = q.push_reply(f(9));
        let _ = q.push_packet(f(50));
        while q.begin_setup().is_some() {}
        let _ = q.push_reply(f(1));
        assert_eq!(read(&mut q), Some(1));
        assert_eq!(read(&mut q), None);
        assert!(!q.needs_nudge(0) && !q.needs_nudge(9_000), "nothing to read yet");
        let _ = q.push_reply(f(2));
        q.end_setup();
        assert_eq!(read(&mut q), Some(2));
        assert_eq!(read(&mut q), Some(50));
    }

    #[test]
    fn a_full_queue_drops_the_oldest() {
        let mut q = PhoneQueue::new();
        for i in 0..MAX_PACKETS as u8 {
            assert!(q.push_packet(f(i)).is_none());
        }
        assert_eq!(q.push_packet(f(200)).unwrap()[0], 0);
        assert_eq!(read(&mut q), Some(1));
    }

    #[test]
    fn a_missed_wake_up_is_repeated_but_not_for_ever() {
        let mut q = PhoneQueue::new();
        let _ = q.push_packet(f(1));
        assert!(!q.needs_nudge(100));
        q.wake_failed();
        assert!(q.needs_nudge(110));
        assert!(!q.needs_nudge(120));
        let n = (0..100).filter(|i| q.needs_nudge(3_000 + i * 2_000)).count();
        assert_eq!(n, MAX_NUDGES as usize);
        let _ = q.push_packet(f(2));
        assert!(q.needs_nudge(300_000));
    }
}
