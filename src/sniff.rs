//! Recognises which app has just started talking on a shared byte stream
//! (USB serial, header UART or BLE UART), even while another protocol's
//! session is still latched on it.
//!
//! Each app opens with a distinctive first frame:
//!
//! | App                      | First bytes                               |
//! |--------------------------|-------------------------------------------|
//! | Meshtastic (serial API)  | `94 C3 len_hi len_lo`, len <= 512         |
//! | Reticulum / RNode (KISS) | `C0 08 73 C0` (CMD_DETECT)                |
//! | MeshCore companion       | `'<' len 00` + DEVICE_QUERY / APP_START   |
//! | AT console               | `AT\r`, `AT+`, `ATI`, `AT?`               |
//!
//! To make a false trigger practically impossible the sniffer follows the
//! framing of the protocol that is currently active and only looks for a
//! hello *between* frames, never inside another protocol's payload.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hello {
    Meshtastic,
    RNode,
    Companion,
    At,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Framing {
    /// No session: every byte is examined.
    None,
    /// `94 C3 len16 payload`
    Meshtastic,
    /// `C0 ... C0`
    Kiss,
    /// `'<' len16 payload`
    Companion,
}

pub struct HelloSniffer {
    framing: Framing,
    win: [u8; 4],
    /// Header bytes of the active protocol consumed so far.
    hdr: u8,
    len: u16,
    /// Payload bytes of the current frame still to skip.
    skip: u16,
    kiss_in_frame: bool,
    kiss_frame_bytes: u32,
}

impl HelloSniffer {
    pub const fn new() -> Self {
        Self {
            framing: Framing::None,
            win: [0; 4],
            hdr: 0,
            len: 0,
            skip: 0,
            kiss_in_frame: false,
            kiss_frame_bytes: 0,
        }
    }

    pub fn framing(&self) -> Framing {
        self.framing
    }

    /// Switch to another protocol's framing. `hello` is the signature that
    /// was just consumed (so the tracker starts in step with the stream).
    pub fn set_framing(&mut self, framing: Framing, hello: &[u8]) {
        self.framing = framing;
        self.win = [0; 4];
        self.hdr = 0;
        self.len = 0;
        self.skip = 0;
        self.kiss_in_frame = false;
        self.kiss_frame_bytes = 0;
        for &b in hello {
            self.track(b);
        }
    }

    /// Follow the active protocol's framing. Returns true when `b` lies
    /// outside any frame (and may therefore start another app's hello).
    fn track(&mut self, b: u8) -> bool {
        match self.framing {
            Framing::None => true,
            Framing::Meshtastic => {
                if self.skip > 0 {
                    self.skip -= 1;
                    return false;
                }
                match self.hdr {
                    0 => {
                        if b == 0x94 {
                            self.hdr = 1;
                        }
                        true
                    }
                    1 => {
                        self.hdr = if b == 0xC3 { 2 } else if b == 0x94 { 1 } else { 0 };
                        true
                    }
                    2 => {
                        self.len = (b as u16) << 8;
                        self.hdr = 3;
                        true
                    }
                    _ => {
                        self.len |= b as u16;
                        self.hdr = 0;
                        if self.len <= 512 {
                            self.skip = self.len;
                        }
                        true
                    }
                }
            }
            Framing::Companion => {
                if self.skip > 0 {
                    self.skip -= 1;
                    return false;
                }
                match self.hdr {
                    0 => {
                        if b == b'<' {
                            self.hdr = 1;
                        }
                        true
                    }
                    1 => {
                        self.len = b as u16;
                        self.hdr = 2;
                        true
                    }
                    _ => {
                        self.len |= (b as u16) << 8;
                        self.hdr = 0;
                        if self.len > 0 && self.len <= 176 {
                            self.skip = self.len;
                        }
                        true
                    }
                }
            }
            Framing::Kiss => {
                if b == 0xC0 {
                    if self.kiss_in_frame && self.kiss_frame_bytes > 0 {
                        self.kiss_in_frame = false;
                    } else {
                        // Opening delimiter (or a repeated one).
                        self.kiss_in_frame = true;
                        self.kiss_frame_bytes = 0;
                    }
                    return false;
                }
                if self.kiss_in_frame {
                    self.kiss_frame_bytes += 1;
                    // No KISS frame is this long; we lost sync.
                    if self.kiss_frame_bytes > 1100 {
                        self.kiss_in_frame = false;
                    }
                    return false;
                }
                true
            }
        }
    }

