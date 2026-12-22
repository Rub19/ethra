use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Word {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub key: String,
    pub x: f32,
    pub y: f32,
}

pub struct Shot {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
}

pub fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter_map(|c| match c {
            'à' | 'â' | 'ä' => Some('a'),
            'é' | 'è' | 'ê' | 'ë' => Some('e'),
            'î' | 'ï' => Some('i'),
            'ô' | 'ö' => Some('o'),
            'ù' | 'û' | 'ü' => Some('u'),
            'ç' => Some('c'),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        })
        .collect()
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = prev + usize::from(ca != *cb);
            prev = row[j + 1];
            row[j + 1] = cost.min(prev + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

fn lookup<T>(text: &str, names: &HashMap<String, T>) -> Option<String> {
    let t = norm(text);
    if names.contains_key(&t) {
        return Some(t);
    }
    let n = t.chars().count();
    if n < 6 {
        return None;
    }
    names.keys().filter(|k| k.chars().count().abs_diff(n) <= n / 6).map(|k| (distance(&t, k), k)).filter(|(d, _)| *d <= n / 6).min().map(|(_, k)| k.clone())
}

fn segments(words: &[Word]) -> Vec<Word> {
    let mut words = words.to_vec();
    words.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut out: Vec<Word> = vec![];
    for w in words {
        let mid = w.y + w.h / 2.0;
        match out.iter_mut().find(|s| (s.y + s.h / 2.0 - mid).abs() < s.h.max(w.h) * 0.5 && w.x - (s.x + s.w) < s.h.max(w.h) * 1.2 && w.x >= s.x) {
            Some(s) => {
                let (top, end) = (s.y.min(w.y), (s.y + s.h).max(w.y + w.h));
                s.text = format!("{} {}", s.text, w.text);
                s.w = (w.x + w.w - s.x).max(s.w);
                s.y = top;
                s.h = end - top;
            }
            None => out.push(w),
        }
    }
    out
}

pub fn find_names<T>(words: &[Word], names: &HashMap<String, T>) -> Vec<Hit> {
    let segs = segments(words);
    let center = |s: &Word| s.x + s.w / 2.0;
    let mut hits: Vec<Hit> = vec![];
    for s in &segs {
        let below = segs.iter().find(|b| b.y > s.y + s.h * 0.5 && b.y - (s.y + s.h) < s.h && (center(b) - center(s)).abs() < s.h);
        let two = below.and_then(|b| lookup(&format!("{} {}", s.text, b.text), names).map(|k| (k, s.y + s.h)));
        if let Some((key, y)) = two.or_else(|| lookup(&s.text, names).map(|k| (k, s.y + s.h / 2.0))) {
            hits.push(Hit { key, x: center(s), y });
        }
    }
    hits.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut best: Vec<Hit> = vec![];
    for h in &hits {
        let row: Vec<Hit> = hits.iter().filter(|o| (o.y - h.y).abs() < 30.0).cloned().collect();
        if row.len() > best.len() {
            best = row;
        }
    }
    best
}

pub fn card_pitch(hits: &[Hit]) -> Option<f32> {
    hits.windows(2).map(|p| p[1].x - p[0].x).filter(|d| *d > 80.0).min_by(f32::total_cmp)
}

fn read_words(s: &Shot, lang: &str) -> Option<Vec<Word>> {
    use windows::core::HSTRING;
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    let engine = Language::CreateLanguage(&HSTRING::from(lang)).and_then(|l| OcrEngine::TryCreateFromLanguage(&l)).or_else(|_| OcrEngine::TryCreateFromUserProfileLanguages()).ok()?;
    let w = DataWriter::new().ok()?;
    w.WriteBytes(&s.px).ok()?;
    let bmp = SoftwareBitmap::CreateCopyFromBuffer(&w.DetachBuffer().ok()?, BitmapPixelFormat::Bgra8, s.w, s.h).ok()?;
    let r = engine.RecognizeAsync(&bmp).ok()?.join().ok()?;
    let mut out = vec![];
    for l in r.Lines().ok()? {
        for w in l.Words().ok()? {
            let b = w.BoundingRect().ok()?;
            out.push(Word { text: w.Text().ok()?.to_string(), x: b.X, y: b.Y, w: b.Width, h: b.Height });
        }
    }
    Some(out)
}

pub fn read_black(s: &Shot, lang: &str) -> Option<Vec<Word>> {
    let px = s.px.chunks_exact(4).flat_map(|p| {
        let luma = (p[2] as u32 * 299 + p[1] as u32 * 587 + p[0] as u32 * 114) / 1000;
        let v = if luma > 170 { 0 } else { 255 };
        [v, v, v, 255]
    });
    read_words(&Shot { w: s.w, h: s.h, px: px.collect() }, lang)
}

pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

fn fake(a: &Area, height: i32) -> Option<Shot> {
    let im = image::open(std::env::var("KAIRO_FAKE_SCREEN").ok()?).ok()?;
    let (w, h) = (im.width() as f32, im.height() as f32);
    let cut = im.crop_imm((a.x * w) as u32, (a.y * h) as u32, (a.w * w) as u32, (a.h * h) as u32);
    let k = height as f32 / h;
    let (ow, oh) = ((a.w * w * k) as u32, (a.h * h * k) as u32);
    let mut px = cut.resize_exact(ow, oh, image::imageops::FilterType::Triangle).to_rgba8().into_raw();
    px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
    Some(Shot { w: ow as i32, h: oh as i32, px })
}

pub fn grab(a: &Area, height: i32) -> Option<Shot> {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetClientRect};
    if std::env::var("KAIRO_FAKE_SCREEN").is_ok() {
        return fake(a, height);
    }
    let class: Vec<u16> = "RiotWindowClass\0".encode_utf16().collect();
    unsafe {
        let game = FindWindowW(class.as_ptr(), std::ptr::null());
        let mut r: RECT = std::mem::zeroed();
        let mut p = POINT { x: 0, y: 0 };
        if game.is_null() || GetClientRect(game, &mut r) == 0 || ClientToScreen(game, &mut p) == 0 || r.bottom < 400 {
            return None;
        }
        let (gw, gh) = (r.right as f32, r.bottom as f32);
        let k = height as f32 / gh;
        let (sw, sh) = ((a.w * gw) as i32, (a.h * gh) as i32);
        let (w, h) = ((sw as f32 * k) as i32, (sh as f32 * k) as i32);
        let screen = GetDC(std::ptr::null_mut());
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp);
        SetStretchBltMode(mem, HALFTONE);
        let copied = StretchBlt(mem, 0, 0, w, h, screen, p.x + (a.x * gw) as i32, p.y + (a.y * gh) as i32, sw, sh, SRCCOPY);
        SelectObject(mem, old);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut px = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(mem, bmp, 0, h as u32, px.as_mut_ptr() as *mut _, &mut info, DIB_RGB_COLORS);
        DeleteObject(bmp);
        DeleteDC(mem);
        ReleaseDC(std::ptr::null_mut(), screen);
        (copied != 0 && lines == h).then_some(Shot { w, h, px })
    }
}

