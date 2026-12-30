//! Host tests for the MeshCore stack (run with `cd crypto-kat && cargo test`).

use super::cipher;
use super::companion::*;
use super::node::*;
use super::packet::*;
use crate::crypto::ed25519::{Ed25519, Signature};

fn hex(s: &str) -> Vec<u8> {
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

fn rng(buf: &mut [u8]) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static S: AtomicU32 = AtomicU32::new(0x1234_5678);
    for b in buf.iter_mut() {
        let mut x = S.load(Ordering::Relaxed);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        S.store(x, Ordering::Relaxed);
        *b = x as u8;
    }
}

fn seed_a() -> [u8; 32] {
    core::array::from_fn(|i| i as u8)
}
fn seed_b() -> [u8; 32] {
    core::array::from_fn(|i| 100 + i as u8)
}

/// Vectors computed independently with Python `cryptography`
/// (Ed25519 keygen/sign; X25519 over the birationally mapped public key).
#[test]
fn ed25519_expanded_and_key_exchange_match_reference() {
    let a = LocalIdentity::from_seed(&seed_a());
    let b = LocalIdentity::from_seed(&seed_b());
    assert_eq!(
        a.pub_key.to_vec(),
        hex("03a107bff3ce10be1d70dd18e74bc09967e4d6309ba50d5f1ddc8664125531b8")
    );
    assert_eq!(
        b.pub_key.to_vec(),
        hex("0bbc346a57667c380120bd9c7fd7e51d2c5fdfea37cd2f5bf405b2c6bf6f2d78")
    );
    let want = hex("b56138ad241960171c76273df6634f09ce469acc28bc81439b5c8c231819ff5a");
    assert_eq!(a.shared_secret(&b.pub_key).to_vec(), want);
    assert_eq!(b.shared_secret(&a.pub_key).to_vec(), want);

    let sig = a.sign(b"meshcore");
    assert_eq!(
        sig.to_vec(),
        hex("be7393421a4140c21bdb8a1b604cea39eb596c6b8731b27cbda10483affc549fcc3ab2599c24b64575740befdebaeb8eaa18830a992a4ad9e9688b818b22cc02")
    );
    assert!(Ed25519::verify(&a.pub_key, b"meshcore", &Signature(sig)));
}

#[test]
fn identity_never_uses_reserved_first_byte() {
    for i in 0..600u32 {
        let mut seed = [0u8; 32];
        seed[..4].copy_from_slice(&i.to_le_bytes());
        let id = LocalIdentity::from_seed(&seed);
        assert!(id.pub_key[0] != 0 && id.pub_key[0] != 0xFF);
        let again = LocalIdentity::from_expanded(&id.prv_key).unwrap();
        assert_eq!(again.pub_key, id.pub_key);
    }
}

#[test]
fn packet_roundtrip_and_hash() {
    let mut p = Packet::new(TYPE_TXT_MSG);
    p.set_route_type(ROUTE_FLOOD);
    p.set_path_hash_size_and_count(2, 3);
    p.path[..6].copy_from_slice(&[1, 2, 3, 4, 5, 6]);
    assert!(p.set_payload(&[9u8; 40]));
    let mut raw = [0u8; MAX_TRANS_UNIT];
    let n = p.write_to(&mut raw);
    assert_eq!(n, 1 + 1 + 6 + 40);
    assert_eq!(raw[0], (TYPE_TXT_MSG << 2) | ROUTE_FLOOD);
    assert_eq!(raw[1], 0x40 | 3);
    let q = Packet::parse(&raw[..n]).unwrap();
    assert_eq!(q.path(), &[1, 2, 3, 4, 5, 6]);
    assert_eq!(q.payload(), &[9u8; 40][..]);
    assert_eq!(q.packet_hash(), p.packet_hash());

    // Transport-coded packets carry four extra bytes after the header.
    p.set_route_type(ROUTE_TRANSPORT_FLOOD);
    p.transport_codes = [0x1234, 0xABCD];
    let n2 = p.write_to(&mut raw);
    assert_eq!(n2, n + 4);
    assert_eq!(&raw[1..5], &[0x34, 0x12, 0xCD, 0xAB]);
    let q = Packet::parse(&raw[..n2]).unwrap();
    assert_eq!(q.transport_codes, [0x1234, 0xABCD]);
    // The hash covers type + payload only, so routing changes keep it stable.
    assert_eq!(q.packet_hash(), Packet::parse(&raw[..n2]).unwrap().packet_hash());

    assert!(Packet::parse(&[]).is_none());
    assert!(Packet::parse(&[0x09]).is_none());
}

