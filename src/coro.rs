//! Korutinalar: JS generatorlari (`function*`, `yield`) uçun alohida stek va
//! kontekst almaştiriş. Kontekst: x19–x30 va sp (yadro switch_context kabi) —
//! nişon softfloat, FP registrlari yöq.
//!
//! Stek 64 KiB ga tekislangan: JS interpretatorining `stack_left()` tekşiruvi
//! (sp & 0xffff) korutina içida ham töğri işlaydi; katta stek uçun esa
//! `STACK_LO` orqali pastki çegara aniq beriladi.

use alloc::boxed::Box;
use core::alloc::Layout;
use core::sync::atomic::{AtomicUsize, Ordering};

unsafe extern "C" {
    fn coro_switch(old: *mut [u64; 13], new: *const [u64; 13]);
}

// Kontekst almaştiriş (yadro switch_context nusxasi): x19–x30, sp.
core::arch::global_asm!(
    ".global coro_switch",
    "coro_switch:",
    "    stp x19, x20, [x0, #0]",
    "    stp x21, x22, [x0, #16]",
    "    stp x23, x24, [x0, #32]",
    "    stp x25, x26, [x0, #48]",
    "    stp x27, x28, [x0, #64]",
    "    stp x29, x30, [x0, #80]",
    "    mov x9, sp",
    "    str x9, [x0, #96]",
    "    ldp x19, x20, [x1, #0]",
    "    ldp x21, x22, [x1, #16]",
    "    ldp x23, x24, [x1, #32]",
    "    ldp x25, x26, [x1, #48]",
    "    ldp x27, x28, [x1, #64]",
    "    ldp x29, x30, [x1, #80]",
    "    ldr x9, [x1, #96]",
    "    mov sp, x9",
    "    ret",
    ".global coro_trampoline",
    "coro_trampoline:",
    "    mov x0, x20",
    "    blr x19",
    "1:  b 1b",
);

unsafe extern "C" {
    fn coro_trampoline();
}

/// Korutina stek ölçami (64 KiB ga karrali va tekislangan).
pub const STACK: usize = 192 * 1024;

/// Joriy korutina stekining pastki çegarasi (0 — oddiy yadro steki).
pub static STACK_LO: AtomicUsize = AtomicUsize::new(0);

pub struct Coro {
    ctx: [u64; 13],
    back: [u64; 13],
    stack: *mut u8,
    pub done: bool,
    f: Option<Box<dyn FnOnce()>>,
    prev_lo: usize,
}

extern "C" fn coro_main(c: *mut Coro) {
    unsafe {
        if let Some(f) = (*c).f.take() {
            f();
        }
        (*c).done = true;
        STACK_LO.store((*c).prev_lo, Ordering::Relaxed);
        coro_switch(&mut (*c).ctx, &(*c).back);
    }
    loop {
        core::hint::spin_loop();
    }
}

impl Coro {
    /// Yangi korutina (hali boşlanmagan). Xotira yetmasa — None.
    pub fn new(f: Box<dyn FnOnce()>) -> Option<Box<Coro>> {
        let lay = Layout::from_size_align(STACK, 64 * 1024).ok()?;
        let stack = unsafe { alloc::alloc::alloc(lay) };
        if stack.is_null() {
            return None;
        }
        let mut c = Box::new(Coro { ctx: [0; 13], back: [0; 13], stack, done: false, f: Some(f), prev_lo: 0 });
        let top = stack as usize + STACK - 16;
        let p: *mut Coro = &mut *c;
        c.ctx[0] = coro_main as *const () as usize as u64; // x19
        c.ctx[1] = p as u64; // x20
        c.ctx[10] = 0; // x29
        c.ctx[11] = coro_trampoline as *const () as usize as u64; // x30
        c.ctx[12] = top as u64; // sp
        Some(c)
    }

    /// Korutinaga ötiş: u `suspend` çaqirguncha yoki tugaguncha işlaydi.
    pub fn resume(&mut self) {
        if self.done {
            return;
        }
        self.prev_lo = STACK_LO.swap(self.stack as usize, Ordering::Relaxed);
        unsafe { coro_switch(&mut self.back, &self.ctx) };
    }

    /// Korutina içidan: çaqiruvçiga qaytiş (keyingi `resume` gaça).
    pub fn suspend(&mut self) {
        STACK_LO.store(self.prev_lo, Ordering::Relaxed);
        unsafe { coro_switch(&mut self.ctx, &self.back) };
    }
}

impl Drop for Coro {
    fn drop(&mut self) {
        // Tugallanmagan korutina stekidagi qiymatlar ozod qilinmaydi (faqat sizib qoladi).
        if let Ok(lay) = Layout::from_size_align(STACK, 64 * 1024) {
            unsafe { alloc::alloc::dealloc(self.stack, lay) };
        }
    }
}
