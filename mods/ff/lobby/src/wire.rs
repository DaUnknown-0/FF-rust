//! Numbers as Hazel writes them.
/// WritePacked(int): 7 bits per byte, the lowest first; a negative number takes 5 bytes.
pub fn packed(b: &mut Vec<u8>, n: i32) {
    let mut n = n as u32;
    while n > 127 { b.push(n as u8 | 128); n >>= 7; }
    b.push(n as u8);
}