#[test]
fn cipher_roundtrip_and_tamper() {
    let secret = [7u8; 32];
    let mut out = [0u8; 200];
    let n = cipher::encrypt_then_mac(&secret, &mut out, b"hello mesh");
    assert_eq!(n, 2 + 16);
    let mut plain = [0u8; 200];
    let m = cipher::mac_then_decrypt(&secret, &mut plain, &out[..n]);
    assert_eq!(m, 16);
    assert_eq!(&plain[..10], b"hello mesh");
    assert!(plain[10..16].iter().all(|&b| b == 0));
    out[5] ^= 1;
    assert_eq!(cipher::mac_then_decrypt(&secret, &mut plain, &out[..n]), 0);
}

#[test]
fn public_channel_key_matches_documentation() {
    let mut psk = [0u8; 32];
    let n = cipher::base64_decode(PUBLIC_GROUP_PSK, &mut psk);
    assert_eq!(psk[..n].to_vec(), hex("8b3387e9c5cdea6ac9e5edbaa115cd72"));
}

struct Sim {
    a: MeshCore,
    b: MeshCore,
    now: u32,
}

impl Sim {
    fn new() -> Self {
        let mut a = MeshCore::new(LocalIdentity::from_seed(&seed_a()), rng);
        let mut b = MeshCore::new(LocalIdentity::from_seed(&seed_b()), rng);
        a.prefs.set_name(b"Alice");
        b.prefs.set_name(b"Bob");
        let mut s = Self { a, b, now: 1000 };
        // Both apps connect.
        for n in [&mut s.a, &mut s.b] {
            n.handle_cmd(&[CMD_DEVICE_QUERY, 3], 1000);
            assert_eq!(n.pop_out_frame().unwrap()[0], RESP_CODE_DEVICE_INFO);
            let mut start = vec![CMD_APP_START, 0, 0, 0, 0, 0, 0, 0];
            start.extend_from_slice(b"test");
            n.handle_cmd(&start, 1000);
            assert_eq!(n.pop_out_frame().unwrap()[0], RESP_CODE_SELF_INFO);
            let mut t = vec![CMD_SET_DEVICE_TIME];
            t.extend_from_slice(&1_800_000_000u32.to_le_bytes());
            n.handle_cmd(&t, 1000);
            assert_eq!(n.pop_out_frame().unwrap(), vec![RESP_CODE_OK]);
        }
        s
    }

    /// Run the air for `ms`, delivering every transmission to the other node.
    fn run(&mut self, ms: u32) -> usize {
        let mut n = 0;
        let end = self.now + ms;
        while self.now < end {
            self.now += 10;
            while let Some(raw) = self.a.poll_tx(self.now) {
                self.b.on_radio_rx(&raw, 20, -60, self.now);
                n += 1;
            }
            while let Some(raw) = self.b.poll_tx(self.now) {
                self.a.on_radio_rx(&raw, 24, -55, self.now);
                n += 1;
            }
        }
        n
    }

    fn exchange_adverts(&mut self) {
        self.a.handle_cmd(&[CMD_SEND_SELF_ADVERT, 1], self.now);
        self.b.handle_cmd(&[CMD_SEND_SELF_ADVERT, 0], self.now);
        self.run(200);
        assert_eq!(drain(&mut self.a, RESP_CODE_OK).len(), 1);
        assert_eq!(drain(&mut self.b, RESP_CODE_OK).len(), 1);
    }
}

/// Pop every queued frame, returning those with the given code.
fn drain(n: &mut MeshCore, code: u8) -> Vec<Vec<u8>> {
    let mut v = Vec::new();
    while let Some(f) = n.pop_out_frame() {
        if f[0] == code {
            v.push(f);
        }
    }
    v
}

fn all_frames(n: &mut MeshCore) -> Vec<Vec<u8>> {
    let mut v = Vec::new();
    while let Some(f) = n.pop_out_frame() {
        v.push(f);
    }
    v
}

