use super::{DeviceInfo, Grid, KeyboardDriver};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

const MAGIC: &[u8; 4] = b"ORGB";
const PKT_REQUEST_CONTROLLER_COUNT: u32 = 0;
const PKT_REQUEST_CONTROLLER_DATA: u32 = 1;
const PKT_REQUEST_PROTOCOL_VERSION: u32 = 40;
const PKT_SET_CLIENT_NAME: u32 = 50;
const PKT_UPDATE_LEDS: u32 = 1050;
const PKT_SET_CUSTOM_MODE: u32 = 1100;
const DEVICE_TYPE_KEYBOARD: i32 = 5;
const PROTOCOL_VERSION: u32 = 3;
const MIN_FRAME_GAP: Duration = Duration::from_millis(33);

fn send_pkt(stream: &mut TcpStream, dev_idx: u32, pkt_id: u32, data: &[u8]) -> std::io::Result<()> {
    let mut hdr = [0u8; 16];
    hdr[0..4].copy_from_slice(MAGIC);
    hdr[4..8].copy_from_slice(&dev_idx.to_le_bytes());
    hdr[8..12].copy_from_slice(&pkt_id.to_le_bytes());
    hdr[12..16].copy_from_slice(&(data.len() as u32).to_le_bytes());
    stream.write_all(&hdr)?;
    if !data.is_empty() {
        stream.write_all(data)?;
    }
    Ok(())
}

fn recv_pkt(stream: &mut TcpStream) -> std::io::Result<(u32, u32, Vec<u8>)> {
    let mut hdr = [0u8; 16];
    stream.read_exact(&mut hdr)?;
    if &hdr[0..4] != MAGIC {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Bad ORGB magic"));
    }
    let dev = u32::from_le_bytes(hdr[4..8].try_into().unwrap());
    let id = u32::from_le_bytes(hdr[8..12].try_into().unwrap());
    let size = u32::from_le_bytes(hdr[12..16].try_into().unwrap()) as usize;
    let mut data = vec![0u8; size];
    if size > 0 {
        stream.read_exact(&mut data)?;
    }
    Ok((dev, id, data))
}

fn read_u16(b: &[u8], pos: &mut usize) -> Option<u16> {
    if *pos + 2 > b.len() {
        return None;
    }
    let v = u16::from_le_bytes(b[*pos..*pos + 2].try_into().ok()?);
    *pos += 2;
    Some(v)
}

fn read_u32(b: &[u8], pos: &mut usize) -> Option<u32> {
    if *pos + 4 > b.len() {
        return None;
    }
    let v = u32::from_le_bytes(b[*pos..*pos + 4].try_into().ok()?);
    *pos += 4;
    Some(v)
}

fn read_str(b: &[u8], pos: &mut usize) -> Option<String> {
    let len = read_u16(b, pos)? as usize;
    if *pos + len > b.len() {
        return None;
    }
    let s = String::from_utf8_lossy(&b[*pos..*pos + len])
        .trim_end_matches('\0')
        .to_string();
    *pos += len;
    Some(s)
}

struct KbMeta {
    index: u32,
    name: String,
    vendor: String,
    version: String,
    serial: String,
    num_leds: usize,
    cols: usize,
    rows: usize,
    coords: Vec<(usize, usize, usize)>,
}

fn parse_kb(dev_idx: u32, data: &[u8], proto_ver: u32) -> Option<KbMeta> {
    let mut pos = 0usize;
    let _size = read_u32(data, &mut pos)?;
    let dev_type = read_u32(data, &mut pos)? as i32;
    let name = read_str(data, &mut pos)?;
    let vendor = if proto_ver >= 1 {
        read_str(data, &mut pos)?
    } else {
        String::new()
    };
    let _desc = read_str(data, &mut pos)?;
    let version = read_str(data, &mut pos)?;
    let serial = read_str(data, &mut pos)?;
    let _loc = read_str(data, &mut pos)?;

    let num_modes = read_u16(data, &mut pos)? as usize;
    let _active = read_u32(data, &mut pos)?;
    for _ in 0..num_modes {
        let _mname = read_str(data, &mut pos)?;
        pos += if proto_ver >= 3 { 48 } else { 36 };
        let n_colors = read_u16(data, &mut pos)? as usize;
        pos += n_colors * 4;
    }

    let num_zones = read_u16(data, &mut pos)? as usize;
    let mut cols = 0usize;
    let mut rows = 0usize;
    let mut coords = Vec::new();
    let mut zone_off = 0usize;

    for _ in 0..num_zones {
        let _zname = read_str(data, &mut pos)?;
        let _ztype = read_u32(data, &mut pos)?;
        let _lmin = read_u32(data, &mut pos)?;
        let _lmax = read_u32(data, &mut pos)?;
        let lcnt = read_u32(data, &mut pos)? as usize;
        let mat_len = read_u16(data, &mut pos)? as usize;
        if mat_len >= 8 && pos + mat_len <= data.len() && coords.is_empty() {
            let mut mp = pos;
            let mh = read_u32(data, &mut mp)? as usize;
            let mw = read_u32(data, &mut mp)? as usize;
            if mh > 0 && mw > 0 {
                rows = mh;
                cols = mw;
                for r in 0..mh {
                    for c in 0..mw {
                        if mp + 4 <= pos + mat_len {
                            let val = read_u32(data, &mut mp)?;
                            if val != 0xFFFF_FFFF {
                                coords.push((zone_off + val as usize, c, r));
                            }
                        }
                    }
                }
            }
        }
        pos += mat_len;
        zone_off += lcnt;
    }

    let num_leds = read_u16(data, &mut pos)? as usize;
    if dev_type != DEVICE_TYPE_KEYBOARD {
        return None;
    }
    if coords.is_empty() && num_leds > 0 {
        rows = 6;
        cols = ((num_leds + rows - 1) / rows).max(1);
        for i in 0..num_leds {
            coords.push((i, i % cols, i / cols));
        }
    }
    Some(KbMeta {
        index: dev_idx,
        name,
        vendor,
        version,
        serial,
        num_leds,
        cols: cols.max(1),
        rows: rows.max(1),
        coords,
    })
}