    /// Feed one received byte. Returns the app whose hello just completed,
    /// if it differs from the protocol currently framed. `allow_at` enables
    /// the AT-console signature (only wanted when the link has been idle).
    pub fn feed(&mut self, b: u8, allow_at: bool) -> Option<Hello> {
        let framing = self.framing;
        let outside = self.track(b);
        if !outside {
            self.win = [0; 4];
            return None;
        }
        self.win = [self.win[1], self.win[2], self.win[3], b];
        let w = self.win;

        if framing != Framing::Meshtastic && w[0] == 0x94 && w[1] == 0xC3 {
            let len = ((w[2] as u16) << 8) | w[3] as u16;
            if len > 0 && len <= 512 {
                return Some(Hello::Meshtastic);
            }
        }
        if framing != Framing::Kiss && w == [0xC0, 0x08, 0x73, 0xC0] {
            return Some(Hello::RNode);
        }
        if framing != Framing::Companion
            && w[0] == b'<'
            && w[1] >= 2
            && w[1] <= 176
            && w[2] == 0
            && (w[3] == 0x16 || w[3] == 0x01)
        {
            return Some(Hello::Companion);
        }
        if allow_at
            && framing != Framing::None
            && w[1] == b'A'
            && w[2] == b'T'
            && matches!(w[3], b'\r' | b'\n' | b'+' | b'I' | b'?')
        {
            return Some(Hello::At);
        }
        None
    }

