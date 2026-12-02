//! Fizik sahifa (frame) allokatori — bitmap asosida.
//! Har bir bit bitta 4 KiB sahifani bildiradi: 0 = böş, 1 = band.
//! Bitmapning özi yadrodan keyingi birinçi böş joyga joylaştiriladi.

use super::{PAGE_SIZE, align_up};
use crate::sync::SpinLock;

struct FrameAllocator {
    base: usize,
    pages: usize,
    bitmap: *mut u64,
    words: usize,
    hint: usize,
    free: usize,
}

unsafe impl Send for FrameAllocator {}

static FRAMES: SpinLock<Option<FrameAllocator>> = SpinLock::new(None);

impl FrameAllocator {
    fn is_used(&self, i: usize) -> bool {
        unsafe { *self.bitmap.add(i / 64) & (1 << (i % 64)) != 0 }
    }

    fn set(&mut self, i: usize, used: bool) {
        let w = unsafe { &mut *self.bitmap.add(i / 64) };
        if used {
            *w |= 1 << (i % 64);
        } else {
            *w &= !(1 << (i % 64));
        }
    }

    fn alloc(&mut self) -> Option<usize> {
        for n in 0..self.words {
            let wi = (self.hint + n) % self.words;
            let w = unsafe { *self.bitmap.add(wi) };
            if w != u64::MAX {
                let i = wi * 64 + w.trailing_ones() as usize;
                if i >= self.pages {
                    continue;
                }
                self.set(i, true);
                self.free -= 1;
                self.hint = wi;
                return Some(self.base + i * PAGE_SIZE);
            }
        }
        None
    }

    fn alloc_contiguous(&mut self, count: usize) -> Option<usize> {
        let mut run = 0;
        for i in 0..self.pages {
            if self.is_used(i) {
                run = 0;
                continue;
            }
            run += 1;
            if run == count {
                let first = i + 1 - count;
                for j in first..=i {
                    self.set(j, true);
                }
                self.free -= count;
                return Some(self.base + first * PAGE_SIZE);
            }
        }
        None
    }

    fn free(&mut self, pa: usize) {
        assert!(pa >= self.base && pa % PAGE_SIZE == 0, "notöğri frame: {:#x}", pa);
        let i = (pa - self.base) / PAGE_SIZE;
        assert!(i < self.pages && self.is_used(i), "ikki marta böşatiş: {:#x}", pa);
        self.set(i, false);
        self.free += 1;
    }
}

/// `reserved_end` gaça bölgan hamma narsa (DTB, yadro) band deb belgilanadi.
/// Bitmap yadrodan keyingi birinçi joyga, `avoid` dagi hududlar (EFI runtime, ACPI
/// jadvallari) ustiga tuşmaydigan qilib qöyiladi — aks holda ularni nollab yuborardi.
pub fn init(ram_start: usize, ram_size: usize, reserved_end: usize, avoid: &[[u64; 2]]) {
    let pages = ram_size / PAGE_SIZE;
    let words = pages.div_ceil(64);
    let bitmap = bitmap_place(align_up(reserved_end, PAGE_SIZE), words * 8, avoid) as *mut u64;
    unsafe { core::ptr::write_bytes(bitmap, 0, words) };

    let mut fa = FrameAllocator { base: ram_start, pages, bitmap, words, hint: 0, free: pages };
    let used_end = align_up(bitmap as usize + words * 8, PAGE_SIZE);
    for i in 0..(used_end - ram_start) / PAGE_SIZE {
        fa.set(i, true);
        fa.free -= 1;
    }
    // Oxirgi sözdagi mavjud bölmagan sahifalar ham "band".
    for i in pages..words * 64 {
        fa.set(i, true);
    }
    *FRAMES.lock() = Some(fa);
}

/// `len` baytli bitmap uçun `start` dan boşlab `avoid` hududlari bilan kesişmaydigan joy.
fn bitmap_place(mut start: usize, len: usize, avoid: &[[u64; 2]]) -> usize {
    loop {
        let end = start + len;
        match avoid.iter().find(|&&[a, b]| (a as usize) < end && (b as usize) > start) {
            Some(&[_, b]) => start = align_up(b as usize, PAGE_SIZE),
            None => return start,
        }
    }
}