#[test]
fn adverts_create_contacts_and_list_them() {
    let mut s = Sim::new();
    s.a.handle_cmd(&[CMD_SEND_SELF_ADVERT, 1], s.now);
    s.b.handle_cmd(&[CMD_SEND_SELF_ADVERT, 0], s.now);
    s.run(200);
    let fa = all_frames(&mut s.a);
    assert!(fa.iter().any(|f| f[0] == PUSH_CODE_ADVERT && f[1..33] == s.b.ident.pub_key));
    assert!(fa.iter().any(|f| f[0] == PUSH_CODE_LOG_RX_DATA));
    all_frames(&mut s.b);
    assert_eq!(s.a.num_contacts(), 1);
    assert_eq!(s.b.num_contacts(), 1);
    assert_eq!(s.a.contacts[0].name_str(), "Bob");
    assert_eq!(s.b.contacts[0].name_str(), "Alice");
    assert_eq!(s.b.contacts[0].typ, ADV_TYPE_CHAT);

    // Contact listing: START, one CONTACT (148 bytes), END.
    s.a.handle_cmd(&[CMD_GET_CONTACTS], s.now);
    for _ in 0..5 {
        s.a.pump(s.now);
    }
    let f = all_frames(&mut s.a);
    assert_eq!(f[0], vec![RESP_CODE_CONTACTS_START, 1, 0, 0, 0]);
    assert_eq!(f[1][0], RESP_CODE_CONTACT);
    assert_eq!(f[1].len(), 148);
    assert_eq!(&f[1][100..103], b"Bob");
    assert_eq!(f[2][0], RESP_CODE_END_OF_CONTACTS);

    // A replayed advert (same timestamp) is ignored.
    let before = s.a.contacts[0].lastmod;
    s.now += 5000;
    let pkt = s.b.create_self_advert();
    let mut raw = [0u8; MAX_TRANS_UNIT];
    let mut p = pkt.clone();
    p.set_route_type(ROUTE_FLOOD);
    let n = p.write_to(&mut raw);
    s.a.on_radio_rx(&raw[..n], 0, -80, s.now);
    assert!(s.a.contacts[0].lastmod >= before);
    let ts = s.a.contacts[0].last_advert_timestamp;
    s.a.on_radio_rx(&raw[..n], 0, -80, s.now); // duplicate hash
    assert_eq!(s.a.contacts[0].last_advert_timestamp, ts);

    // A forged advert is rejected.
    let mut bad = raw;
    bad[n - 1] ^= 0x20;
    let count = s.a.num_contacts();
    s.a.on_radio_rx(&bad[..n], 0, -80, s.now);
    assert_eq!(s.a.num_contacts(), count);
    assert_eq!(s.a.contacts[0].name_str(), "Bob");
}

fn send_dm(s: &mut Sim, text: &[u8]) -> (bool, u32) {
    let mut cmd = vec![CMD_SEND_TXT_MSG, TXT_TYPE_PLAIN, 0];
    cmd.extend_from_slice(&(1_800_000_100u32 + s.now / 1000).to_le_bytes());
    cmd.extend_from_slice(&s.b.ident.pub_key[..6]);
    cmd.extend_from_slice(text);
    s.a.handle_cmd(&cmd, s.now);
    let f = drain(&mut s.a, RESP_CODE_SENT);
    assert_eq!(f.len(), 1, "expected RESP_CODE_SENT");
    assert_eq!(f[0].len(), 10);
    (f[0][1] == 1, u32::from_le_bytes([f[0][2], f[0][3], f[0][4], f[0][5]]))
}

