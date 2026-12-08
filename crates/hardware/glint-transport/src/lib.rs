//! Byte-level transports to devices (HID, USB, network sockets) and the record transport used by
//! tests and dry runs. Knows nothing about protocols or devices.

pub use hidapi::HidDevice;
use std::collections::VecDeque;
use std::io;

/// A HID device as drivers see it: feature reports, plus output and input reports. Byte 0 is the
/// report ID.
pub trait Hid {
    fn send_feature(&mut self, report: &[u8]) -> io::Result<()>;
    /// Fills `report` (byte 0 set to the report ID by the caller) and returns the length read.
    fn get_feature(&mut self, report: &mut [u8]) -> io::Result<usize>;
    fn write(&mut self, report: &[u8]) -> io::Result<()>;
    /// Reads one input report; 0 bytes when nothing arrived within `timeout_ms`.
    fn read(&mut self, report: &mut [u8], timeout_ms: i32) -> io::Result<usize>;
}

/// Keeps every report sent and answers reads from queued replies: unit tests and dry runs. With no
/// reply queued, a read fails, so a dry run never invents device data.
#[derive(Default)]
pub struct Record {
    pub sent: Vec<Vec<u8>>,
    pub replies: VecDeque<Vec<u8>>,
}

impl Hid for Record {
    fn send_feature(&mut self, report: &[u8]) -> io::Result<()> {
        self.sent.push(report.to_vec());
        Ok(())
    }

    fn get_feature(&mut self, report: &mut [u8]) -> io::Result<usize> {
        let reply = self
            .replies
            .pop_front()
            .ok_or_else(|| io::Error::other("dry run: no reply queued"))?;
        let n = reply.len().min(report.len());
        report[..n].copy_from_slice(&reply[..n]);
        Ok(n)
    }

    fn write(&mut self, report: &[u8]) -> io::Result<()> {
        self.send_feature(report)
    }

    fn read(&mut self, report: &mut [u8], _timeout_ms: i32) -> io::Result<usize> {
        self.get_feature(report)
    }
}

impl Hid for hidapi::HidDevice {
    fn send_feature(&mut self, report: &[u8]) -> io::Result<()> {
        self.send_feature_report(report).map_err(io::Error::other)
    }

    fn get_feature(&mut self, report: &mut [u8]) -> io::Result<usize> {
        self.get_feature_report(report).map_err(io::Error::other)
    }

    fn write(&mut self, report: &[u8]) -> io::Result<()> {
        hidapi::HidDevice::write(self, report)
            .map(drop)
            .map_err(io::Error::other)
    }

    fn read(&mut self, report: &mut [u8], timeout_ms: i32) -> io::Result<usize> {
        self.read_timeout(report, timeout_ms)
            .map_err(io::Error::other)
    }
}

/// One HID collection as Windows lists it. Serial numbers and device paths are left out: they
/// identify one unit, and nothing here needs them.
#[derive(Clone, Debug, PartialEq)]
pub struct HidInfo {
    pub vid: u16,
    pub pid: u16,
    pub usage_page: u16,
    pub usage: u16,
    /// USB interface number (-1 when Windows gives none).
    pub interface: i32,
    pub maker: String,
    pub product: String,
}

/// Every HID collection plugged in: its IDs and usages from Windows and the maker and product
/// names every USB device reports. No device is opened for writing and no command is sent.
pub fn hid_list() -> io::Result<Vec<HidInfo>> {
    let api = hidapi::HidApi::new().map_err(io::Error::other)?;
    let text = |s: Option<&str>| s.unwrap_or_default().trim().to_string();
    Ok(api
        .device_list()
        .map(|d| HidInfo {
            vid: d.vendor_id(),
            pid: d.product_id(),
            usage_page: d.usage_page(),
            usage: d.usage(),
            interface: d.interface_number(),
            maker: text(d.manufacturer_string()),
            product: text(d.product_string()),
        })
        .collect())
}

/// Opens the first HID collection with this vendor ID, one of `pids`, on USB interface
/// `interface` with this usage page (any usage), for devices whose vendor channel is known by its
/// interface.
pub fn open_hid_interface(
    vid: u16,
    pids: &[u16],
    interface: i32,
    usage_page: u16,
) -> io::Result<(hidapi::HidDevice, u16)> {
    let api = hidapi::HidApi::new().map_err(io::Error::other)?;
    let info = api
        .device_list()
        .find(|d| {
            d.vendor_id() == vid
                && pids.contains(&d.product_id())
                && d.interface_number() == interface
                && d.usage_page() == usage_page
        })
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no matching HID interface"))?;
    Ok((
        info.open_device(&api).map_err(io::Error::other)?,
        info.product_id(),
    ))
}

/// Opens the first HID collection with this vendor ID, one of `pids`, this usage page and usage.
/// Matching both keeps us on the vendor lighting collection, never a keyboard, mouse or LampArray one.
pub fn open_hid(
    vid: u16,
    pids: &[u16],
    usage_page: u16,
    usage: u16,
) -> io::Result<(hidapi::HidDevice, u16)> {
    let api = hidapi::HidApi::new().map_err(io::Error::other)?;
    let info = api
        .device_list()
        .find(|d| {
            d.vendor_id() == vid
                && pids.contains(&d.product_id())
                && d.usage_page() == usage_page
                && d.usage() == usage
        })
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no matching HID interface"))?;
    Ok((
        info.open_device(&api).map_err(io::Error::other)?,
        info.product_id(),
    ))
}

/// Opens the first HID collection with these IDs whose interface, usage page and usage match
/// where given.
pub fn open_hid_match(
    vid: u16,
    pid: u16,
    interface: Option<i32>,
    usage_page: Option<u16>,
    usage: Option<u16>,
) -> io::Result<hidapi::HidDevice> {
    let api = hidapi::HidApi::new().map_err(io::Error::other)?;
    let info = api
        .device_list()
        .find(|d| {
            (d.vendor_id(), d.product_id()) == (vid, pid)
                && interface.is_none_or(|i| d.interface_number() == i)
                && usage_page.is_none_or(|u| d.usage_page() == u)
                && usage.is_none_or(|u| d.usage() == u)
        })
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no matching HID interface"))?;
    info.open_device(&api).map_err(io::Error::other)
}
