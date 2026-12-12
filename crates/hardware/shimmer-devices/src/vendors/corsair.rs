//! Corsair lighting hubs of the Lighting Node family (Lighting Node Core and Pro, Commander Pro,
//! LS100, LT100, the Obsidian 1000D and Spec-Omega RGB cases) and the Zalman Z-Sync, which uses
//! the same commands: ARGB channels, driven LED by
//! LED, and Corsair DDR4 memory (`ram`). Only lighting commands are sent; the Commander Pro's
//! fan and sensor side is never touched. Commands: docs/hardware/corsair-lighting-node.md.

use shimmer_transport::Hid;
use std::io;

pub const VID: u16 = 0x1B1C;
/// Bytes in every output report, report ID 0 included, and in each reply.
pub const LEN: usize = 65;
const REPLY: usize = 17;
/// Most LEDs a channel takes (fewer on the LT100 and LS100, `max_leds`).
pub const MAX_CHANNEL_LEDS: usize = 204;
const PER_REPORT: usize = 50;
/// The mutex every app sharing these hubs takes before each command and its reply.
pub const MUTEX: &str = "Global\\CorsairLinkReadWriteGuardMutex";
/// LEDs of the Spec-Omega's case, on channel 0.
pub const CASE_LEDS: u16 = 30;

/// Each hub: vendor ID, product ID, name and number of channels.
pub const PRODUCTS: [(u16, u16, &str, u8); 8] = [
    (VID, 0x0C0B, "Corsair Lighting Node Pro", 2),
    (VID, 0x0C10, "Corsair Commander Pro", 2),
    (VID, 0x0C1A, "Corsair Lighting Node Core", 1),
    (VID, 0x0C1E, "Corsair LS100 Lighting Kit", 2),
    (VID, 0x0C23, "Corsair LT100", 1),
    (VID, 0x1D00, "Corsair Obsidian 1000D", 2),
    (VID, 0x1D04, "Corsair Spec-Omega RGB", 2),
    (0x1C57, 0x7ED0, "Zalman Z-Sync", 8),
];

/// The name and channel count of a driven product.
pub fn product(vid: u16, pid: u16) -> Option<(&'static str, u8)> {
    PRODUCTS
        .iter()
        .find(|p| (p.0, p.1) == (vid, pid))
        .map(|p| (p.2, p.3))
}

/// Each channel's fixed LEDs on a hub of product `pid` with `channels` channels: the
/// Spec-Omega's case on channel 0; 0 for a channel the user sets up.
pub fn fixed(pid: u16, channels: u8) -> Vec<u16> {
    let mut f = vec![0; usize::from(channels)];
    if pid == 0x1D04 {
        f[0] = CASE_LEDS;
    }
    f
}

/// Most LEDs a channel of product `pid` takes.
pub fn max_leds(pid: u16) -> usize {
    match pid {
        0x0C23 => 108,
        0x0C1E => 138,
        // shortcut: 24 per channel keeps all eight inside the hub's 192 LEDs in total; a
        // total per hub would let one channel take up to 40
        0x7ED0 => 24,
        _ => MAX_CHANNEL_LEDS,
    }
}

fn report(bytes: &[u8]) -> [u8; LEN] {
    let mut p = [0u8; LEN];
    p[1..1 + bytes.len()].copy_from_slice(bytes);
    p
}

/// The request sent once when a hub of product `pid` is opened: the Lighting Node Pro's
/// firmware request (`02`); none for the others.
pub fn hello(pid: u16) -> Option<[u8; LEN]> {
    (pid == 0x0C0B).then(|| report(&[0x02]))
}

/// Appends one frame of a hub of product `pid` to `out`: each lit channel's reports as `channel`
/// builds them, then `33 FF`, which shows the colours. No lit channel, no reports.
pub fn frame(pid: u16, colours: &[Vec<[u8; 3]>], out: &mut Vec<[u8; LEN]>) {
    for (ch, c) in colours.iter().enumerate() {
        channel(pid, ch as u8, c, out);
    }
    if !out.is_empty() {
        out.push(report(&[0x33, 0xFF]));
    }
}