#[test]
fn direct_message_flood_then_direct_with_acks() {
    let mut s = Sim::new();
    s.exchange_adverts();
    all_frames(&mut s.a);
    all_frames(&mut s.b);

    // First message floods (no path known yet).
    let (flood, ack) = send_dm(&mut s, b"hello bob");
    assert!(flood);
    assert_ne!(ack, 0);
    s.run(1500);

    // Bob's app is told a message is waiting and can fetch it.
    let fb = all_frames(&mut s.b);
    assert!(fb.iter().any(|f| f == &vec![PUSH_CODE_MSG_WAITING]));
    s.b.handle_cmd(&[CMD_SYNC_NEXT_MESSAGE], s.now);
    let m = s.b.pop_out_frame().unwrap();
    assert_eq!(m[0], RESP_CODE_CONTACT_MSG_RECV_V3);
    assert_eq!(m[1], 20); // SNR x4
    assert_eq!(&m[4..10], &s.a.ident.pub_key[..6]);
    assert_eq!(m[10], 0); // flood, zero hops
    assert_eq!(m[11], TXT_TYPE_PLAIN);
    assert_eq!(&m[16..], b"hello bob");
    s.b.handle_cmd(&[CMD_SYNC_NEXT_MESSAGE], s.now);
    assert_eq!(s.b.pop_out_frame().unwrap(), vec![RESP_CODE_NO_MORE_MESSAGES]);
    assert_eq!(s.b.last_message.text.as_str(), "hello bob");
    assert_eq!(s.b.last_message.from.as_str(), "Alice");

    // Alice gets delivery confirmation and learns the path (via PATH+ACK).
    let fa = all_frames(&mut s.a);
    let conf: Vec<_> = fa.iter().filter(|f| f[0] == PUSH_CODE_SEND_CONFIRMED).collect();
    assert_eq!(conf.len(), 1);
    assert_eq!(u32::from_le_bytes([conf[0][1], conf[0][2], conf[0][3], conf[0][4]]), ack);
    assert!(fa.iter().any(|f| f[0] == PUSH_CODE_PATH_UPDATED));
    assert_eq!(s.a.contacts[0].out_path_len, 0);

    // Let the reciprocal path reach Bob, then the next message goes direct.
    s.run(1500);
    assert_eq!(s.b.contacts[0].out_path_len, 0);
    all_frames(&mut s.a);
    all_frames(&mut s.b);

    let (flood, ack2) = send_dm(&mut s, b"second");
    assert!(!flood);
    s.run(1500);
    let fa = all_frames(&mut s.a);
    assert!(fa
        .iter()
        .any(|f| f[0] == PUSH_CODE_SEND_CONFIRMED && f[1..5] == ack2.to_le_bytes()));
    s.b.handle_cmd(&[CMD_SYNC_NEXT_MESSAGE], s.now);
    let m = drain(&mut s.b, RESP_CODE_CONTACT_MSG_RECV_V3);
    assert_eq!(m.len(), 1);
    assert_eq!(m[0][10], 0xFF); // arrived direct
    assert_eq!(&m[0][16..], b"second");
}

#[test]
fn channel_message_roundtrip() {
    let mut s = Sim::new();
    let mut cmd = vec![CMD_SEND_CHANNEL_TXT_MSG, TXT_TYPE_PLAIN, 0];
    cmd.extend_from_slice(&1_800_000_200u32.to_le_bytes());
    cmd.extend_from_slice(b"hi all");
    s.a.handle_cmd(&cmd, s.now);
    assert_eq!(drain(&mut s.a, RESP_CODE_OK).len(), 1);
    s.run(300);
    all_frames(&mut s.b);
    s.b.handle_cmd(&[CMD_SYNC_NEXT_MESSAGE], s.now);
    let m = s.b.pop_out_frame().unwrap();
    assert_eq!(m[0], RESP_CODE_CHANNEL_MSG_RECV_V3);
    assert_eq!(m[4], 0); // channel index
    assert_eq!(m[5], 0); // path_len (flood, zero hops)
    assert_eq!(m[6], TXT_TYPE_PLAIN);
    assert_eq!(&m[7..11], &1_800_000_200u32.to_le_bytes());
    assert_eq!(&m[11..], b"Alice: hi all");
    assert!(s.b.last_message.is_channel);

    // A channel Bob does not have is not decoded.
    let mut set = vec![CMD_SET_CHANNEL, 1];
    let mut name = [0u8; 32];
    name[..5].copy_from_slice(b"#test");
    set.extend_from_slice(&name);
    set.extend_from_slice(&hex("9cd8fcf22a47333b591d96a2b848b73f"));
    s.a.handle_cmd(&set, s.now);
    assert_eq!(drain(&mut s.a, RESP_CODE_OK).len(), 1);
    assert!(s.a.channels_dirty);
    cmd[2] = 1;
    s.a.handle_cmd(&cmd, s.now);
    s.run(300);
    s.b.handle_cmd(&[CMD_SYNC_NEXT_MESSAGE], s.now);
    assert_eq!(drain(&mut s.b, RESP_CODE_NO_MORE_MESSAGES).len(), 1);

    // GET_CHANNEL returns name + 16-byte secret.
    s.a.handle_cmd(&[CMD_GET_CHANNEL, 0], s.now);
    let f = drain(&mut s.a, RESP_CODE_CHANNEL_INFO);
    assert_eq!(f[0].len(), 50);
    assert_eq!(&f[0][2..8], b"Public");
    assert_eq!(f[0][34..50].to_vec(), hex("8b3387e9c5cdea6ac9e5edbaa115cd72"));
}

