//! The knob daemon: a Rust port of `xonard`
//! (Copyright 2012-2013 Alessandro Pignotti, GPL-3.0-or-later).
//!
//! The Xonar U1 keeps its knob silent until the host sends it a configuration
//! report over hidraw. This switches the knob on, sets the LEDs, then reads the
//! 16-byte input reports and turns them into volume-up / volume-down / mute key
//! presses through a uinput device.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::mem::size_of;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::{AsRawFd, RawFd};

#[cfg(not(target_pointer_width = "64"))]
compile_error!("the daemon is written for 64-bit Linux (struct input_event layout)");

pub const VENDOR_ID: i16 = 0x0b05;
pub const PRODUCT_ID: i16 = 0x1743;

// ---- ioctl numbers (same formula as <asm-generic/ioctl.h>) -----------------
const IOC_NONE: u32 = 0;
const IOC_WRITE: u32 = 1;
const IOC_READ: u32 = 2;

const fn ioc(dir: u32, ty: u8, nr: u32, size: usize) -> u64 {
    ((dir << 30) | ((size as u32) << 16) | ((ty as u32) << 8) | nr) as u64
}

const HIDIOCGRAWINFO: u64 = ioc(IOC_READ, b'H', 0x03, size_of::<HidrawDevinfo>());
const UI_SET_EVBIT: u64 = ioc(IOC_WRITE, b'U', 100, size_of::<libc::c_int>());
const UI_SET_KEYBIT: u64 = ioc(IOC_WRITE, b'U', 101, size_of::<libc::c_int>());
const UI_DEV_SETUP: u64 = ioc(IOC_WRITE, b'U', 3, size_of::<UinputSetup>());
const UI_DEV_CREATE: u64 = ioc(IOC_NONE, b'U', 1, 0);

// ---- kernel structs -------------------------------------------------------
#[repr(C)]
#[derive(Default)]
struct HidrawDevinfo {
    bustype: u32,
    vendor: i16,
    product: i16,
}

#[repr(C)]
struct InputId {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
}

#[repr(C)]
struct UinputSetup {
    id: InputId,
    name: [u8; 80],
    ff_effects_max: u32,
}

#[repr(C)]
struct InputEvent {
    tv_sec: i64,
    tv_usec: i64,
    type_: u16,
    code: u16,
    value: i32,
}

// If one of these fails to compile, the struct no longer matches the kernel header.
const _: () = assert!(size_of::<HidrawDevinfo>() == 8);
const _: () = assert!(size_of::<UinputSetup>() == 92);
const _: () = assert!(size_of::<InputEvent>() == 24);

const BUS_USB: u16 = 3;
const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const KEY_MUTE: u16 = 113;
const KEY_VOLUMEDOWN: u16 = 114;
const KEY_VOLUMEUP: u16 = 115;

// ---- U1 configuration reports (bit meanings from the original xonard.h) ----
const ENABLE_INTERRUPT: u8 = 1 << 7;
const BLUE_LED_BLINKING: u8 = 3 << 3;
const DISABLE_RED_LED: u8 = 2 << 1;
const BLUE_LED: u8 = 0x13;
const RED_LED: u8 = 0x11;