/// [start, end) dagi sahifalarni band deb belgilaydi (masalan, EFI runtime / ACPI hududlari).
pub fn reserve(start: usize, end: usize) {
    with(|fa| {
        let lo = start.max(fa.base);
        let hi = end.min(fa.base + fa.pages * PAGE_SIZE);
        let mut pa = lo & !(PAGE_SIZE - 1);
        while pa < hi {
            let i = (pa - fa.base) / PAGE_SIZE;
            if !fa.is_used(i) {
                fa.set(i, true);
                fa.free -= 1;
            }
            pa += PAGE_SIZE;
        }
    })
}

fn with<R>(f: impl FnOnce(&mut FrameAllocator) -> R) -> R {
    f(FRAMES.lock().as_mut().expect("frame allokatori işga tuşirilmagan"))
}

/// Bitta nollangan 4 KiB sahifa.
pub fn alloc_zeroed() -> Option<usize> {
    let pa = with(|fa| fa.alloc())?;
    unsafe { core::ptr::write_bytes(pa as *mut u8, 0, PAGE_SIZE) };
    Some(pa)
}

pub fn alloc_contiguous(count: usize) -> Option<usize> {
    with(|fa| fa.alloc_contiguous(count))
}

/// Sahifani qaytaradi. Avval u nollanadi: jarayon maʼlumotlari, kalitlar va
/// parollar keyingi egasiga (boşqa jarayonga) ötib qolmasin.
pub fn free(pa: usize) {
    unsafe { core::ptr::write_bytes(pa as *mut u8, 0, PAGE_SIZE) };
    with(|fa| fa.free(pa))
}

/// (böş sahifalar, jami sahifalar)
pub fn stats() -> (usize, usize) {
    with(|fa| (fa.free, fa.pages))
}

/// Self-test: 4 GiB dan yuqoridagi böş sahifani ajratib, unga yozib/öqib, böşatadi
/// (katta RAM li VPS: 1 GiB bloklar xaritasi va bitmap butun RAM ni qamraşini tekşiradi).
/// RAM 4 GiB gaça yetmasa — `Ok(None)`. Muvaffaqiyatda — tekşirilgan sahifa manzili.
pub fn self_test_high() -> Result<Option<usize>, &'static str> {
    const FOUR_GIB: usize = 1 << 32;
    // Bitmap joylaşuvi: band hududlar ustiga tuşmaydi (zanjir: biri ikkinçisiga ötkazadi)
    let avoid = [[0x5000u64, 0x6800], [0x7000, 0x8000]];
    if bitmap_place(0x1000, 0x2000, &[]) != 0x1000
        || bitmap_place(0x1000, 0x2000, &avoid[..1]) != 0x1000
        || bitmap_place(0x4000, 0x2000, &avoid) != 0x8000
        || bitmap_place(0x6800, 0x800, &avoid) != 0x6800
    {
        return Err("bitmap EFI/ACPI band hududlari ustiga joylaşadi");
    }
    let pa = with(|fa| {
        let end = fa.base + fa.pages * PAGE_SIZE;
        if end <= FOUR_GIB {
            return None;
        }
        // Yuqori hududning oxiridan qidiramiz — oddiy ajratiş u yerga kamdan-kam yetadi.
        let first = (FOUR_GIB.max(fa.base) - fa.base) / PAGE_SIZE;
        let i = (first..fa.pages).rev().find(|&i| !fa.is_used(i))?;
        fa.set(i, true);
        fa.free -= 1;
        Some(fa.base + i * PAGE_SIZE)
    });
    let Some(pa) = pa else { return Ok(None) };
    let words = PAGE_SIZE / 8;
    let p = pa as *mut u64;
    for k in 0..words {
        unsafe { core::ptr::write_volatile(p.add(k), (pa as u64) ^ (k as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)) };
    }
    for k in 0..words {
        if unsafe { core::ptr::read_volatile(p.add(k)) } != (pa as u64) ^ (k as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) {
            return Err("4 GiB dan yuqoridagi sahifaga yozilgan qiymat öqilmadi");
        }
    }
    let (free0, _) = stats();
    free(pa);
    if stats().0 != free0 + 1 {
        return Err("sahifa böşatilmadi");
    }
    if (0..words).any(|k| unsafe { core::ptr::read_volatile(p.add(k)) } != 0) {
        return Err("böşatilgan sahifa nollanmadi");
    }
    Ok(Some(pa))
}
