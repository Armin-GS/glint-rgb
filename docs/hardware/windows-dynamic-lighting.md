# Windows Dynamic Lighting (lamp arrays through Windows)

Windows 11 drives HID LampArray devices (keyboards, mice and other parts that describe their lamps
to Windows) itself, and lets apps light them through its `Windows.Devices.Lights` interface. While
Shimmer RGB drives the devices itself (no other lighting app runs), it lights every lamp array
Windows lists, except the Gigabyte RGB Fusion 2 controllers, which it takes from Windows and
drives directly (turning their Dynamic Lighting mode off), and ASUS laptop keyboards, whose lamp
array it writes itself (`asus-laptops.md`), so they never get colours twice. Every
other device with a lamp array is lit through Windows. While another app owns the devices (OpenRGB, or an app on the conflict
list), Shimmer RGB lets go of the arrays after turning them dark.

## Who may light the arrays

Windows decides which app lights an array at a time. An app in the foreground may light the
arrays; a program in the background only when it has package identity, declares itself a
lighting app, and the user puts it first under Background light control in Settings,
Personalization, Dynamic Lighting. `rgbd.exe` has no window, so without that identity Windows
does not let it light the arrays. The Devices page shows this with the dot beside "Windows
Dynamic Lighting": steady when Windows lets Shimmer RGB light them, pulsing when it does not.

Package identity is opt-in and needs the Windows SDK:

1. Build with `powershell -ExecutionPolicy Bypass -File tools\package.ps1 -Identity`. `rgbd.exe`
   then carries a manifest naming the package in `packaging\AppxManifest.xml`; the normal build
   carries none.
2. In a PowerShell run as administrator: `powershell -ExecutionPolicy Bypass -File tools\identity.ps1`.
   It packs the manifest into `dist\ShimmerRGB.msix`, signs it with a self-signed certificate made
   for this PC (trusted under the machine's Trusted People), and registers it with the program
   files left in `dist\Shimmer RGB`.
3. Start Shimmer RGB again and choose it under Background light control.

`tools\identity.ps1 -Remove` unregisters the package and deletes the certificate. The package
turns off file and registry redirection, so `rgbd.exe` keeps using `%APPDATA%\Shimmer RGB` like the
window.

## What is sent

| Call | Storage |
|---|---|
| List lamp arrays, open one by id, read its vendor and product ids, lamp count, lamp positions, bounding box, shortest update interval and availability | Read only |
| Set the colours of every lamp by index | Shown until the next colours; nothing is saved on the device |

Colours are sent only when they change, and no sooner after the last update than the array's
shortest update interval. When lighting stops (the PC sleeps, another app takes the devices, or
Shimmer RGB quits) every array gets black. Shimmer RGB looks for added or removed arrays every 10 s
and asks every second whether Windows lets it light them.

## Outputs

Each array becomes an output on the Devices page (numbers 44 to 59), keyed by its vendor and
product ids in hex (`VVVV:PPPP`, a second of the same product `VVVV:PPPP #2`), so its place on
the canvas returns after a restart. Its lamps are placed where the array reports them, in mm from the centre of its
bounding box; an array whose box is empty becomes a strip.

## Tier

Normal (`../safety.md` rule 13): colours through Windows' own API only.