/// Appends one channel's reports to `out`: software control of the port (`38`, channel, `02`),
/// on the LT100 and LS100 the start of a colour stream (`34`, channel), then per 50 LEDs one
/// report for each of red, green and blue (`32`, channel, first LED, count, 0 to 2, the
/// values; at half brightness on the LT100). Colours past `max_leds` are left out; no colours,
/// no reports.
pub fn channel(pid: u16, channel: u8, colours: &[[u8; 3]], out: &mut Vec<[u8; LEN]>) {
    let colours = &colours[..colours.len().min(max_leds(pid))];
    if colours.is_empty() {
        return;
    }
    out.push(report(&[0x38, channel, 0x02]));
    if matches!(pid, 0x0C23 | 0x0C1E) {
        out.push(report(&[0x34, channel]));
    }
    let scale = |v: u8| if pid == 0x0C23 { v / 2 } else { v };
    for (n, chunk) in colours.chunks(PER_REPORT).enumerate() {
        for c in 0..3 {
            let mut p = report(&[0x32, channel, (n * PER_REPORT) as u8, chunk.len() as u8, c]);
            for (i, rgb) in chunk.iter().enumerate() {
                p[6 + i] = scale(rgb[usize::from(c)]);
            }
            out.push(p);
        }
    }
}

/// Sends one report and reads its reply, as the hubs expect.
pub fn send<H: Hid>(dev: &mut H, p: &[u8; LEN]) -> io::Result<()> {
    if !allowed(p) {
        return Err(io::Error::other(
            "a Corsair report outside the allowed commands",
        ));
    }
    dev.write(p)?;
    dev.read(&mut [0u8; REPLY], 15).map(|_| ())
}

/// Whether a report may be sent: the firmware request, port control set to software, the
/// stream start, colours and `33 FF`, as this module builds them. Anything else (effects, LED
/// counts, the hardware port state, fan and sensor commands) is refused here.
pub fn allowed(p: &[u8]) -> bool {
    let zeros = |from: usize| p[from..].iter().all(|&b| b == 0);
    p.len() == LEN
        && p[0] == 0
        && match p[1] {
            0x02 => zeros(2),
            0x38 => p[2] < 2 && p[3] == 0x02 && zeros(4),
            0x34 => p[2] < 2 && zeros(3),
            0x32 => {
                let n = usize::from(p[4]);
                p[2] < 2
                    && usize::from(p[3]) + n <= MAX_CHANNEL_LEDS
                    && n <= PER_REPORT
                    && p[5] < 3
                    && zeros(6 + n)
            }
            0x33 => p[2] == 0xFF && zeros(3),
            _ => false,
        }
}

/// Corsair memory with lighting on the system SMBus, reached through PawnIO by the daemon:
/// Vengeance RGB Pro and the Dominator family (Dominator Platinum RGB, Vengeance RGB Pro SL, RT
/// and RS on DDR4; Dominator Platinum RGB and Vengeance RGB on DDR5). Each module answers at one
/// address, 58 to 5F on DDR4 and 18 to 1B on DDR5; the daemon reads its vendor and model bytes,
/// then sends only the direct colour block writes below. Commands: docs/hardware/corsair-ram.md.
pub mod ram {
    use std::ops::RangeInclusive;

    /// The only addresses probed and written, by memory type; SPD, the DDR5 hub and PMIC (48 to
    /// 57) are never among them.
    pub const DDR4: RangeInclusive<u8> = 0x58..=0x5F;
    pub const DDR5: RangeInclusive<u8> = 0x18..=0x1B;

    /// Whether `address` is one of the modules' addresses.
    pub fn ours(address: u8) -> bool {
        DDR4.contains(&address) || DDR5.contains(&address)
    }

    pub const VENDOR: u8 = 0x43;
    pub const MODEL: u8 = 0x44;
    /// Direct colour buffer, first 32 bytes and the rest.
    pub const BLOCK_1: u8 = 0x31;
    pub const BLOCK_2: u8 = 0x32;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub enum Kind {
        /// Vendor byte 1C, model 4: 10 LEDs, one 32-byte block.
        VengeancePro,
        /// Vendor byte 1B, model 3 or 4: 12 LED slots in 38 bytes over two blocks.
        Dominator,
    }