pub fn aspect() -> f32 {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetClientRect};
    let class: Vec<u16> = "RiotWindowClass\0".encode_utf16().collect();
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        let game = FindWindowW(class.as_ptr(), std::ptr::null());
        if game.is_null() || GetClientRect(game, &mut r) == 0 || r.bottom < 400 {
            return 16.0 / 9.0;
        }
        r.right as f32 / r.bottom as f32
    }
}

const CARDS: Area = Area { x: 0.03, y: 0.15, w: 0.94, h: 0.6 };
const CARD_FOOT: f32 = 0.68;

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub key: String,
    pub x: f32,
    pub y: f32,
    pub pitch: f32,
}

pub fn place(hits: &[Hit], w: f32, h: f32, area: &Area) -> Vec<Card> {
    let (fw, fh) = (w / area.w, h / area.h);
    let x = |p: &Hit| area.x + p.x / fw;
    let kept: Vec<Hit> = hits.iter().filter(|p| (x(p) - 0.5).abs() < 0.03 || hits.iter().any(|o| o != *p && (x(p) + x(o) - 1.0).abs() < 0.04)).cloned().collect();
    let Some(pitch) = card_pitch(&kept) else { return vec![] };
    kept.iter().map(|p| Card { key: p.key.clone(), x: x(p), y: area.y + (p.y + CARD_FOOT * pitch) / fh, pitch: pitch / fw }).collect()
}