    /// The bytes of the hello that was just reported, for replaying into the
    /// new protocol's parser.
    pub fn hello_bytes(&self, hello: Hello) -> &[u8] {
        match hello {
            Hello::At => &self.win[1..],
            _ => &self.win[..],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed_all(s: &mut HelloSniffer, data: &[u8], allow_at: bool) -> Option<(Hello, usize)> {
        for (i, &b) in data.iter().enumerate() {
            if let Some(h) = s.feed(b, allow_at) {
                return Some((h, i));
            }
        }
        None
    }

    #[test]
    fn detects_each_app_from_idle() {
        let mut s = HelloSniffer::new();
        let mut mt = vec![0xC3u8; 32];
        mt.extend_from_slice(&[0x94, 0xC3, 0x00, 0x06, 1, 2, 3, 4, 5, 6]);
        assert_eq!(feed_all(&mut s, &mt, false), Some((Hello::Meshtastic, 35)));
        assert_eq!(s.hello_bytes(Hello::Meshtastic), &[0x94, 0xC3, 0x00, 0x06]);

        let mut s = HelloSniffer::new();
        assert_eq!(
            feed_all(&mut s, &[0xC0, 0x08, 0x73, 0xC0, 0xC0, 0x50, 0, 0xC0], false),
            Some((Hello::RNode, 3))
        );

        let mut s = HelloSniffer::new();
        assert_eq!(
            feed_all(&mut s, &[b'<', 12, 0, 0x01, 3, b' ', b' '], false),
            Some((Hello::Companion, 3))
        );
        let mut s = HelloSniffer::new();
        assert_eq!(feed_all(&mut s, &[b'<', 2, 0, 0x16, 3], false), Some((Hello::Companion, 3)));
        // Not a hello: wrong command, bad length.
        let mut s = HelloSniffer::new();
        assert_eq!(feed_all(&mut s, &[b'<', 12, 0, 0x07, b'<', 0, 0, 0x16, b'<', 200, 0, 1], false), None);
    }

    #[test]
    fn switches_between_frames_but_never_inside_one() {
        // Active Meshtastic session whose payload contains every other hello.
        let mut s = HelloSniffer::new();
        s.set_framing(Framing::Meshtastic, &[]);
        let evil = [0xC0, 0x08, 0x73, 0xC0, b'<', 5, 0, 0x16, b'A', b'T', b'\r', 0];
        let mut frame = vec![0x94, 0xC3, 0x00, evil.len() as u8];
        frame.extend_from_slice(&evil);
        for _ in 0..3 {
            assert_eq!(feed_all(&mut s, &frame, true), None);
        }
        // ...but the same bytes between frames do switch.
        assert_eq!(feed_all(&mut s, &[0xC0, 0x08, 0x73, 0xC0], false), Some((Hello::RNode, 3)));

        // Active KISS session carrying Meshtastic / companion look-alikes.
        let mut s = HelloSniffer::new();
        s.set_framing(Framing::Kiss, &[0xC0, 0x08, 0x73, 0xC0]);
        let kiss = [0xC0, 0x00, 0x94, 0xC3, 0x00, 0x10, b'<', 9, 0, 0x01, 0xC0];
        for _ in 0..3 {
            assert_eq!(feed_all(&mut s, &kiss, true), None);
        }
        // Back-to-back and doubled delimiters keep the tracker in step.
        assert_eq!(feed_all(&mut s, &[0xC0, 0xC0, 0x00, 0x94, 0xC3, 0x00, 0x10, 0xC0], true), None);
        assert_eq!(feed_all(&mut s, &kiss, true), None);
        let mut mt = vec![0xC3u8; 32];
        mt.extend_from_slice(&[0x94, 0xC3, 0x00, 0x08]);
        assert_eq!(feed_all(&mut s, &mt, false), Some((Hello::Meshtastic, 35)));

        // Active companion session.
        let mut s = HelloSniffer::new();
        s.set_framing(Framing::Companion, &[b'<', 2, 0, 0x16]);
        assert_eq!(s.feed(3, false), None); // rest of the DEVICE_QUERY frame
        let frame = [b'<', 8, 0, 2, 0x94, 0xC3, 0x00, 0x05, 0xC0, 0x08, 0x73];
        assert_eq!(feed_all(&mut s, &frame, true), None);
        assert_eq!(feed_all(&mut s, &[0xC0, 0x08, 0x73, 0xC0], false), Some((Hello::RNode, 3)));
    }

    #[test]
    fn at_console_only_when_allowed() {
        let mut s = HelloSniffer::new();
        s.set_framing(Framing::Kiss, &[0xC0, 0x08, 0x73, 0xC0]);
        assert_eq!(feed_all(&mut s, b"AT\r", false), None);
        let mut s = HelloSniffer::new();
        s.set_framing(Framing::Kiss, &[0xC0, 0x08, 0x73, 0xC0]);
        assert_eq!(feed_all(&mut s, b"AT+STATUS\r", true), Some((Hello::At, 2)));
        assert_eq!(s.hello_bytes(Hello::At), b"AT+");
    }

    #[test]
    fn random_payloads_never_trigger_inside_frames() {
        let mut x = 0x9E37_79B9u32;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        };
        let mut s = HelloSniffer::new();
        s.set_framing(Framing::Kiss, &[]);
        for _ in 0..4000 {
            assert_eq!(s.feed(0xC0, true), None);
            assert_eq!(s.feed(0x00, true), None);
            for _ in 0..200 {
                let b = next();
                // KISS escapes FEND inside frames.
                if b != 0xC0 {
                    assert_eq!(s.feed(b, true), None);
                }
            }
            assert_eq!(s.feed(0xC0, true), None);
        }
        let mut s = HelloSniffer::new();
        s.set_framing(Framing::Meshtastic, &[]);
        for _ in 0..4000 {
            for b in [0x94, 0xC3, 0x00, 200] {
                assert_eq!(s.feed(b, true), None);
            }
            for _ in 0..200 {
                assert_eq!(s.feed(next(), true), None);
            }
        }
    }
}
