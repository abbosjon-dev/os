//! Video ijroçisi: WebM (VP8 video + Vorbis audio) va AVI (MJPEG).
//! Kadrlar vaqt böyiça kerak bölganda dekodlanadi; qidiriş (seek) — eng yaqin kalit
//! kadrdan qayta dekodlaş orqali.

use super::{avi, mkv, vp8};
use crate::image::Image;
use alloc::vec::Vec;

enum Src {
    Vp8 { dec: vp8::Vp8, frames: Vec<mkv::Frame> },
    Mjpeg { frames: Vec<(Image, u32)>, times: Vec<u64> },
}

pub struct Player {
    data: Vec<u8>,
    src: Src,
    pub w: usize,
    pub h: usize,
    pub duration_ms: u64,
    /// Dekodlangan audio yöli (Vorbis)
    pub audio: Option<crate::audio::Clip>,
    /// Joriy kadr (0x00RRGGBB)
    pub frame: Vec<u32>,
    /// Keyingi dekodlanadigan kadr
    next: usize,
    /// Joriy kadr vaqti (ms)
    pub shown_ms: u64,
    pub codec: &'static str,
}

impl Player {
    pub fn open(data: Vec<u8>) -> Option<Player> {
        if mkv::is_mkv(&data) {
            let wm = mkv::parse(&data)?;
            let vt = wm.tracks.iter().find(|t| t.kind == 1 && t.codec == "V_VP8")?;
            let vnum = vt.num;
            let frames: Vec<mkv::Frame> = wm.frames.iter().copied().filter(|f| f.track == vnum && f.len > 0).collect();
            if frames.is_empty() {
                return None;
            }
            // audio: Vorbis
            let audio = wm.tracks.iter().find(|t| t.kind == 2 && t.codec == "A_VORBIS").and_then(|at| {
                let mut pk = mkv::xiph_headers(&at.private)?;
                if pk.len() != 3 {
                    return None;
                }
                for f in wm.frames.iter().filter(|f| f.track == at.num) {
                    pk.push(data.get(f.off..f.off + f.len)?.to_vec());
                }
                crate::audio::vorbis_packets(&pk)
            });
            let dur = wm.duration_ms.max(frames.last().map(|f| f.ts_ms.max(0) as u64).unwrap_or(0));
            let mut p = Player { src: Src::Vp8 { dec: vp8::Vp8::new(), frames }, w: vt.w as usize, h: vt.h as usize, duration_ms: dur, audio, frame: Vec::new(), next: 0, shown_ms: 0, codec: "VP8", data };
            p.update(0);
            if p.frame.is_empty() {
                return None;
            }
            return Some(p);
        }
        if avi::is_avi(&data) {
            let frames = super::decode_frames(&data)?;
            let (w, h) = (frames[0].0.w, frames[0].0.h);
            let mut times = Vec::with_capacity(frames.len());
            let mut t = 0u64;
            for f in &frames {
                times.push(t);
                t += f.1 as u64;
            }
            let mut p = Player { data: Vec::new(), src: Src::Mjpeg { frames, times }, w, h, duration_ms: t, audio: None, frame: Vec::new(), next: 0, shown_ms: 0, codec: "MJPEG" };
            p.update(0);
            return Some(p);
        }
        None
    }

    /// `t_ms` vaqtigaça kadrlarni dekodlaydi; kadr özgargan bölsa — true.
    pub fn update(&mut self, t_ms: u64) -> bool {
        match &mut self.src {
            Src::Vp8 { dec, frames } => {
                let mut changed = false;
                let mut budget = 30; // bir çaqiruvda köpi bilan (sekin qurilmada qotib qolmasin)
                while self.next < frames.len() && budget > 0 {
                    let f = frames[self.next];
                    if f.ts_ms.max(0) as u64 > t_ms && changed {
                        break;
                    }
                    if f.ts_ms.max(0) as u64 > t_ms && !self.frame.is_empty() {
                        break;
                    }
                    self.next += 1;
                    budget -= 1;
                    let Some(bytes) = self.data.get(f.off..f.off + f.len) else { continue };
                    if let Ok(true) = dec.decode(bytes) {
                        if dec.width() > 0 {
                            self.w = dec.width();
                            self.h = dec.height();
                        }
                        self.shown_ms = f.ts_ms.max(0) as u64;
                        changed = true;
                    }
                }
                if changed {
                    self.frame = dec.rgb();
                }
                changed
            }
            Src::Mjpeg { frames, times } => {
                let k = times.iter().rposition(|&t| t <= t_ms).unwrap_or(0);
                if k + 1 != self.next || self.frame.is_empty() {
                    self.next = k + 1;
                    self.frame = frames[k].0.px.clone();
                    self.shown_ms = times[k];
                    return true;
                }
                false
            }
        }
    }

    /// Ijro tugadimi (oxirgi kadr körsatilgan)?
    pub fn at_end(&self) -> bool {
        match &self.src {
            Src::Vp8 { frames, .. } => self.next >= frames.len(),
            Src::Mjpeg { frames, .. } => self.next >= frames.len(),
        }
    }

    /// Qidiriş: eng yaqin oldingi kalit kadrdan qayta dekodlaş.
    pub fn seek(&mut self, t_ms: u64) {
        if let Src::Vp8 { dec, frames } = &mut self.src {
            let k = frames.iter().rposition(|f| f.key && f.ts_ms.max(0) as u64 <= t_ms).unwrap_or(0);
            *dec = vp8::Vp8::new();
            self.next = k;
            self.frame.clear();
        } else {
            self.next = 0;
        }
        self.update(t_ms);
    }
}
