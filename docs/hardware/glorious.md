# Glorious wireless mice (USB)

Driven from `data/protocols/glorious-wireless.toml` (through the dongle) and
`glorious-wireless-wired.toml` (on the cable). Every report is a feature report of 65 bytes with
report ID 0, on HID interface 2. One LED zone.

| Command | Bytes | Devices | What it does | Storage |
|---|---|---|---|---|
| Colour | `00 00 02 08 02 00 01 FF 04 00 09`, the colour | Model O and Model D Wireless | Colour of the mouse | Volatile |
| Apply | `00 00 02 02 02 02 01 FF`, then `00 00 02 02 02 02 00 FF` | The same mice on the cable | Shows the colour | Volatile |

No DPI, polling rate, effect or save command is sent.

## Tier

Normal (`../safety.md` rule 13): volatile colour reports only.
