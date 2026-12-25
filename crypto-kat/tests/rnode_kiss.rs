//! Host tests for the firmware's real rnode.rs (compiled via #[path], not a
//! copy). Written while chasing a one-byte loss seen over the air: a 167-byte
//! KISS data frame arrived at a real RNode as 166 bytes, first byte missing.

use crypto_kat::rnode::{
    KissParser, KissFrame, RNodeHandler, FEND, FESC, TFEND, TFESC, OTA_FLAG_SPLIT,
};

/// Host-side KISS escape, mirroring what RNS/rnodeconf send.
fn kiss_escape(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for &b in data {
        match b {
            FEND => out.extend_from_slice(&[FESC, TFEND]),
            FESC => out.extend_from_slice(&[FESC, TFESC]),
            _ => out.push(b),
        }
    }
    out
}

fn kiss_frame(cmd: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![FEND, cmd];
    out.extend_from_slice(&kiss_escape(payload));
    out.push(FEND);
    out
}

fn feed_all(parser: &mut KissParser, bytes: &[u8]) -> Vec<KissFrame> {
    let mut frames = Vec::new();
    for &b in bytes {
        if let Some(f) = parser.feed(b) {
            frames.push(f);
        }
    }
    frames
}

#[test]
fn data_frame_167_bytes_no_escapes() {
    // 0x00..=0xA6 -- the exact rawkiss.py "seq" pattern that arrived OTA as
    // 166 bytes starting at 0x01.
    let payload: Vec<u8> = (0..167u8).collect();
    let stream = kiss_frame(0x00, &payload);

    let mut parser = KissParser::new();
    let frames = feed_all(&mut parser, &stream);

    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].command, 0x00);
    assert_eq!(frames[0].data.len(), 167, "payload byte lost in parse");
    assert_eq!(&frames[0].data[..], &payload[..]);
}

#[test]
fn data_frame_payload_starting_with_zero_after_prior_frame() {
    // Session-realistic: a config command frame first, then the data frame,
    // exactly as RNS does (freq/bw/sf/cr then DATA).
    let mut stream = kiss_frame(0x01, &914_875_000u32.to_be_bytes());
    let payload: Vec<u8> = (0..167u8).collect();
    stream.extend_from_slice(&kiss_frame(0x00, &payload));

    let mut parser = KissParser::new();
    let frames = feed_all(&mut parser, &stream);

    assert_eq!(frames.len(), 2);
    assert_eq!(frames[1].data.len(), 167);
    assert_eq!(&frames[1].data[..], &payload[..]);
}

#[test]
fn data_frame_all_fend_escapes() {
    let payload = vec![FEND; 167];
    let stream = kiss_frame(0x00, &payload);

    let mut parser = KissParser::new();
    let frames = feed_all(&mut parser, &stream);

    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].data.len(), 167);
    assert!(frames[0].data.iter().all(|&b| b == FEND));
}

#[test]
fn data_frame_all_fesc_escapes() {
    let payload = vec![FESC; 167];
    let stream = kiss_frame(0x00, &payload);

    let mut parser = KissParser::new();
    let frames = feed_all(&mut parser, &stream);

    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].data.len(), 167);
    assert!(frames[0].data.iter().all(|&b| b == FESC));
}

#[test]
fn back_to_back_frames_share_fend() {
    // FEND cmd data FEND cmd data FEND -- terminator doubles as the next
    // frame's opener in some hosts; both frames must parse.
    let mut stream = vec![FEND, 0x06, 0x01, FEND];
    stream.extend_from_slice(&[0x06, 0x01, FEND]);

    let mut parser = KissParser::new();
    let frames = feed_all(&mut parser, &stream);
    assert_eq!(frames.len(), 2);
    for f in &frames {
        assert_eq!(f.command, 0x06);
        assert_eq!(&f.data[..], &[0x01]);
    }
}

// ---- RNode OTA header (1 byte: seq high nibble, flags low nibble) ----
// Real RNode firmware wraps every LoRa payload this way; v1.2.3 sent bare
// payloads, so a real RNode stripped the first byte of everything we sent.