    /// The kind a module's vendor and model bytes name; none for anything else (including
    /// Vengeance RGB Pro firmware before model 4, which has no direct colours).
    pub fn kind(vendor: u8, model: u8) -> Option<Kind> {
        match (vendor, model) {
            (0x1C, 4) => Some(Kind::VengeancePro),
            (0x1B, 3 | 4) => Some(Kind::Dominator),
            _ => None,
        }
    }

    /// Name and LED count; the Dominator family is told apart by the part number's first three
    /// letters, which the firmware lists for every module (`X5` after the size marks DDR5).
    pub fn model(kind: Kind, part: &str) -> (&'static str, u16) {
        match (kind, part.get(..3)) {
            (Kind::VengeancePro, _) => ("Corsair Vengeance RGB Pro", 10),
            (Kind::Dominator, Some("CMH")) if part.contains("X5") => ("Corsair Vengeance RGB", 10),
            (Kind::Dominator, Some("CMH")) => ("Corsair Vengeance RGB Pro SL", 10),
            (Kind::Dominator, Some("CMN")) => ("Corsair Vengeance RGB RT", 10),
            (Kind::Dominator, Some("CMG")) => ("Corsair Vengeance RGB RS", 6),
            (Kind::Dominator, _) => ("Corsair Dominator Platinum RGB", 12),
        }
    }

    /// CRC-8 (polynomial 07, start 0) the modules check each colour buffer against.
    fn crc8(data: &[u8]) -> u8 {
        data.iter().fold(0, |crc, &b| {
            (0..8).fold(
                crc ^ b,
                |c, _| {
                    if c & 0x80 != 0 { c << 1 ^ 0x07 } else { c << 1 }
                },
            )
        })
    }

    /// The block writes (register, bytes) that show `colours`, R G B each, missing ones dark:
    /// LED-count byte (`0A` or `0C`), the colours, then the CRC of everything before it.
    pub fn writes(kind: Kind, colours: &[[u8; 3]]) -> Vec<(u8, Vec<u8>)> {
        let slots = if kind == Kind::VengeancePro { 10 } else { 12 };
        let mut data = vec![slots as u8];
        for i in 0..slots {
            data.extend(colours.get(i).copied().unwrap_or_default());
        }
        data.push(crc8(&data));
        let rest = data.split_off(32.min(data.len()));
        let mut out = vec![(BLOCK_1, data)];
        if !rest.is_empty() {
            out.push((BLOCK_2, rest));
        }
        out
    }

