//! Airtime bookkeeping and timing rules, as stock firmware computes them:
//! channel utilisation (last minute), our transmit share (last hour), the
//! contention slot, the rebroadcast delay and the retransmit interval.

/// Time on air of a LoRa frame, in milliseconds (Semtech AN1200.13).
/// `cr` is the coding-rate denominator (5..=8); explicit header, CRC on.
pub fn lora_airtime_ms(payload_len: usize, sf: u8, bw_hz: u32, cr: u8, preamble: u16) -> u32 {
    if bw_hz == 0 || !(5..=12).contains(&sf) {
        return 0;
    }
    let sym_us = ((1u64 << sf) * 1_000_000) / bw_hz as u64;
    // Low data rate optimisation is on when a symbol lasts 16 ms or more.
    let de: i64 = if sym_us >= 16_000 { 1 } else { 0 };
    let sf = sf as i64;
    let num = 8 * payload_len as i64 - 4 * sf + 28 + 16;
    let den = 4 * (sf - 2 * de);
    let blocks = if num > 0 { (num + den - 1) / den } else { 0 };
    let payload_syms = 8 + blocks * (cr.clamp(5, 8) as i64);
    // Preamble is n + 4.25 symbols.
    let total_q = (preamble as u64 * 4 + 17) + payload_syms as u64 * 4;
    ((total_q * sym_us) / 4000) as u32
}

/// Contention slot, ms: CAD (2.5 symbols) + propagation, turnaround and
/// processing (7.6 ms). Stock `computeSlotTimeMsec`.
pub fn slot_time_ms(sf: u8, bw_hz: u32) -> u32 {
    if bw_hz == 0 {
        return 30;
    }
    let sym_us = ((1u64 << sf.min(12)) * 1_000_000) / bw_hz as u64;
    ((sym_us * 5 / 2 + 7_600) / 1000) as u32
}

const CW_MIN: i32 = 3;
const CW_MAX: i32 = 8;

/// Contention window size for a packet received at `snr` (dB): weak
/// receptions get a small window, so the far edge rebroadcasts first.
pub fn cw_size(snr: f32) -> u32 {
    let s = (snr as i32).clamp(-20, 10);
    ((s + 20) * (CW_MAX - CW_MIN) / 30 + CW_MIN) as u32
}

/// Delay before a CLIENT rebroadcasts a packet heard at `snr`: always
/// after the routers' window, then SNR-weighted. `random` is any u32.
pub fn rebroadcast_delay_ms(snr: f32, slot_ms: u32, random: u32) -> u32 {
    let window = 1u32 << cw_size(snr);
    2 * CW_MAX as u32 * slot_ms + (random % window) * slot_ms
}

/// The routers' window: ahead of every client.
pub fn router_delay_ms(snr: f32, slot_ms: u32, random: u32) -> u32 {
    (random % (2 * cw_size(snr))) * slot_ms
}

/// After every router and client that might repeat the same packet.
pub fn late_delay_ms(slot_ms: u32) -> u32 {
    (2 * CW_MAX as u32 + (1 << CW_MAX)) * slot_ms
}

/// How long to wait for an acknowledgement before sending again. Stock
/// `getRetransmissionMsec` at low channel utilisation.
pub fn retransmit_ms(packet_airtime_ms: u32, slot_ms: u32) -> u32 {
    let cw = (1u32 << CW_MIN) + 2 * CW_MAX as u32 + (1u32 << ((CW_MAX + CW_MIN) / 2));
    2 * packet_airtime_ms + cw * slot_ms + 4_500
}

/// Rolling airtime counters: six 10-second buckets of channel activity and
/// sixty 1-minute buckets of our own transmit time.
pub struct AirTime {
    busy: [u32; 6],
    tx: [u32; 60],
    busy_period: u32,
    tx_period: u32,
}

impl Default for AirTime {
    fn default() -> Self {
        Self::new()
    }
}

impl AirTime {
    pub const fn new() -> Self {
        Self { busy: [0; 6], tx: [0; 60], busy_period: 0, tx_period: 0 }
    }

