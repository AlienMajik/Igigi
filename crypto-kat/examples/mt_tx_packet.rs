//! Emit a Meshtastic OTA packet exactly as the firmware's TX path builds it,
//! so the bytes can be cross-checked against the official Meshtastic decoder.

use crypto_kat::meshtastic::{MeshtasticHandler, PortNum};

fn main() {
    let mut h = MeshtasticHandler::new(0xDB84_5651);
    let pkt = h
        .create_packet(0xFFFF_FFFF, PortNum::TextMessage, b"host probe", false)
        .expect("create_packet failed");
    let hex: String = pkt.iter().map(|b| format!("{:02x}", b)).collect();
    println!("{}", hex);
}
