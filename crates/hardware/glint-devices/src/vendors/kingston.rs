//! Kingston devices with drivers of their own.

/// Kingston Fury Beast RGB and Renegade RGB memory (DDR4 and DDR5) on the system SMBus, reached
/// through PawnIO by the daemon. Each module answers at one address, 58 to 5F on DDR4 and 60 to
/// 63 on DDR5. Every exchange is framed by a begin byte and an apply byte in register `08`; the
/// colours are single-byte writes, three registers per LED from `50`. Commands:
/// docs/hardware/kingston-fury-ram.md.
pub mod ram {
    use std::ops::RangeInclusive;

    /// The only addresses probed and written, by memory type; SPD, the DDR5 hub and PMIC (48 to
    /// 57) are never among them.
    pub const DDR4: RangeInclusive<u8> = 0x58..=0x5F;
    pub const DDR5: RangeInclusive<u8> = 0x60..=0x63;
    /// Register `08` takes `BEGIN` before an exchange and `END` to apply it.
    pub const APPLY: u8 = 0x08;
    pub const BEGIN: u8 = 0x53;
    pub const END: u8 = 0x44;
    /// Word reads: the signature "FURY", one letter in the high byte of registers 1 to 4, then
    /// the model code in the high byte of register 6.
    pub const SIGNATURE: [u8; 4] = *b"FURY";
    pub const MODEL: u8 = 0x06;
    /// First colour register: red, green, blue of LED 0, then LED 1, and so on.
    pub const COLOURS: u8 = 0x50;
    /// Sent once before the first colours: LED index 0, direct mode (`09` = `10`), direction 1
    /// and brightness 80, framed by begin and apply.
    pub const SETUP: [(u8, u8); 6] = [
        (APPLY, BEGIN),
        (0x0B, 0x00),
        (0x09, 0x10),
        (0x0C, 0x01),
        (0x20, 0x50),
        (APPLY, END),
    ];
    /// LEDs a module has: 10 on DDR4, 12 on DDR5.
    pub const LEDS_DDR4: u16 = 10;
    pub const LEDS_DDR5: u16 = 12;

    /// A DDR5 module's SPD hub (50 to 53 for 60 to 63): byte registers `00` (`51`, an SPD5 hub)
    /// and `80` (above 0) are read, nothing else and never written.
    pub const HUB_TYPE: (u8, u8) = (0x00, 0x51);
    pub const HUB_DATA: u8 = 0x80;

    /// The SPD hub address of the DDR5 module at `address`.
    pub fn hub(address: u8) -> Option<u8> {
        DDR5.contains(&address).then(|| address - 0x10)
    }

    /// Whether `address` is one of the modules' addresses.
    pub fn ours(address: u8) -> bool {
        DDR4.contains(&address) || DDR5.contains(&address)
    }

    /// Whether the firmware's part number is a Kingston Fury module's (they start with `KF`).
    pub fn part(part: &str) -> bool {
        part.starts_with("KF")
    }

    /// The name a model code stands for on DDR4 or DDR5; none for other codes.
    pub fn model(code: u8, ddr5: bool) -> Option<&'static str> {
        match (code, ddr5) {
            (0x10 | 0x15, true) | (0x23, false) => Some("Kingston Fury Beast RGB"),
            (0x12, true) | (0x21, false) => Some("Kingston Fury Beast RGB White"),
            (0x11, true) => Some("Kingston Fury Renegade RGB"),
            _ => None,
        }
    }

    /// Whether a word read is one of the identification reads.
    pub fn read_allowed(address: u8, register: u8) -> bool {
        ours(address) && ((1..=4).contains(&register) || register == MODEL)
    }

    /// Whether a single-byte write is one this driver builds: begin, apply, the setup values, or
    /// a colour byte of an LED the module has.
    pub fn allowed(address: u8, register: u8, value: u8) -> bool {
        let leds = if DDR5.contains(&address) {
            LEDS_DDR5
        } else {
            LEDS_DDR4
        };
        ours(address)
            && (SETUP.contains(&(register, value))
                || (COLOURS..COLOURS + 3 * leds as u8).contains(&register))
    }

    /// The writes that show `colours` (R G B each, missing ones dark) on a module of `leds` LEDs
    /// whose colour registers hold `last` (empty when not known): begin, each colour byte that
    /// differs, apply. `last` then holds the new bytes.
    pub fn writes(colours: &[[u8; 3]], leds: u16, last: &mut Vec<u8>) -> Vec<(u8, u8)> {
        let bytes: Vec<u8> = (0..usize::from(leds))
            .flat_map(|i| colours.get(i).copied().unwrap_or_default())
            .collect();
        let mut out = vec![(APPLY, BEGIN)];
        for (i, &b) in bytes.iter().enumerate() {
            if last.get(i) != Some(&b) {
                out.push((COLOURS + i as u8, b));
            }
        }
        out.push((APPLY, END));
        *last = bytes;
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn frames_send_only_changed_colour_bytes_between_begin_and_apply() {
            let mut last = Vec::new();
            let w = writes(&[[1, 2, 3]], LEDS_DDR5, &mut last);
            assert_eq!(w.len(), 2 + 36, "everything the first time");
            assert_eq!(&w[..4], &[(APPLY, BEGIN), (0x50, 1), (0x51, 2), (0x52, 3)]);
            assert_eq!(w[37], (APPLY, END));
            let w = writes(&[[1, 9, 3]], LEDS_DDR5, &mut last);
            assert_eq!(w, [(APPLY, BEGIN), (0x51, 9), (APPLY, END)]);
            assert!(w.iter().all(|&(r, v)| allowed(0x60, r, v)));
            assert!(SETUP.iter().all(|&(r, v)| allowed(0x58, r, v)));
        }

        #[test]
        fn other_addresses_registers_and_values_are_refused() {
            assert!(!allowed(0x50, APPLY, BEGIN), "SPD");
            assert!(!allowed(0x64, APPLY, BEGIN));
            assert!(!allowed(0x60, 0x09, 0x01), "another mode");
            assert!(!allowed(0x60, APPLY, 0x00));
            assert!(
                allowed(0x60, 0x73, 0) && !allowed(0x60, 0x74, 0),
                "12 LEDs on DDR5"
            );
            assert!(
                allowed(0x58, 0x6D, 0) && !allowed(0x58, 0x6E, 0),
                "10 LEDs on DDR4"
            );
            assert!(read_allowed(0x61, 4) && !read_allowed(0x61, 5) && !read_allowed(0x53, 1));
            assert_eq!(model(0x15, true), Some("Kingston Fury Beast RGB"));
            assert_eq!(model(0x15, false), None);
            assert!(part("KF556C40BBA-16") && !part("CMT32GX5M2B5600C36"));
        }
    }
}
