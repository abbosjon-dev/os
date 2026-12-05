//! Vaqtinçalik VP8 qolipi: haqiqiy dekoder (RFC 6386) yozilmoqda.
use alloc::vec::Vec;
pub struct Vp8 { w: usize, h: usize }
impl Vp8 {
    pub fn new() -> Self { Vp8 { w: 0, h: 0 } }
    pub fn decode(&mut self, _d: &[u8]) -> Result<bool, &'static str> { Err("stub") }
    pub fn width(&self) -> usize { self.w }
    pub fn height(&self) -> usize { self.h }
    pub fn rgb(&self) -> Vec<u32> { Vec::new() }
    pub fn yuv420(&self) -> Vec<u8> { Vec::new() }
}