    /// Whether a block write is one `writes` builds, with a matching CRC.
    pub fn allowed(address: u8, register: u8, data: &[u8]) -> bool {
        ours(address)
            && match (register, data.len(), data.first()) {
                (BLOCK_1, 32, Some(0x0A)) => crc8(&data[..31]) == data[31],
                (BLOCK_1, 32, Some(0x0C)) | (BLOCK_2, 6, _) => true,
                _ => false,
            }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn crc_matches_the_modules_table() {
            // the CRC-8 table for polynomial 07 starts 00 07 0E 09 and ends F3
            assert_eq!(
                [0u8, 1, 2, 3, 255].map(|b| crc8(&[b])),
                [0, 7, 0x0E, 0x09, 0xF3]
            );
        }

        #[test]
        fn vengeance_pro_takes_one_block_and_dominator_two() {
            let w = writes(Kind::VengeancePro, &[[1, 2, 3]; 10]);
            assert_eq!(w.len(), 1);
            assert_eq!((w[0].0, w[0].1.len()), (BLOCK_1, 32));
            assert_eq!(&w[0].1[..4], &[0x0A, 1, 2, 3]);
            assert_eq!(w[0].1[31], crc8(&w[0].1[..31]));
            assert!(allowed(0x58, w[0].0, &w[0].1));
            let w = writes(Kind::Dominator, &[[9, 9, 9]; 6]);
            assert_eq!((w[0].1.len(), w[1].0, w[1].1.len()), (32, BLOCK_2, 6));
            assert_eq!(w[0].1[0], 0x0C);
            assert_eq!(w[0].1[19], 0, "past the RS's six LEDs: dark");
            let all: Vec<u8> = w.iter().flat_map(|(_, d)| d.clone()).collect();
            assert_eq!(all[37], crc8(&all[..37]));
            assert!(w.iter().all(|(r, d)| allowed(0x5F, *r, d)));
        }

        #[test]
        fn other_addresses_registers_and_bad_crcs_are_refused() {
            let mut w = writes(Kind::VengeancePro, &[]).remove(0).1;
            assert!(!allowed(0x50, BLOCK_1, &w), "SPD");
            assert!(!allowed(0x58, 0x20, &w), "another register");
            w[5] ^= 1;
            assert!(!allowed(0x58, BLOCK_1, &w), "CRC");
            assert_eq!(kind(0x1C, 3), None, "old firmware");
            assert_eq!(
                model(Kind::Dominator, "CMG16GX4M2E3200C16"),
                ("Corsair Vengeance RGB RS", 6)
            );
            let w = writes(Kind::Dominator, &[]);
            assert!(w.iter().all(|(r, d)| allowed(0x1B, *r, d)), "DDR5");
            assert!(!allowed(0x1C, w[0].0, &w[0].1) && !allowed(0x57, w[0].0, &w[0].1));
            assert_eq!(
                model(Kind::Dominator, "CMH32GX5M2B5600C36"),
                ("Corsair Vengeance RGB", 10)
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shimmer_transport::Record;

    #[test]
    fn a_frame_gets_port_control_colour_planes_then_one_show() {
        let mut out = Vec::new();
        let colours: Vec<[u8; 3]> = (0..60u8).map(|i| [i, 100, 200]).collect();
        frame(0x0C0B, &[colours.clone(), colours], &mut out);
        assert_eq!(out.len(), 2 * 7 + 1, "two channels, then one show");
        assert_eq!(&out[0][..4], &[0, 0x38, 0, 0x02]);
        assert_eq!(
            &out[1][..8],
            &[0, 0x32, 0, 0, 50, 0, 0, 1],
            "red of LEDs 0 to 49"
        );
        assert_eq!(&out[2][..7], &[0, 0x32, 0, 0, 50, 1, 100]);
        assert_eq!(&out[4][..8], &[0, 0x32, 0, 50, 10, 0, 50, 51]);
        assert_eq!(out[4][16], 0, "nothing past LED 60");
        assert_eq!(&out[7][..4], &[0, 0x38, 1, 0x02]);
        assert_eq!(&out[14][..4], &[0, 0x33, 0xFF, 0]);
        assert!(out.iter().all(|p| allowed(p)));
        out.clear();
        frame(0x0C0B, &[Vec::new(), Vec::new()], &mut out);
        assert!(out.is_empty(), "nothing lit, nothing sent");
    }

    #[test]
    fn the_lt100_starts_its_stream_and_halves_its_colours() {
        let mut out = Vec::new();
        frame(0x0C23, &[vec![[200, 100, 50]; 120]], &mut out);
        assert_eq!(&out[1][..4], &[0, 0x34, 0, 0]);
        assert_eq!(&out[2][6..8], &[100, 100], "red at half");
        assert_eq!(
            out.iter().filter(|p| p[1] == 0x32).count(),
            3 * 3,
            "108 LEDs at most"
        );
        assert!(out.iter().all(|p| allowed(p)));
        assert_eq!(fixed(0x1D04, 2), [CASE_LEDS, 0]);
        assert!(hello(0x0C0B).is_some_and(|p| allowed(&p)) && hello(0x0C10).is_none());
    }

    #[test]
    fn each_report_waits_for_its_reply_and_others_are_refused() {
        let mut dev = Record {
            replies: vec![vec![0; REPLY]].into(),
            ..Default::default()
        };
        send(&mut dev, &report(&[0x33, 0xFF])).unwrap();
        assert!(dev.replies.is_empty());
        let fan = report(&[0x23, 0x00, 0x07, 0xD0]);
        assert!(send(&mut dev, &fan).is_err());
        assert!(!allowed(&report(&[0x38, 0, 0x01])), "hardware control");
        assert!(!allowed(&report(&[0x35, 0])), "an effect");
        assert!(!allowed(&report(&[0x3A, 0, 0, 60])), "LED count");
    }
}
