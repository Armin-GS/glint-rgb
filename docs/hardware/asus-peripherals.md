# ASUS ROG keyboards, laptops, mats, stands, monitor and coolers (USB)

Driven from `data/protocols/asus-keyboards*.toml`, `asus-claymore*.toml`, `asus-balteus.toml`, `asus-throne.toml`,
`asus-pg43uq.toml`, `asus-coolers.toml`, `asus-strix-scar-2022.toml` and `asus-rog-laptop*.toml`. Mice are in `asus-rog-mouse.md`, motherboards and
ARGB controllers in `asus-aura-usb.md`.

## Commands

| Command | Bytes | Devices | What it does | Storage |
|---|---|---|---|---|
| `C0 81` | Output report `00` (65 bytes): `C0 81`, the number of places not yet sent (one less on the Strix Flare II), `00`, then 15 places of key ID and colour; places past the keys carry ID `FF` | Falchion, Strix Flare, Strix Flare II and Animate, Azoth, Strix Scope, Scope RX, Scope TKL, Scope RX TKL Deluxe, Scope TKL Electro Punk, Scope NX TKL Moonlight White | Colour of each key | Volatile |
| `41 02`, `C0 81` | Output report `00` (65 bytes): `41 02` once at start (Claymore); then per frame eight reports of `C0 81`, `0F` (Claymore) or a count from `90` down by `0F` (Claymore II), `00`, then 15 places of key ID and colour; places past the keys are `FF FF FF FF` | Claymore, Claymore II, each with the numpad on the right or on the left (a model of its own, picked on the device's panel: the key IDs and places differ) | Colour of each key | Volatile |
| `C0 81` | Output report `EE` (65 bytes): `C0 81 00 00`, then 15 LEDs as `00` and the colour | Balteus, Balteus Qi | Colour of every LED | Volatile |
| `C0 81` | Output report `00` (65 bytes): `C0 81`, the report's number, `00`, then 15 (then 3) LEDs as `00` and the colour | Throne, Throne Qi | Colour of every LED | Volatile |
| `02 A1 80` | Feature report `03` (8 bytes): `20 01`, `30 01`, `A0 01`, then `00` with red, `01` with blue, `02` with green | PG43UQ | Colour of the light | Volatile |
| `3B`, `40` | Output report `EC` (65 bytes): `3B 00 FF` (Strix LC) or `3B 00 E3 FF` (Ryujin I) once at start; then `40`, the channel (`00`, or `80` with apply on the Ryujin I), `00`, the count, the colours | Strix LC, Ryujin I | Direct mode, then the colour of each LED | Volatile |
| `5D BC` | Feature report `5D` (64 bytes) on usage page `FF31`, usage `0079`: `BC 00 01 01 01`, the first LED, `10`, then 56 bytes of a colour buffer that holds each key's three bytes at its own offset (each report starts 64 bytes further into it) | ROG Strix Scar (2022) | Colour of every key, 11 reports | Volatile |
| `5D 41`, `5D BC` | Output report `5D` on usage `0079`: the handshake `41` and "ASUS Tech.Inc.", then `05 20 31 00 1A`, once; per frame `BC 01 01 04` and the zones' colours (G513), or `BC 00 01 01 01`, the first key, the count, `00` and 16 keys per report (G533) | ROG laptops with product ID `1866`: G513 or G533, picked on the device's panel | Colour of each zone or key | Volatile |

Nothing else is sent: no effect, profile, brightness, pump, fan or save command (the keyboards'
`50 55`).

## Not driven

- Zephyrus laptops on product ID `1866`: no layout is known for them.

## Tier

Normal (`../safety.md` rule 13): colour reports, and the coolers' volatile direct-mode switch.