#[test]
fn messages_queue_while_app_is_away() {
    let mut s = Sim::new();
    s.exchange_adverts();
    s.b.on_disconnect();
    let (_, _) = send_dm(&mut s, b"are you there");
    s.run(1500);
    assert!(!s.b.has_out_frames());
    assert_eq!(s.b.offline_queue_len(), 1);
    // ...yet Alice still got her ACK, because the radio answers by itself.
    assert_eq!(drain(&mut s.a, PUSH_CODE_SEND_CONFIRMED).len(), 1);
    // App reconnects and syncs.
    s.b.handle_cmd(&[CMD_SYNC_NEXT_MESSAGE], s.now);
    let m = s.b.pop_out_frame().unwrap();
    assert_eq!(&m[16..], b"are you there");
}

#[test]
fn persistence_roundtrip() {
    let mut s = Sim::new();
    s.exchange_adverts();
    let mut radio = vec![CMD_SET_RADIO_PARAMS];
    radio.extend_from_slice(&869_618u32.to_le_bytes());
    radio.extend_from_slice(&62_500u32.to_le_bytes());
    radio.extend_from_slice(&[8, 8]);
    s.a.handle_cmd(&radio, s.now);
    assert_eq!(drain(&mut s.a, RESP_CODE_OK).len(), 1);
    assert!(s.a.radio_dirty && s.a.prefs_dirty);

    let (pb, cb, chb) = (s.a.prefs_blob(), s.a.contacts_blob(), s.a.channels_blob());
    assert_eq!(pb.len(), PREFS_BLOB_SIZE);
    assert_eq!(cb.len(), CONTACT_RECORD_SIZE);

    let mut n = MeshCore::new(LocalIdentity::from_seed(&seed_a()), rng);
    assert!(n.load_prefs(&pb));
    n.load_channels(&chb);
    n.load_contacts(&cb);
    assert_eq!(n.prefs.name_str(), "Alice");
    assert_eq!(n.prefs.freq_khz, 869_618);
    assert_eq!((n.prefs.sf, n.prefs.cr), (8, 8));
    assert_eq!(n.num_contacts(), 1);
    assert_eq!(n.contacts[0].name_str(), "Bob");
    assert_eq!(n.channels[0].name_str(), "Public");
    // The clock resumes no earlier than where it was saved.
    assert!(n.rtc_now() >= 1_800_000_000);
    assert!(!n.load_prefs(&[0u8; 10]));

    // The advert cache survives too, so Bob can be shared after a reboot.
    let ab = s.a.advert_blobs_blob();
    assert!(ab.len() > 33 + 100);
    let bob = n.contacts[0].pub_key;
    assert!(n.advert_blob(&bob).is_none());
    n.load_advert_blobs(&ab);
    assert_eq!(n.advert_blob(&bob), s.a.advert_blob(&bob));
    // Truncated or foreign data is ignored, not trusted.
    n.load_advert_blobs(&ab[..40]);
    assert!(n.advert_blob(&bob).is_none());
}

#[test]
fn bad_input_is_rejected_not_fatal() {
    let mut s = Sim::new();
    // Truncated / garbage radio frames.
    for len in 0..40 {
        let junk: Vec<u8> = (0..len).map(|i| (i * 37 + len) as u8).collect();
        s.a.on_radio_rx(&junk, 0, -100, s.now);
    }
    for hdr in 0..=255u8 {
        s.a.on_radio_rx(&[hdr, 0xFF, 1, 2, 3], 0, -100, s.now);
        s.a.on_radio_rx(&[hdr, 0x00], 0, -100, s.now);
        let mut big = vec![hdr, 0x02, 0xAA, 0xBB];
        big.extend_from_slice(&[0x5A; 200]);
        s.a.on_radio_rx(&big, 0, -100, s.now);
    }
    all_frames(&mut s.a);
    // Every command code, with short and long bodies.
    for code in 0..=80u8 {
        if code == CMD_REBOOT || code == CMD_FACTORY_RESET {
            continue;
        }
        for len in [1usize, 2, 5, 34, 60, 150, 176] {
            let mut cmd = vec![code];
            cmd.resize(len, 0x41);
            s.a.handle_cmd(&cmd, s.now);
            for _ in 0..4 {
                s.a.pump(s.now);
            }
            all_frames(&mut s.a);
        }
    }
    s.a.handle_cmd(&[0xEE], s.now);
    assert_eq!(s.a.pop_out_frame().unwrap(), vec![RESP_CODE_ERR, ERR_CODE_UNSUPPORTED_CMD]);
    // Unknown recipient.
    let mut cmd = vec![CMD_SEND_TXT_MSG, 0, 0, 1, 2, 3, 4, 9, 9, 9, 9, 9, 9];
    cmd.extend_from_slice(b"x");
    s.a.handle_cmd(&cmd, s.now);
    assert_eq!(s.a.pop_out_frame().unwrap(), vec![RESP_CODE_ERR, ERR_CODE_NOT_FOUND]);
}

