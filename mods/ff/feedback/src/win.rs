//! What Windows knows about this process.
#[repr(C)]
#[derive(Default)]
struct Memory { size: u32, faults: u32, sizes: [usize; 9] }
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn GetProcessTimes(process: isize, start: *mut i64, end: *mut i64, kernel: *mut i64, user: *mut i64) -> i32;
    fn GetSystemTimeAsFileTime(now: *mut i64);
    fn K32GetProcessMemoryInfo(process: isize, out: *mut Memory, size: u32) -> i32;
}
/// Now, in steps of 100 ns since 1601.
pub fn clock() -> i64 { let mut t = 0; unsafe { GetSystemTimeAsFileTime(&mut t); } t }
/// When the process was started, on the same clock.
pub fn start_time() -> Option<i64> { let (mut t, mut x) = (0, [0; 3]); let [a, b, c] = &mut x; (unsafe { GetProcessTimes(GetCurrentProcess(), &mut t, a, b, c) } != 0).then_some(t) }
/// Private bytes in MB.
pub fn private_mb() -> f32 { let mut m = Memory::default(); unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, size_of::<Memory>() as u32); } m.sizes[8] as f32 / 1048576.0 }

#[cfg(test)]
mod tests {
    #[test]
    fn this_process() {
        assert!(super::clock() > super::start_time().unwrap());
        assert!((0.5..4000.0).contains(&super::private_mb()));
    }
}
