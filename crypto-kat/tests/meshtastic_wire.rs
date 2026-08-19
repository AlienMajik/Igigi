//! Wire-type conformance for the Meshtastic TX path.
//!
//! nanopb (the protobuf parser on real Meshtastic nodes) REJECTS a whole
//! message when a known field arrives with the wrong wire type, while
//! desktop protobuf libraries silently shelve it as an "unknown field".
//! That asymmetry hid a live interop bug: Data.dest/source were varint-
//! encoded (schema says fixed32) and every LunarCore transmission was
//! dropped by real nodes with "Invalid protobufs (bad psk?)".
//!
//! These tests walk the actual encoder output and assert every tag matches
//! the wire type mesh.proto declares.

use crypto_kat::meshtastic::{
    protobuf, DataPayload, MeshtasticHandler, PortNum, Position,
};

const WT_VARINT: u8 = 0;
const WT_LEN: u8 = 2;
const WT_32BIT: u8 = 5;

/// Walk `buf` and assert each (field, wire_type) is allowed by the schema.
fn check_wire_types(buf: &[u8], allowed: &[(u32, u8)], what: &str) {
    let mut idx = 0;
    while idx < buf.len() {
        // read tag varint
        let mut tag: u64 = 0;
        let mut shift = 0;
        loop {
            let b = buf[idx];
            idx += 1;
            tag |= ((b & 0x7f) as u64) << shift;
            shift += 7;
            if b & 0x80 == 0 {
                break;
            }
        }
        let field = (tag >> 3) as u32;
        let wt = (tag & 0x07) as u8;
        assert!(
            allowed.contains(&(field, wt)),
            "{}: field {} encoded with wire type {} — not schema-conformant \
             (nanopb on a real node rejects the whole message)",
            what,
            field,
            wt
        );
        match wt {
            WT_VARINT => {
                while buf[idx] & 0x80 != 0 {
                    idx += 1;
                }
                idx += 1;
            }
            WT_LEN => {
                let len = buf[idx] as usize; // payloads here are < 128
                idx += 1 + len;
            }
            WT_32BIT => idx += 4,
            other => panic!("{}: unexpected wire type {}", what, other),
        }
    }
}

/// mesh.proto Data: portnum=1 varint, payload=2 len, want_response=3 varint,
/// dest/source/request_id/reply_id/emoji = 4..8 fixed32, bitfield=9 varint.
const DATA_ALLOWED: &[(u32, u8)] = &[
    (1, WT_VARINT),
    (2, WT_LEN),
    (3, WT_VARINT),
    (4, WT_32BIT),
    (5, WT_32BIT),
    (6, WT_32BIT),
    (7, WT_32BIT),
    (8, WT_32BIT),
    (9, WT_VARINT),
];

#[test]
fn encoded_data_uses_schema_wire_types() {
    let data = DataPayload {
        port: PortNum::TextMessage,
        payload: heapless::Vec::from_slice(b"wire type check").unwrap(),
        want_response: true,
        dest: 0xFFFF_FFFF,
        source: 0xDB84_5651,
        request_id: 0x1234_5678,
        reply_id: 0x9ABC_DEF0,
        emoji: 1,
        ..Default::default()
    };
    let encoded = protobuf::encode_data(&data).unwrap();
    check_wire_types(&encoded, DATA_ALLOWED, "Data");
}

#[test]
fn data_roundtrips_through_own_decoder() {
    let data = DataPayload {
        port: PortNum::Routing,
        payload: heapless::Vec::from_slice(&[0x18, 0x00]).unwrap(),
        request_id: 0xDEAD_BEEF,
        ..Default::default()
    };
    let encoded = protobuf::encode_data(&data).unwrap();
    let decoded = protobuf::decode_data(&encoded).unwrap();
    assert_eq!(decoded.request_id, 0xDEAD_BEEF);
    assert_eq!(decoded.port as u32, PortNum::Routing as u32);
}

/// Real nodes send Data.request_id as fixed32 (every ACK does); the RX
/// parser must read it, not skip it.
#[test]
fn decode_data_accepts_real_fixed32_request_id() {
    // portnum=ROUTING(5), payload=[], request_id fixed32 0xCAFEBABE
    let raw: &[u8] = &[
        0x08, 0x05, // field 1 varint 5
        0x35, 0xBE, 0xBA, 0xFE, 0xCA, // field 6 fixed32
    ];
    let decoded = protobuf::decode_data(raw).unwrap();
    assert_eq!(decoded.request_id, 0xCAFE_BABE);
}

/// mesh.proto Position: latitude_i/longitude_i sfixed32, altitude int32,
/// time/timestamp fixed32, the rest varints.
const POSITION_ALLOWED: &[(u32, u8)] = &[
    (1, WT_32BIT),
    (2, WT_32BIT),
    (3, WT_VARINT),
    (4, WT_32BIT),
    (5, WT_VARINT),
    (6, WT_VARINT),
    (7, WT_32BIT),
    (11, WT_VARINT),
    (12, WT_VARINT),
    (15, WT_VARINT),
    (16, WT_VARINT),
    (17, WT_VARINT),
    (18, WT_VARINT),
    (19, WT_VARINT),
    (22, WT_VARINT),
];

#[test]
fn encoded_position_uses_schema_wire_types() {
    let pos = Position {
        latitude_i: 374_000_000,
        longitude_i: -1_220_000_000,
        altitude: -30,
        time: 1_755_600_000,
        timestamp: 1_755_600_000,
        sats_in_view: 7,
        ..Default::default()
    };
    let encoded = protobuf::encode_position(&pos).unwrap();
    check_wire_types(&encoded, POSITION_ALLOWED, "Position");

    let decoded = protobuf::decode_position(&encoded).unwrap();
    assert_eq!(decoded.latitude_i, 374_000_000);
    assert_eq!(decoded.longitude_i, -1_220_000_000);
    assert_eq!(decoded.altitude, -30);
    assert_eq!(decoded.time, 1_755_600_000);
}

/// Full TX path: create_packet -> header sane, inner Data schema-conformant
/// after decrypting with the same primary channel (CTR is symmetric, and the
/// RX direction against real nodes is already proven on hardware).
#[test]
fn create_packet_payload_is_schema_conformant() {
    let mut h = MeshtasticHandler::new(0xDB84_5651);
    let pkt = h
        .create_packet(0xFFFF_FFFF, PortNum::TextMessage, b"conformance", false)
        .unwrap();

    assert_eq!(&pkt[0..4], &0xFFFF_FFFFu32.to_le_bytes()); // to
    assert_eq!(&pkt[4..8], &0xDB84_5651u32.to_le_bytes()); // from
    let packet_id = u32::from_le_bytes([pkt[8], pkt[9], pkt[10], pkt[11]]);

    let plaintext = h
        .primary_channel
        .decrypt(packet_id, 0xDB84_5651, &pkt[16..])
        .unwrap();
    check_wire_types(&plaintext, DATA_ALLOWED, "create_packet Data");

    let decoded = protobuf::decode_data(&plaintext).unwrap();
    assert_eq!(decoded.payload.as_slice(), b"conformance");
    // Addressing belongs in the LoRa header, not the inner Data.
    assert_eq!(decoded.dest, 0);
    assert_eq!(decoded.source, 0);
}