#[test]
fn client_repeat_forwards_floods_only_when_enabled() {
    let mut s = Sim::new();
    let c = LocalIdentity::from_seed(&[0x55; 32]);
    let mut cn = MeshCore::new(c, rng);
    cn.prefs.set_name(b"Carol");
    let pkt = cn.create_self_advert();
    let mut p = pkt.clone();
    p.set_route_type(ROUTE_FLOOD);
    let mut raw = [0u8; MAX_TRANS_UNIT];
    let n = p.write_to(&mut raw);

    s.a.on_radio_rx(&raw[..n], 0, -90, s.now);
    assert_eq!(s.a.outbound_len(), 0);

    s.b.prefs.client_repeat = 1;
    s.b.on_radio_rx(&raw[..n], 0, -90, s.now);
    assert_eq!(s.b.outbound_len(), 1);
    let mut out = None;
    for _ in 0..2000 {
        s.now += 10;
        if let Some(r) = s.b.poll_tx(s.now) {
            out = Some(r);
            break;
        }
    }
    let fwd = Packet::parse(&out.unwrap()).unwrap();
    assert_eq!(fwd.path_hash_count(), 1);
    assert_eq!(fwd.path()[0], s.b.ident.pub_key[0]);
    // Hearing our own retransmission echoed back does not loop.
    let mut raw2 = [0u8; MAX_TRANS_UNIT];
    let n2 = fwd.write_to(&mut raw2);
    s.b.on_radio_rx(&raw2[..n2], 0, -90, s.now);
    assert_eq!(s.b.outbound_len(), 0);
}

#[test]
fn usb_framing() {
    let mut f = UsbFramer::new();
    let mut got = Vec::new();
    for b in [0x00, b'<', 3, 0, 22, 3, 0x41, b'<', 1, 0, 5] {
        if let Some(fr) = f.push(b) {
            got.push(fr);
        }
    }
    assert_eq!(got, vec![vec![22, 3, 0x41], vec![5]]);
    assert_eq!(UsbFramer::encode(&[1, 2]), vec![b'>', 2, 0, 1, 2]);
    // Oversized length resyncs.
    assert!(f.push(b'<').is_none());
    assert!(f.push(0xFF).is_none());
    assert!(f.push(0xFF).is_none());
    assert!(!f.in_frame());
}

#[test]
fn airtime_is_sane() {
    // SF7 / 62.5 kHz / CR 4/5, 50-byte packet: 20.25 + 83 symbols of 2.048 ms.
    let t = airtime_ms(50, 7, 62_500, 5, 16);
    assert!((200..225).contains(&t), "{t}");
    // SF11 / 250 kHz is slower per byte than SF7 / 250 kHz.
    assert!(airtime_ms(50, 11, 250_000, 5, 16) > airtime_ms(50, 7, 250_000, 5, 16) * 8);
}

/// Prints real packets as hex so an independent decoder can check them:
/// `cargo test dump_vectors -- --nocapture | grep ^VEC`
#[test]
fn dump_vectors() {
    fn hx(b: &[u8]) -> String {
        b.iter().map(|x| format!("{:02x}", x)).collect()
    }
    let mut s = Sim::new();
    println!("VEC keyA {} {}", hx(&s.a.ident.pub_key), hx(&s.a.ident.prv_key));
    println!("VEC keyB {} {}", hx(&s.b.ident.pub_key), hx(&s.b.ident.prv_key));

    let mut grab = |s: &mut Sim, label: &str| {
        for _ in 0..400 {
            s.now += 10;
            while let Some(raw) = s.a.poll_tx(s.now) {
                println!("VEC {} {}", label, hx(&raw));
                s.b.on_radio_rx(&raw, 20, -60, s.now);
            }
            while let Some(raw) = s.b.poll_tx(s.now) {
                println!("VEC {}_reply {}", label, hx(&raw));
                s.a.on_radio_rx(&raw, 20, -60, s.now);
            }
        }
    };
    s.a.handle_cmd(&[CMD_SEND_SELF_ADVERT, 1], s.now);
    grab(&mut s, "advert");
    s.b.handle_cmd(&[CMD_SEND_SELF_ADVERT, 1], s.now);
    grab(&mut s, "advertB");
    let mut cmd = vec![CMD_SEND_CHANNEL_TXT_MSG, TXT_TYPE_PLAIN, 0];
    cmd.extend_from_slice(&1_800_000_200u32.to_le_bytes());
    cmd.extend_from_slice(b"hello from Igigi");
    s.a.handle_cmd(&cmd, s.now);
    grab(&mut s, "group");
    send_dm(&mut s, b"direct hello");
    grab(&mut s, "dm");
}