pub fn cards<T>(names: &HashMap<String, T>) -> Vec<Card> {
    let Some(shot) = grab(&CARDS, 1440) else { return vec![] };
    for lang in ["en-US", "fr-FR"] {
        let found = place(&find_names(&read_black(&shot, lang).unwrap_or_default(), names), shot.w as f32, shot.h as f32, &CARDS);
        if found.len() >= 2 {
            return found;
        }
    }
    vec![]
}

pub const RELICS: [(f32, f32); 4] = [(0.6944, 0.3881), (0.5816, 0.4854), (0.4614, 0.5964), (0.3698, 0.6966)];
pub const RELIC_BACK: f64 = 90.0;

pub fn minimap(cfg: &str, aspect: f32) -> Area {
    let val = |k: &str, d: f32| cfg.lines().find_map(|l| l.trim().strip_prefix(k)).and_then(|x| x.trim().parse::<f32>().ok()).unwrap_or(d);
    let h = 0.321 * val("MinimapScale=", 1.0).clamp(0.3, 2.0);
    let gap = 0.016;
    let w = h / aspect;
    let left = val("FlipMiniMap=", 0.0) > 0.0;
    Area { x: if left { gap / aspect } else { 1.0 - w - gap / aspect }, y: 1.0 - h - gap, w, h }
}

fn green(p: &[u8]) -> bool {
    let (b, g, r) = (p[0] as f32, p[1] as f32, p[2] as f32);
    g > 100.0 && g > r * 1.25 && g > b * 1.5
}

