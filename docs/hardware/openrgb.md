# OpenRGB (lights through its SDK server)

While OpenRGB runs, Shimmer RGB opens no device itself: the motherboard and mouse are left to
OpenRGB, and every device OpenRGB drives is lit through OpenRGB's SDK server on this PC (TCP port
6742). Two programs writing to the same device would fight; OpenRGB then owns the
hardware and Shimmer RGB is one of its clients. The probe tools still refuse to run beside OpenRGB.

Shimmer RGB looks for OpenRGB every 5 s. When OpenRGB starts, Shimmer RGB lets go of the board and
mouse without writing to them and connects to the SDK server (started on OpenRGB's SDK Server tab),
trying every 5 s until it answers. When OpenRGB quits, Shimmer RGB opens them again and shows what
should be showing. The other lighting apps on the conflict list (SignalRGB, Armoury Crate,
G-Helper, iCUE, NZXT CAM, MSI Center's Mystic Light service, MSI Dragon Center, Alienware Command Center, AlienFX tools) make Shimmer RGB let go of the devices the same way until they quit; running when Shimmer
RGB starts, they stop it from starting.

## Packets

Every packet starts with a 16-byte header: `ORGB`, then the device index, the packet id and the
payload size, each a 32-bit little-endian integer. Shimmer RGB asks for protocol version 4 and reads
the version the server answers (a server that does not answer is version 0).

| Id | Packet | Payload Shimmer RGB sends | Reply read |
|---|---|---|---|
| 40 | Protocol version | its version, 4 | the server's version |
| 50 | Client name | `Shimmer RGB` and a zero | none |
| 0 | Device count | none | the count |
| 1 | Device data | the agreed version (none at version 0) | name and zones; later fields are not read |
| 1100 | Set custom mode | none | none |
| 1051 | Zone colours | payload size (all of it), zone index, LED count (16 bits), then red, green, blue and a zero for each LED | none |

The server sends packet 100 (device list changed, no payload) on its own; Shimmer RGB then reads the
device list again.

No other packet is ever built. In particular Shimmer RGB never sends update mode (1101), save mode
(1102), resize zone (1000), segment, profile, settings or plugin packets, so it changes no mode,
zone size or saved setting in OpenRGB or on a device. The packet builder refuses any id outside
the table.

## Storage

| What | Storage |
|---|---|
| Set custom mode | Switches the device to its direct (or nearest custom) mode, as OpenRGB's own effects do; sent once per device before its first colours |
| Zone colours | Shown until the next colours; Shimmer RGB sends a zone its colours when they change (at most at its frame rate), and black to every zone it lit when the PC sleeps, OpenRGB stops owning the devices, or Shimmer RGB quits |

## Zones

Each zone with LEDs becomes an output on the Devices page, keyed by device name and zone name (a
second device of the same name is `<name> #2`), so its place on the canvas returns after a
restart. A zone whose LED count is 0 (an ARGB header OpenRGB has not been told the size of) is
left out until its size is set in OpenRGB. Shimmer RGB always sends a zone exactly as many colours
as OpenRGB reports LEDs.

## Tier

Caution (`../safety.md` rule 13): "Set custom mode" goes to each device once before its first colours; the device's own driver and safeguards are OpenRGB's.