/// Board A switches to MeshCore while B is still on another network, so B
/// misses A's advert. B's own advert must be enough for both to end up with
/// each other as contacts, after which the air goes quiet again.
#[test]
fn boards_find_each_other_without_a_button() {
    let mut s = Sim::new();
    s.a.schedule_local_advert(s.now);
    let mut sent = 0;
    for _ in 0..700 {
        s.now += 10;
        while s.a.poll_tx(s.now).is_some() {
            sent += 1;
        }
    }
    assert_eq!(sent, 1, "one advert after switching");
    assert_eq!(s.b.num_contacts(), 0);

    s.b.schedule_local_advert(s.now);
    // B's advert, A's answer, and B's answer to that (B cannot tell whether A
    // heard its first one). Then nobody is new any more.
    assert_eq!(s.run(60_000), 3);
    assert_eq!(s.a.num_contacts(), 1);
    assert_eq!(s.b.num_contacts(), 1);
    assert_eq!(s.run(600_000), 0);
}

/// Leaving MeshCore cancels a planned advert, and only direct neighbours are
/// answered.
#[test]
fn auto_advert_is_cancelled_and_stays_local() {
    let mut s = Sim::new();
    s.a.schedule_local_advert(s.now);
    s.a.clear_outbound();
    assert_eq!(s.run(20_000), 0);

    // The same advert, but relayed by one repeater on the way.
    let mut p = s.b.create_self_advert();
    p.set_route_type(ROUTE_FLOOD);
    p.set_path_hash_size_and_count(1, 1);
    p.path[0] = 0x55;
    let mut raw = [0u8; MAX_TRANS_UNIT];
    let n = p.write_to(&mut raw);
    s.a.on_radio_rx(&raw[..n], 20, -60, s.now);
    assert_eq!(s.a.num_contacts(), 1);
    let mut autos = 0;
    for _ in 0..3000 {
        s.now += 10;
        while let Some(r) = s.a.poll_tx(s.now) {
            let q = Packet::parse(&r).unwrap();
            autos += (q.payload_type() == TYPE_ADVERT && !q.is_route_flood()) as u32;
        }
    }
    assert_eq!(autos, 0);
}

/// Both nodes know each other; A holds a route through a repeater that is
/// not there any more.
fn sim_with_stale_route() -> (Sim, usize) {
    let mut s = Sim::new();
    s.exchange_adverts();
    let bkey = s.b.ident.pub_key;
    let idx = s.a.contacts.iter().position(|c| c.pub_key == bkey).unwrap();
    s.a.contacts[idx].out_path_len = 2;
    s.a.contacts[idx].out_path[..2].copy_from_slice(&[0x29, 0x8c]);
    all_frames(&mut s.a);
    all_frames(&mut s.b);
    (s, idx)
}

#[test]
fn first_message_survives_a_stale_route() {
    let (mut s, idx) = sim_with_stale_route();
    let (rc, ack, timeout) = s.a.send_message(idx, 1_800_000_100, 0, b"hello after the walk");
    assert_eq!(rc, MSG_SEND_SENT_DIRECT);
    // The app must still be waiting when the second copy is answered.
    let direct_only = s.a.direct_timeout(s.a.est_airtime(60), 2);
    assert!(timeout > direct_only, "{timeout} vs {direct_only}");
    s.run(timeout);
    let ok = drain(&mut s.a, PUSH_CODE_SEND_CONFIRMED);
    assert_eq!(ok.len(), 1, "confirmed exactly once");
    assert_eq!(ok[0][1..5], ack.to_le_bytes());
    assert_eq!(s.a.stats.route_fallbacks, 1);
    assert_eq!(s.b.offline_queue_len(), 1, "delivered once");
    // The answer brought the real route: the next message goes straight.
    assert_eq!(s.a.contacts[idx].out_path_len & 63, 0);
    let (rc, _, t) = s.a.send_message(idx, 1_800_000_200, 0, b"second");
    assert_eq!(rc, MSG_SEND_SENT_DIRECT);
    s.run(t);
    assert_eq!(drain(&mut s.a, PUSH_CODE_SEND_CONFIRMED).len(), 1);
    assert_eq!(s.a.stats.route_fallbacks, 1, "no flood when the route works");
}