#[test]
fn ota_single_fragment_has_header_and_roundtrips() {
    let mut tx = RNodeHandler::new();
    let payload: Vec<u8> = (0..167u8).collect();
    let frags = tx.make_ota_fragments(&payload);

    assert_eq!(frags.len(), 1);
    assert_eq!(frags[0].len(), 168, "1-byte OTA header + 167 payload");
    assert_eq!(frags[0][0] & 0x0F, 0, "single fragment must not set FLAG_SPLIT");
    assert_eq!(&frags[0][1..], &payload[..]);

    // A receiving RNodeHandler must strip the header again.
    let mut rx = RNodeHandler::new();
    let frame = rx.process_lora_packet(&frags[0], -40, 5).expect("complete packet");
    assert_eq!(&frame.data[..], &payload[..]);
}

#[test]
fn ota_split_packet_fragments_and_reassembles() {
    let mut tx = RNodeHandler::new();
    // Bigger than one 254-byte LoRa fragment -> must split.
    let payload: Vec<u8> = (0..500u16).map(|i| (i % 251) as u8).collect();
    let frags = tx.make_ota_fragments(&payload);

    assert_eq!(frags.len(), 2);
    assert!(frags.iter().all(|f| f.len() <= 255));
    let seq = frags[0][0] & 0xF0;
    assert_eq!(frags[0][0], seq | OTA_FLAG_SPLIT, "first fragment: split flag set");
    // RNode firmware writes the very same header on the second frame.
    assert_eq!(frags[1][0], seq | OTA_FLAG_SPLIT, "second fragment: identical header");
    assert_eq!(frags[0].len(), 255);
    assert_eq!(frags[1].len(), 1 + 500 - 254);

    let mut rx = RNodeHandler::new();
    assert!(rx.process_lora_packet(&frags[0], -40, 5).is_none(), "buffering");
    let frame = rx.process_lora_packet(&frags[1], -40, 5).expect("complete");
    assert_eq!(frame.data.len(), 500);
    assert_eq!(&frame.data[..], &payload[..]);
}

#[test]
fn ota_lost_second_half_does_not_poison_the_next_split_packet() {
    let mut rx = RNodeHandler::new();
    // First half of packet A arrives, its second half is lost...
    let mut a1 = vec![0xA1u8];
    a1.extend(std::iter::repeat(0xAA).take(254));
    assert!(rx.process_lora_packet(&a1, -40, 5).is_none());
    // ...then both halves of packet B (another sequence) arrive.
    let mut b1 = vec![0x31u8];
    b1.extend(std::iter::repeat(0xBB).take(254));
    assert!(rx.process_lora_packet(&b1, -40, 5).is_none());
    let frame = rx.process_lora_packet(&[0x31, 1, 2, 3], -40, 5).expect("B complete");
    assert_eq!(frame.data.len(), 257);
    assert!(frame.data[..254].iter().all(|&b| b == 0xBB));
    assert_eq!(&frame.data[254..], &[1, 2, 3]);
}

#[test]
fn ota_stale_split_discarded_by_unrelated_single() {
    let mut rx = RNodeHandler::new();
    // Fragment of a split packet that never completes...
    assert!(rx.process_lora_packet(&[0xA1, 1, 2, 3], -40, 5).is_none());
    // ...then an unrelated single packet (different sequence) arrives.
    let frame = rx.process_lora_packet(&[0x50, 9, 8, 7], -40, 5).unwrap();
    assert_eq!(&frame.data[..], &[9, 8, 7]);
    // And the stale buffer must not leak into later packets.
    let frame = rx.process_lora_packet(&[0x30, 4, 4], -40, 5).unwrap();
    assert_eq!(&frame.data[..], &[4, 4]);
}

#[test]
fn frame_encode_roundtrip() {
    let payload: Vec<u8> = (0..167u8).collect();
    let frame = KissFrame::data_frame(&payload).unwrap();
    let encoded = frame.encode();

    let mut parser = KissParser::new();
    let frames = feed_all(&mut parser, &encoded);
    assert_eq!(frames.len(), 1);
    assert_eq!(&frames[0].data[..], &payload[..]);
}
