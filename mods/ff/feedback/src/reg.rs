//! The few things of the Windows registry that are needed here.
use core::ptr::{null, null_mut};

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(root: usize, path: *const u16, options: u32, access: u32, key: *mut usize) -> i32;
    fn RegCreateKeyExW(root: usize, path: *const u16, zero: u32, class: *const u16, options: u32, access: u32, security: *const u8, key: *mut usize, made: *mut u32) -> i32;
    fn RegEnumKeyExW(key: usize, i: u32, name: *mut u16, len: *mut u32, zero: *mut u32, class: *mut u16, class_len: *mut u32, time: *mut u64) -> i32;
    fn RegQueryValueExW(key: usize, name: *const u16, zero: *mut u32, kind: *mut u32, data: *mut u8, len: *mut u32) -> i32;
    fn RegSetValueExW(key: usize, name: *const u16, zero: u32, kind: u32, data: *const u8, len: u32) -> i32;
    fn RegCloseKey(key: usize) -> i32;
}
pub const CURRENT_USER: usize = 0x8000_0001;
pub const LOCAL_MACHINE: usize = 0x8000_0002;
const READ: u32 = 0x2_0019;
const WRITE: u32 = 0x2_0006;
const EXPAND: u32 = 2;
const DWORD: u32 = 4;

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
fn check(code: i32) -> std::io::Result<()> { if code == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(code)) } }

pub struct Key(usize);
impl Drop for Key { fn drop(&mut self) { unsafe { RegCloseKey(self.0); } } }
impl Key {
    /// For reading, None when it does not exist.
    pub fn open(root: usize, path: &str) -> Option<Key> { let mut k = 0; (unsafe { RegOpenKeyExW(root, wide(path).as_ptr(), 0, READ, &mut k) } == 0).then_some(Key(k)) }
    /// For reading and writing; made when it does not exist.
    pub fn create(root: usize, path: &str) -> std::io::Result<Key> { let mut k = 0; check(unsafe { RegCreateKeyExW(root, wide(path).as_ptr(), 0, null(), 0, READ | WRITE, null(), &mut k, null_mut()) })?; Ok(Key(k)) }
    pub fn below(&self, path: &str) -> Option<Key> { Key::open(self.0, path) }
    pub fn names(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut name = [0u16; 256];
        loop {
            let mut n = name.len() as u32;
            if unsafe { RegEnumKeyExW(self.0, out.len() as u32, name.as_mut_ptr(), &mut n, null_mut(), null_mut(), null_mut(), null_mut()) } != 0 { return out; }
            out.push(String::from_utf16_lossy(&name[..n as usize]));
        }
    }
    /// The bytes of a value, whatever kind it has.
    fn value(&self, name: &str) -> Option<Vec<u8>> {
        let (name, mut n) = (wide(name), 0);
        unsafe {
            if RegQueryValueExW(self.0, name.as_ptr(), null_mut(), null_mut(), null_mut(), &mut n) != 0 { return None; }
            let mut b = vec![0; n as usize];
            if RegQueryValueExW(self.0, name.as_ptr(), null_mut(), null_mut(), b.as_mut_ptr(), &mut n) != 0 { return None; }
            b.truncate(n as usize);
            Some(b)
        }
    }
    pub fn has(&self, name: &str) -> bool { self.value(name).is_some() }
    pub fn text(&self, name: &str) -> Option<String> { let b = self.value(name)?; Some(String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>())) }
    pub fn number(&self, name: &str) -> Option<u32> { Some(u32::from_le_bytes(self.value(name)?.try_into().ok()?)) }
    pub fn set_number(&self, name: &str, v: u32) -> std::io::Result<()> { check(unsafe { RegSetValueExW(self.0, wide(name).as_ptr(), 0, DWORD, (&raw const v).cast(), 4) }) }
    /// Text with %NAMES% in it.
    pub fn set_expand(&self, name: &str, v: &str) -> std::io::Result<()> { let v = wide(v); check(unsafe { RegSetValueExW(self.0, wide(name).as_ptr(), 0, EXPAND, v.as_ptr().cast(), v.len() as u32 * 2) }) }
}