    fn roll(&mut self, now_ms: u32) {
        let bp = now_ms / 10_000;
        let steps = bp.wrapping_sub(self.busy_period).min(6);
        for i in 0..steps {
            self.busy[((self.busy_period + 1 + i) % 6) as usize] = 0;
        }
        self.busy_period = bp;
        let tp = now_ms / 60_000;
        let steps = tp.wrapping_sub(self.tx_period).min(60);
        for i in 0..steps {
            self.tx[((self.tx_period + 1 + i) % 60) as usize] = 0;
        }
        self.tx_period = tp;
    }

    /// A frame from someone else occupied the channel for `ms`.
    pub fn add_rx(&mut self, now_ms: u32, ms: u32) {
        self.roll(now_ms);
        let i = (self.busy_period % 6) as usize;
        self.busy[i] = self.busy[i].saturating_add(ms);
    }

    /// We transmitted for `ms`.
    pub fn add_tx(&mut self, now_ms: u32, ms: u32) {
        self.add_rx(now_ms, ms);
        let i = (self.tx_period % 60) as usize;
        self.tx[i] = self.tx[i].saturating_add(ms);
    }

    /// Percent of the last minute the channel was in use.
    pub fn channel_utilization(&mut self, now_ms: u32) -> f32 {
        self.roll(now_ms);
        (self.busy.iter().sum::<u32>() as f32 / 60_000.0 * 100.0).min(100.0)
    }

    /// Percent of the last hour spent transmitting.
    pub fn air_util_tx(&mut self, now_ms: u32) -> f32 {
        self.roll(now_ms);
        (self.tx.iter().sum::<u32>() as f32 / 3_600_000.0 * 100.0).min(100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn airtime_matches_known_values() {
        // SF11 BW250 CR4/5, 16-symbol preamble, 20 bytes:
        // (16 + 4.25 + 8 + 4*5) symbols of 8.192 ms = 395.3 ms.
        let t20 = lora_airtime_ms(20, 11, 250_000, 5, 16);
        assert!((394..=396).contains(&t20), "{t20}");
        // SF7 BW125 CR4/5 preamble 8, 10 bytes: 41.2 ms (LoRaWAN classic).
        let t = lora_airtime_ms(10, 7, 125_000, 5, 8);
        assert!((40..=42).contains(&t), "{t}");
        // SF12 BW125 (LDRO on) CR4/8, 50 bytes, preamble 16:
        // (20.25 + 8 + 10*8) symbols of 32.768 ms = 3547 ms.
        let t = lora_airtime_ms(50, 12, 125_000, 8, 16);
        assert!((3545..=3549).contains(&t), "{t}");
        assert_eq!(lora_airtime_ms(10, 4, 125_000, 5, 8), 0);
    }

    #[test]
    fn stock_timing_for_longfast() {
        // Stock logs "Slot time: 28 msec" for LongFast.
        let slot = slot_time_ms(11, 250_000);
        assert_eq!(slot, 28);
        assert_eq!(cw_size(-20.0), 3);
        assert_eq!(cw_size(10.0), 8);
        assert_eq!(cw_size(-5.0), 5);
        assert_eq!(cw_size(40.0), 8);
        // Weakest reception: right after the router window.
        assert_eq!(rebroadcast_delay_ms(-20.0, slot, 0), 448);
        assert!(rebroadcast_delay_ms(-20.0, slot, 7) <= 448 + 7 * slot);
        // Strong reception can wait up to 2^8 slots more.
        assert_eq!(rebroadcast_delay_ms(10.0, slot, 255), 448 + 255 * slot);
        assert_eq!(retransmit_ms(400, slot), 800 + 56 * 28 + 4500);
    }

    #[test]
    fn utilisation_windows_roll_off() {
        let mut a = AirTime::new();
        a.add_rx(1_000, 3_000);
        a.add_tx(12_000, 600);
        assert!((a.channel_utilization(15_000) - 6.0).abs() < 0.01);
        assert!((a.air_util_tx(15_000) - 600.0 / 36_000.0).abs() < 0.001);
        // A minute on, the channel figure has aged out; the hourly one has not.
        assert_eq!(a.channel_utilization(80_000), 0.0);
        assert!(a.air_util_tx(80_000) > 0.0);
        assert_eq!(a.air_util_tx(3_700_000), 0.0);
        // Long idle gaps (and counter wrap) do not misbehave.
        a.add_tx(u32::MAX - 5, 100);
        assert!(a.channel_utilization(3) >= 0.0);
    }
}