pub struct OpenRgbDriver {
    stream: TcpStream,
    meta: KbMeta,
    last_send: Instant,
}

impl OpenRgbDriver {
    pub fn open(host: &str, port: u16) -> Result<Self, String> {
        let addr: SocketAddr = format!("{host}:{port}")
            .parse()
            .map_err(|e| format!("Invalid OpenRGB address: {e}"))?;
        let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(600))
            .map_err(|_| format!("Cannot connect to OpenRGB SDK at {host}:{port}"))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));

        send_pkt(&mut stream, 0, PKT_REQUEST_PROTOCOL_VERSION, &PROTOCOL_VERSION.to_le_bytes())
            .map_err(|e| e.to_string())?;
        let (_, _, vdata) = recv_pkt(&mut stream).map_err(|e| e.to_string())?;
        let sver = if vdata.len() >= 4 {
            u32::from_le_bytes(vdata[..4].try_into().unwrap())
        } else {
            0
        };
        let pver = sver.min(PROTOCOL_VERSION);

        let _ = send_pkt(&mut stream, 0, PKT_SET_CLIENT_NAME, b"PrismKey RGB Studio\0");
        send_pkt(&mut stream, 0, PKT_REQUEST_CONTROLLER_COUNT, &[]).map_err(|e| e.to_string())?;
        let (_, _, cdata) = recv_pkt(&mut stream).map_err(|e| e.to_string())?;
        let count = if cdata.len() >= 4 {
            u32::from_le_bytes(cdata[..4].try_into().unwrap())
        } else {
            0
        };

        for idx in 0..count {
            if send_pkt(&mut stream, idx, PKT_REQUEST_CONTROLLER_DATA, &pver.to_le_bytes()).is_ok()
            {
                if let Ok((_, _, kdata)) = recv_pkt(&mut stream) {
                    if let Some(meta) = parse_kb(idx, &kdata, pver) {
                        let _ = send_pkt(&mut stream, meta.index, PKT_SET_CUSTOM_MODE, &[]);
                        return Ok(Self {
                            stream,
                            meta,
                            last_send: Instant::now() - MIN_FRAME_GAP,
                        });
                    }
                }
            }
        }
        Err("No keyboard found in OpenRGB.".into())
    }
}

impl KeyboardDriver for OpenRgbDriver {
    fn id(&self) -> &'static str {
        "openrgb"
    }
    fn device_info(&self) -> DeviceInfo {
        let short = if self.meta.name.len() > 22 {
            format!("{}...", &self.meta.name[..20])
        } else {
            self.meta.name.clone()
        };
        let vendor = if self.meta.vendor.is_empty() { "N/A" } else { &self.meta.vendor };
        let ver = if self.meta.version.is_empty() { "N/A" } else { &self.meta.version };
        let ser = if self.meta.serial.is_empty() { "N/A" } else { &self.meta.serial };
        let matrix = format!("{}x{} ({} LEDs)", self.meta.cols, self.meta.rows, self.meta.num_leds);
        DeviceInfo {
            short_label: short,
            vendor: vendor.into(),
            product: self.meta.name.clone(),
            connection: "OpenRGB SDK (~30 FPS)".into(),
            vid_pid: "OpenRGB".into(),
            firmware: ver.into(),
            serial: ser.into(),
            matrix: matrix.clone(),
            tooltip: format!(
                "Device: {}\nVendor: {}\nConnection: OpenRGB SDK\nFirmware: {}\nSerial: {}\nMatrix: {}",
                self.meta.name, vendor, ver, ser, matrix
            ),
        }
    }
    fn cols(&self) -> usize {
        self.meta.cols
    }
    fn rows(&self) -> usize {
        self.meta.rows
    }

    fn send_grid(&mut self, grid: &Grid, _force: bool) -> bool {
        let elapsed = self.last_send.elapsed();
        if elapsed < MIN_FRAME_GAP {
            return true;
        }
        let n = self.meta.num_leds;
        let mut payload = Vec::with_capacity(6 + n * 4);
        let data_size = (6 + n * 4) as u32;
        payload.extend_from_slice(&data_size.to_le_bytes());
        payload.extend_from_slice(&(n as u16).to_le_bytes());
        let mut colors = vec![0u8; n * 4];
        #[inline]
        fn led_gamma(v: u8) -> u8 {
            if v == 0 {
                return 0;
            }
            let x = v as f32 / 255.0;
            ((x * x) * 255.0).round().clamp(1.0, 255.0) as u8
        }

        for &(led_idx, c, r) in &self.meta.coords {
            if led_idx < n {
                let sc = (c * grid.cols / self.meta.cols.max(1)).min(grid.cols - 1);
                let sr = (r * grid.rows / self.meta.rows.max(1)).min(grid.rows - 1);
                let rgb = grid.get(sc, sr);
                colors[led_idx * 4] = led_gamma(rgb[0]);
                colors[led_idx * 4 + 1] = led_gamma(rgb[1]);
                colors[led_idx * 4 + 2] = led_gamma(rgb[2]);
            }
        }
        payload.extend_from_slice(&colors);
        self.last_send = Instant::now();
        send_pkt(&mut self.stream, self.meta.index, PKT_UPDATE_LEDS, &payload).is_ok()
    }

    fn close(&mut self) {}
}