pub fn relics_seen(s: &Shot) -> [bool; 4] {
    let r = (s.h as f32 * 0.024) as i32;
    RELICS.map(|(fx, fy)| {
        let (cx, cy) = ((fx * s.w as f32) as i32, (fy * s.h as f32) as i32);
        let (mut hit, mut all) = (0, 0);
        for y in (cy - r).max(0)..(cy + r).min(s.h) {
            for x in (cx - r).max(0)..(cx + r).min(s.w) {
                let i = ((y * s.w + x) * 4) as usize;
                all += 1;
                hit += i32::from(green(&s.px[i..i + 4]));
            }
        }
        hit * 10 > all
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Relic {
    seen: bool,
    gone: Option<f64>,
    miss: u8,
}

impl Relic {
    pub fn step(&mut self, here: bool, t: f64) {
        if here {
            *self = Relic { seen: true, ..Default::default() };
        } else if self.seen {
            self.gone.get_or_insert(t);
            self.miss = self.miss.saturating_add(1);
        }
    }

    pub fn left(&self, t: f64) -> Option<f64> {
        self.gone.filter(|_| self.miss >= 2).map(|g| g + RELIC_BACK - t).filter(|x| *x > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn real_picture() {
        let list = std::fs::read_to_string(std::env::var("KAIRO_AUG_NAMES").unwrap()).unwrap();
        let names = crate::ov_extra::parse_names(&[serde_json::from_str(&list).unwrap()]);
        let t = std::time::Instant::now();
        let c = cards(&names);
        println!("{} ms {c:?}", t.elapsed().as_millis());
        println!("soins {:?}", relics_seen(&grab(&minimap("", 16.0 / 9.0), 1080).unwrap()));
        assert_eq!(c.len(), 3);
    }

    #[test]
    fn relic_timer_needs_a_seen_relic() {
        let mut r = Relic::default();
        r.step(false, 10.0);
        r.step(false, 11.0);
        assert_eq!(r.left(12.0), None);
        r.step(true, 100.0);
        r.step(false, 110.0);
        assert_eq!(r.left(110.0), None);
        r.step(false, 111.0);
        assert_eq!(r.left(120.0), Some(80.0));
        r.step(true, 121.0);
        assert_eq!(r.left(122.0), None);
    }

    #[test]
    fn green_cross_on_minimap() {
        let mut s = Shot { w: 460, h: 460, px: vec![40; 460 * 460 * 4] };
        for y in -6..6 {
            for x in -6..6 {
                let i = (((0.4854 * 460.0) as i32 + y) * 460 + (0.5816 * 460.0) as i32 + x) as usize * 4;
                s.px[i..i + 4].copy_from_slice(&[40, 160, 96, 255]);
            }
        }
        assert_eq!(relics_seen(&s), [false, true, false, false]);
        let m = minimap("MinimapScale=1.0000\nFlipMiniMap=0", 16.0 / 9.0);
        assert!((m.x + m.w - 0.991).abs() < 0.001 && (m.h - 0.321).abs() < 0.001);
    }

    #[test]
    fn badges_sit_under_the_cards_only() {
        let hit = |k: &str, x: f32| Hit { key: k.into(), x, y: 100.0 };
        let a = Area { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };
        let c = place(&[hit("panneau", 200.0), hit("a", 500.0), hit("b", 960.0), hit("c", 1420.0)], 1920.0, 1080.0, &a);
        assert_eq!(c.iter().map(|x| x.key.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        assert!((c[1].x - 0.5).abs() < 0.001 && (c[1].y * 1080.0 - (100.0 + 0.68 * 460.0)).abs() < 0.5);
    }

    fn w(text: &str, x: f32, y: f32, w: f32, h: f32) -> Word {
        Word { text: text.into(), x, y, w, h }
    }

    #[test]
    fn finds_the_three_cards() {
        let names: HashMap<String, i64> = [("Growth Spurt", 1), ("Dawnbringer's Resolve", 2), ("Détermination du héraut de l'aube", 2), ("Recursion", 3)].into_iter().map(|(n, i)| (norm(n), i)).collect();
        let l = [w("Growth", 156.0, 367.0, 100.0, 26.0), w("Spurt", 266.0, 367.0, 80.0, 26.0), w("Dawnbringers", 642.0, 367.0, 190.0, 26.0), w("Resoive", 842.0, 367.0, 119.0, 26.0), w("Recursion", 1284.0, 368.0, 136.0, 24.0), w("Gain", 77.0, 477.0, 40.0, 16.0), w("Growth", 121.0, 477.0, 60.0, 16.0), w("Spurt", 185.0, 477.0, 50.0, 16.0), w("as", 240.0, 477.0, 20.0, 16.0)];
        let h = find_names(&l, &names);
        assert_eq!(h.iter().map(|x| names[&x.key]).collect::<Vec<_>>(), [1, 2, 3]);
        assert!((card_pitch(&h).unwrap() - 551.0).abs() < 3.0);
        let two = [w("Détermination", 100.0, 100.0, 200.0, 26.0), w("du", 306.0, 100.0, 30.0, 26.0), w("héraut", 130.0, 132.0, 90.0, 26.0), w("de", 226.0, 132.0, 24.0, 26.0), w("l'aube", 256.0, 132.0, 70.0, 26.0)];
        assert_eq!(names[&find_names(&two, &names)[0].key], 2);
        assert!(find_names(&[w("Bonjour", 0.0, 0.0, 50.0, 20.0)], &names).is_empty());
    }
}