#[test]
fn a_newer_attempt_replaces_the_waiting_flood() {
    let (mut s, idx) = sim_with_stale_route();
    s.a.send_message(idx, 1_800_000_100, 0, b"x");
    s.run(200);
    let (_, _, t) = s.a.send_message(idx, 1_800_000_100, 1, b"x");
    s.run(t + 5_000);
    assert_eq!(s.a.stats.route_fallbacks, 1);
}

// ---- security audit, v1.7.1 ----

fn stranger(i: u32) -> LocalIdentity {
    let mut seed = [0x5A; 32];
    seed[..4].copy_from_slice(&i.to_le_bytes());
    LocalIdentity::from_seed(&seed)
}

/// A signed advert as it arrives over the air.
fn advert_from(id: &LocalIdentity, ts: u32, app: &[u8]) -> Vec<u8> {
    let mut msg = id.pub_key.to_vec();
    msg.extend_from_slice(&ts.to_le_bytes());
    msg.extend_from_slice(app);
    let sig = id.sign(&msg);
    let mut body = id.pub_key.to_vec();
    body.extend_from_slice(&ts.to_le_bytes());
    body.extend_from_slice(&sig);
    body.extend_from_slice(app);
    let mut p = Packet::new(TYPE_ADVERT);
    p.set_route_type(ROUTE_FLOOD);
    assert!(p.set_payload(&body));
    let mut raw = [0u8; MAX_TRANS_UNIT];
    let n = p.write_to(&mut raw);
    raw[..n].to_vec()
}

#[test]
fn strangers_cannot_fill_memory_or_push_out_contacts() {
    let mut n = MeshCore::new(LocalIdentity::from_seed(&seed_a()), rng);
    let friend = stranger(0);
    n.on_radio_rx(&advert_from(&friend, 1000, b"\x81friend"), 40, -50, 10);
    assert_eq!(n.contacts.len(), 1);
    for i in 1..30 {
        n.on_radio_rx(&advert_from(&stranger(i), 1000, b"\x80x"), 40, -50, 10 + i);
    }
    assert_eq!(n.contacts.len(), 1, "type 0 is not a contact");
    for i in 100..100 + MAX_CONTACTS as u32 + 20 {
        n.on_radio_rx(&advert_from(&stranger(i), 1000, b"\x81x"), 40, -50, 1000 + i);
    }
    assert_eq!(n.contacts.len(), MAX_CONTACTS);
    assert!(n.find_contact(&friend.pub_key).is_some());
}

#[test]
fn oversized_ack_does_not_crash_a_repeater() {
    let mut n = MeshCore::new(LocalIdentity::from_seed(&seed_a()), rng);
    n.prefs.client_repeat = 1;
    n.prefs.multi_acks = 2;
    for len in [4, MAX_PACKET_PAYLOAD - 1, MAX_PACKET_PAYLOAD] {
        let mut p = Packet::new(TYPE_ACK);
        p.set_route_type(ROUTE_DIRECT);
        p.set_path_hash_size_and_count(1, 1);
        p.path[0] = n.ident.pub_key[0];
        assert!(p.set_payload(&vec![len as u8; len]));
        let mut raw = [0u8; MAX_TRANS_UNIT];
        let l = p.write_to(&mut raw);
        n.on_radio_rx(&raw[..l], 40, -50, len as u32);
    }
}

#[test]
fn damaged_private_keys_are_refused() {
    assert!(LocalIdentity::from_expanded(&[0; 64]).is_none());
    let mut k = stranger(1).prv_key;
    assert!(LocalIdentity::from_expanded(&k).is_some());
    k[0] |= 1;
    assert!(LocalIdentity::from_expanded(&k).is_none());
}

#[test]
fn repeated_adverts_do_not_wear_out_the_flash() {
    let mut n = MeshCore::new(LocalIdentity::from_seed(&seed_a()), rng);
    let id = stranger(7);
    n.on_radio_rx(&advert_from(&id, 1000, b"\x81x"), 40, -50, 1000);
    assert!(n.contacts_save_due(7000));
    n.contacts_saved();
    for i in 1..100u32 {
        n.on_radio_rx(&advert_from(&id, 1000 + i, b"\x81x"), 40, -50, 7000 + i * 6000);
        assert!(!n.contacts_save_due(7000 + i * 6000));
    }
    assert!(n.contacts_unsaved());
    assert!(n.contacts_save_due(13_000 + STALE_CONTACTS_WRITE_DELAY + 1));
}