fn ioctl_ptr<T>(fd: RawFd, req: u64, arg: &mut T) -> io::Result<()> {
    let r = unsafe { libc::ioctl(fd, req as _, arg as *mut T) };
    if r < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn ioctl_int(fd: RawFd, req: u64, val: libc::c_int) -> io::Result<()> {
    let r = unsafe { libc::ioctl(fd, req as _, val) };
    if r < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn ioctl_none(fd: RawFd, req: u64) -> io::Result<()> {
    let r = unsafe { libc::ioctl(fd, req as _, 0) };
    if r < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// The device takes 16-byte output reports without a report number, so hidraw
/// wants a leading 0 byte: 17 bytes in total.
fn send_report(hid: &mut File, cmd: u8, b2: u8, b3: u8, b4: u8) -> io::Result<()> {
    let mut buf = [0u8; 17];
    buf[1] = cmd;
    buf[2] = b2;
    buf[3] = b3;
    buf[4] = b4;
    let n = hid.write(&buf)?;
    if n != buf.len() {
        return Err(io::Error::new(io::ErrorKind::Other, "short write to hidraw"));
    }
    Ok(())
}

fn send_global_conf(hid: &mut File, conf: u8) -> io::Result<()> {
    send_report(hid, 0x02, 0x01, conf, 0)
}

fn send_blink_conf(hid: &mut File, led: u8, duty_a: u8, duty_total: u8) -> io::Result<()> {
    send_report(hid, led, 0x02, duty_a, duty_total)
}

// ---- uinput ---------------------------------------------------------------
struct Uinput {
    file: File,
}

impl Uinput {
    fn create(name: &str, vendor: u16, product: u16) -> io::Result<Uinput> {
        let file = OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open("/dev/uinput")?;
        let fd = file.as_raw_fd();
        ioctl_int(fd, UI_SET_EVBIT, EV_KEY as libc::c_int)?;
        ioctl_int(fd, UI_SET_EVBIT, EV_SYN as libc::c_int)?;
        for key in [KEY_VOLUMEUP, KEY_VOLUMEDOWN, KEY_MUTE] {
            ioctl_int(fd, UI_SET_KEYBIT, key as libc::c_int)?;
        }
        let mut setup = UinputSetup {
            id: InputId {
                bustype: BUS_USB,
                vendor,
                product,
                version: 1,
            },
            name: [0u8; 80],
            ff_effects_max: 0,
        };
        let bytes = name.as_bytes();
        let n = bytes.len().min(79);
        setup.name[..n].copy_from_slice(&bytes[..n]);
        ioctl_ptr(fd, UI_DEV_SETUP, &mut setup)?;
        ioctl_none(fd, UI_DEV_CREATE)?;
        Ok(Uinput { file })
    }

    fn emit(&mut self, type_: u16, code: u16, value: i32) -> io::Result<()> {
        let ev = InputEvent {
            tv_sec: 0,
            tv_usec: 0,
            type_,
            code,
            value,
        };
        let bytes = unsafe {
            std::slice::from_raw_parts(&ev as *const InputEvent as *const u8, size_of::<InputEvent>())
        };
        self.file.write_all(bytes)
    }

    fn key_press(&mut self, code: u16) -> io::Result<()> {
        self.emit(EV_KEY, code, 1)?;
        self.emit(EV_KEY, code, 0)?;
        self.emit(EV_SYN, 0, 0)
    }
}

// ---- knob decoding (pure logic, covered by the tests below) ----------------
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Knob {
    Up,
    Down,
    Mute,
}

/// Byte 6 of a report: bits 0-1 = rotary position (gray code), bit 2 = button.
pub struct KnobDecoder {
    wheel_pos: i32,
    pressed: bool,
}

const WHEEL_MAP: [i32; 4] = [0, 1, 3, 2];

impl KnobDecoder {
    pub fn new() -> KnobDecoder {
        KnobDecoder {
            wheel_pos: -1,
            pressed: false,
        }
    }

    pub fn feed(&mut self, byte6: u8) -> Vec<Knob> {
        let mut out = Vec::new();
        let new_pos = WHEEL_MAP[(byte6 & 3) as usize];
        if self.wheel_pos != -1 && self.wheel_pos != new_pos {
            if (self.wheel_pos + 1) % 4 == new_pos {
                out.push(Knob::Up);
            } else if (self.wheel_pos - 1 + 4) % 4 == new_pos {
                out.push(Knob::Down);
            }
            // Anything else is a two-step jump; the original only logged it.
        }
        self.wheel_pos = new_pos;
        let pressed = byte6 & 4 != 0;
        if pressed && !self.pressed {
            out.push(Knob::Mute);
        }
        self.pressed = pressed;
        out
    }
}

// ---- main loop ------------------------------------------------------------
pub fn run(path: &str) -> Result<(), String> {
    let mut hid = OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("opening {}: {}", path, e))?;
    let fd = hid.as_raw_fd();

    let mut info = HidrawDevinfo::default();
    ioctl_ptr(fd, HIDIOCGRAWINFO, &mut info)
        .map_err(|e| format!("reading device info of {}: {}", path, e))?;
    // Never write to anything but the Xonar U1.
    if info.vendor != VENDOR_ID || info.product != PRODUCT_ID {
        return Err(format!(
            "{} is not an Asus Xonar U1 (vendor {:04x}, product {:04x})",
            path, info.vendor as u16, info.product as u16
        ));
    }
    eprintln!("xonard: found Xonar U1 on {}", path);

    let mut ui = Uinput::create("Asus Xonar U1 knob", VENDOR_ID as u16, PRODUCT_ID as u16)
        .map_err(|e| format!("creating the uinput device (is the uinput module loaded?): {}", e))?;

    send_global_conf(&mut hid, ENABLE_INTERRUPT | BLUE_LED_BLINKING | DISABLE_RED_LED)
        .map_err(|e| format!("sending the configuration: {}", e))?;
    send_blink_conf(&mut hid, BLUE_LED, 100, 200)
        .map_err(|e| format!("sending the blue LED configuration: {}", e))?;
    // Adding one to the time ON eliminates flickering (comment from the original).
    send_blink_conf(&mut hid, RED_LED, 101, 100)
        .map_err(|e| format!("sending the red LED configuration: {}", e))?;
    eprintln!("xonard: knob enabled");

    let mut decoder = KnobDecoder::new();
    let mut buf = [0u8; 16];
    loop {
        let n = match hid.read(&mut buf) {
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("reading {}: {}", path, e)),
        };
        if n == 0 {
            return Err(format!("{} was closed", path));
        }
        if n < 7 {
            continue;
        }
        for event in decoder.feed(buf[6]) {
            let code = match event {
                Knob::Up => KEY_VOLUMEUP,
                Knob::Down => KEY_VOLUMEDOWN,
                Knob::Mute => KEY_MUTE,
            };
            if let Err(e) = ui.key_press(code) {
                eprintln!("xonard: sending key event failed: {}", e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotating_clockwise_gives_up_and_wraps() {
        let mut d = KnobDecoder::new();
        assert!(d.feed(0).is_empty()); // first report only sets the start position
        assert_eq!(d.feed(1), vec![Knob::Up]);
        assert_eq!(d.feed(3), vec![Knob::Up]);
        assert_eq!(d.feed(2), vec![Knob::Up]);
        assert_eq!(d.feed(0), vec![Knob::Up]);
    }

    #[test]
    fn rotating_counter_clockwise_gives_down() {
        let mut d = KnobDecoder::new();
        assert!(d.feed(0).is_empty());
        assert_eq!(d.feed(2), vec![Knob::Down]);
        assert_eq!(d.feed(3), vec![Knob::Down]);
    }

    #[test]
    fn button_gives_one_mute_per_press() {
        let mut d = KnobDecoder::new();
        assert!(d.feed(0).is_empty());
        assert_eq!(d.feed(4), vec![Knob::Mute]);
        assert!(d.feed(4).is_empty());
        assert!(d.feed(0).is_empty());
        assert_eq!(d.feed(4), vec![Knob::Mute]);
    }

    #[test]
    fn ioctl_numbers_match_the_kernel_headers() {
        assert_eq!(HIDIOCGRAWINFO, 0x8008_4803);
        assert_eq!(UI_SET_EVBIT, 0x4004_5564);
        assert_eq!(UI_SET_KEYBIT, 0x4004_5565);
        assert_eq!(UI_DEV_SETUP, 0x405c_5503);
        assert_eq!(UI_DEV_CREATE, 0x5501);
    }
}
