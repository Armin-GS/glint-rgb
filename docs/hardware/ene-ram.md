# ENE lighting controllers: memory and ASUS Aura motherboards (SMBus)

Memory from G.Skill (Trident Z RGB, Trident Z5 RGB and Neo), TeamGroup (T-Force Delta and XTREEM),
ADATA XPG, GeIL and others, and ASUS Aura motherboard controllers at the same addresses. Driven by
`crates/hardware/shimmer-devices/src/vendors/ene.rs` (`ram`), from the daemon
(`apps/rgbd/src/devices/smbus.rs`), under the same conditions as Corsair memory
(`corsair-ram.md`), and only while Settings > General shows "I understand" ticked for these
controllers. The switch is read when the daemon starts.

## Before anything is sent

- Moving: while a quick write at 77 is answered (at most 8 times), the module there is checked
  for the XTREEM mark. The first address of its list where a quick write is not answered becomes
  its new address: slot index (0 to 7) to `80F8`, then the address shifted left by one to
  `80F9` (XTREEM: `E0F8`, `E0F9`). 1 ms after each step.
  - ENE list: 39, 3A, 3B, 3C, 3D, 3E, 3F, 40, 4F, 66, 67, 70, 71, 72, 73, 74, 75, 76.
  - XTREEM list: 39, 3A, 67, 70, 71, 72, 73, 75, 76.
- XTREEM modules: at each XTREEM address, words `F01C` = `0000` and `4000` = `7742`, then plain
  registers `9B` to `9F` = `1B` to `1F` and `A0` = `20`. 15 LEDs.
- Other controllers: at each ENE address, and on an AMD bus at 4E as well (where ASUS boards
  also put their controller; nothing is ever moved there), that answers a quick write, the name (`1000`, 16 bytes)
  must be one below and the maker string (`1030`, 21 bytes) must not hold "Micron". The name and
  the configuration table (`1C00`, 64 bytes; byte 2 is the LED count) are read again, up to 20
  times, until the name is known and the count is below 15.
- With DDR5 memory, an address from 48 up to 48 plus the number of memory slots belongs to a
  module's power controller and is skipped, for moving and for looking.
- All of this happens once per start of the daemon, never after sleep, holding the SMBus mutex.

## Commands

16-bit registers are reached by selecting them with a word write to command `00` (high byte
first), then reading command `81` (twice for a word), writing command `01` or block-writing
command `03`.

| Command | Register | Bytes | What it does | Storage |
|---|---|---|---|---|
| Write, at 77 | `80F8` then `80F9` (XTREEM `E0F8`, `E0F9`) | slot, address × 2 | Moves the module until power is removed | Volatile |
| Write | `8020` (XTREEM: `E020`) | `01` (XTREEM: `00`, then `01`) | Direct colours on; once before the first frame | Volatile |
| Block write | from `8000` (`LED-0116`, `AUMA0-E8K4-0101`, `DIMM_LED-0102`, `DIMM_LED-0103`) or `8100` (`AUDA0-E6K5-0101`, `AUMA0-E6K5-0104` to `0106`); XTREEM from `E300` | R B G per LED, 15 bytes a block (XTREEM 30) | Direct colours | Volatile |
| Write | `802F` (XTREEM: `E02F`) | `01` (XTREEM: `A0`) | Shows the colours sent; after every frame | Volatile |

Colours from `8000` stop at 10 LEDs, before `8020`; from `8100` at 14 LEDs, before the effect
colours. The guard refuses every other register and value; in particular `80A0` = `AA` (save),
the mode, speed, direction and effect colour registers, any move outside the lists above, and
anything at 48 to 57 other than these transfers at 4E and 4F.

## Tier

Risky (`../safety.md` rule 13). Memory with these controllers has been reported failing to boot
or losing SPD data after lighting software moved or probed it, mostly on DDR5 and around sleep and
repeated scans. Modules are moved once per daemon start and never after sleep, no SPD is read, and
nothing is probed until the switch is ticked.
