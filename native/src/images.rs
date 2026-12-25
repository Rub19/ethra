use crate::net::net;
use crate::store::data_dir;
use base64::Engine;
use slint::private_unstable_api::re_exports::{ImageCacheKey, ImageInner, SharedImageBuffer};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;
use tokio::sync::Semaphore;

const MAX_DIM: u32 = 1280;
const MAX_WIDE: u32 = 2560;
static WIDE: AtomicU32 = AtomicU32::new(1280);
const MAX_BYTES: usize = 48 * 1024 * 1024;
const MAX_AGE_DAYS: u64 = 30;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Look {
    Plain,
    Round([u32; 3]),
    Wide { ratio: u32, x: u32, y: u32 },
    Small(u32),
    Trim,
}

enum Decoded {
    Rgba(SharedPixelBuffer<Rgba8Pixel>),
    Svg(Vec<u8>),
}

struct Kept {
    image: Image,
    size: usize,
    used: u64,
}

thread_local! {
    static CACHE: RefCell<HashMap<String, Kept>> = RefCell::new(HashMap::new());
    static PENDING: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static CLOCK: Cell<u64> = const { Cell::new(0) };
    static SHOWN: Cell<u64> = const { Cell::new(0) };
    static DIRTY: Cell<bool> = const { Cell::new(false) };
}

fn hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn disk(url: &str) -> PathBuf {
    data_dir().join("cache").join(format!("{:016x}", hash(url)))
}

fn fresh(p: &PathBuf) -> bool {
    std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e.as_secs() < MAX_AGE_DAYS * 86400)
}

pub fn parse_data_url(url: &str) -> Option<Vec<u8>> {
    let (_, b64) = url.strip_prefix("data:")?.split_once(";base64,")?;
    base64::engine::general_purpose::STANDARD.decode(b64).ok()
}

pub fn decode_bytes(bytes: &[u8]) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let im = image::load_from_memory(bytes).ok()?;
    let im = if im.width() > MAX_DIM || im.height() > MAX_DIM { im.thumbnail(MAX_DIM, MAX_DIM) } else { im };
    let rgba = im.into_rgba8();
    Some(SharedPixelBuffer::clone_from_slice(rgba.as_raw(), rgba.width(), rgba.height()))
}

fn looks_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(256)];
    let t = String::from_utf8_lossy(head);
    t.contains("<svg") || t.trim_start().starts_with("<?xml")
}

fn grayscale(b: &SharedPixelBuffer<Rgba8Pixel>) -> SharedPixelBuffer<Rgba8Pixel> {
    let mut out = b.clone();
    for p in out.make_mut_slice() {
        let l = (0.3 * p.r as f32 + 0.59 * p.g as f32 + 0.11 * p.b as f32) as u8;
        p.r = l;
        p.g = l;
        p.b = l;
    }
    out
}

fn parse_round(url: &str) -> Option<([u32; 3], &str)> {
    let mut it = url.strip_prefix("r:")?.splitn(4, ':');
    let mut n = || it.next()?.parse::<u32>().ok().filter(|x| (1..=96).contains(x));
    let dims = [n()?, n()?, n()?];
    Some((dims, it.next()?))
}

fn rounded(bytes: &[u8], [w, h, r]: [u32; 3]) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let im = image::load_from_memory(bytes).ok()?;
    let k = 2;
    let mut out = im.resize_to_fill(w * k, h * k, image::imageops::FilterType::Triangle).into_rgba8();
    let (fw, fh) = (out.width() as f32, out.height() as f32);
    let rad = ((r * k) as f32).min(fw / 2.0).min(fh / 2.0);
    for (x, y, p) in out.enumerate_pixels_mut() {
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        let dx = (rad - cx).max(cx - (fw - rad)).max(0.0);
        let dy = (rad - cy).max(cy - (fh - rad)).max(0.0);
        let cover = (rad - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
        p.0[3] = (p.0[3] as f32 * cover) as u8;
    }
    Some(SharedPixelBuffer::clone_from_slice(out.as_raw(), out.width(), out.height()))
}

fn parse_look(url: &str) -> (Look, &str) {
    let numbers = |rest: &str, n: usize| -> Option<Vec<u32>> { rest.splitn(n + 1, ':').take(n).map(|x| x.parse().ok()).collect() };
    if let Some((d, u)) = parse_round(url) {
        return (Look::Round(d), u);
    }
    if let Some(u) = url.strip_prefix("logo:") {
        return (Look::Trim, u);
    }
    if let Some(rest) = url.strip_prefix("s:") {
        if let (Some(n), Some(u)) = (numbers(rest, 1), rest.splitn(2, ':').nth(1)) {
            return (Look::Small(n[0].clamp(16, MAX_DIM)), u);
        }
    }
    if let Some(rest) = url.strip_prefix("hd:") {
        if let (Some(n), Some(u)) = (numbers(rest, 3), rest.splitn(4, ':').nth(3)) {
            return (Look::Wide { ratio: n[0], x: n[1].min(100), y: n[2].min(100) }, u);
        }
    }
    (Look::Plain, url)
}

fn scale(im: image::RgbaImage, w: u32, h: u32) -> image::RgbaImage {
    if (w, h) == im.dimensions() {
        return im;
    }
    let mut im = im;
    for p in im.pixels_mut() {
        let a = p.0[3] as u32;
        for c in &mut p.0[..3] {
            *c = (*c as u32 * a / 255) as u8;
        }
    }
    let mut out = image::imageops::resize(&im, w.max(1), h.max(1), image::imageops::FilterType::CatmullRom);
    for p in out.pixels_mut() {
        let a = p.0[3] as u32;
        if a > 0 {
            for c in &mut p.0[..3] {
                *c = (*c as u32 * 255 / a).min(255) as u8;
            }
        }
    }
    out
}

fn fit(im: image::RgbaImage, max_w: u32, max_h: u32) -> image::RgbaImage {
    let (w, h) = im.dimensions();
    let k = (max_w as f64 / w as f64).min(max_h as f64 / h as f64);
    if k >= 1.0 { im } else { scale(im, (w as f64 * k).round() as u32, (h as f64 * k).round() as u32) }
}

fn fill(im: image::RgbaImage, min_w: u32, min_h: u32) -> image::RgbaImage {
    let (w, h) = im.dimensions();
    let k = (min_w as f64 / w as f64).max(min_h as f64 / h as f64);
    if k >= 1.0 { im } else { scale(im, (w as f64 * k).round() as u32, (h as f64 * k).round() as u32) }
}

fn wide_box(w: u32, h: u32, ratio: u32, x: u32, y: u32) -> [u32; 4] {
    if ratio == 0 {
        return [0, 0, w, h];
    }
    let want = (h as u64 * ratio as u64 / 100) as u32;
    let (cw, ch) = if want <= w { (want.max(1), h) } else { (w, ((w as u64 * 100 / ratio as u64) as u32).clamp(1, h)) };
    [(w - cw) * x / 100, (h - ch) * y / 100, cw, ch]
}

fn solid_box(im: &image::RgbaImage) -> [u32; 4] {
    let (w, h) = im.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (x, y, p) in im.enumerate_pixels() {
        if p.0[3] > 12 {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
    }
    if x1 > x0 && y1 > y0 { [x0, y0, x1 - x0, y1 - y0] } else { [0, 0, w, h] }
}

fn styled(bytes: &[u8], look: Look) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let crop = |im: image::RgbaImage, [x, y, w, h]: [u32; 4]| if (w, h) == im.dimensions() { im } else { image::imageops::crop_imm(&im, x, y, w, h).to_image() };
    let out = match look {
        Look::Plain => return decode_bytes(bytes),
        Look::Round(d) => return rounded(bytes, d),
        Look::Wide { ratio, x, y } => {
            let im = image::load_from_memory(bytes).ok()?.into_rgba8();
            let area = wide_box(im.width(), im.height(), ratio, x, y);
            {
                let max = WIDE.load(Ordering::Relaxed);
                let im = crop(im, area);
                if ratio < 200 { fill(im, max, max * 16 / 25) } else { fit(im, max, max) }
            }
        }
        Look::Small(h) => fit(image::load_from_memory(bytes).ok()?.into_rgba8(), MAX_DIM, h),
        Look::Trim => {
            let im = image::load_from_memory(bytes).ok()?.into_rgba8();
            let area = solid_box(&im);
            fit(crop(im, area), MAX_DIM, MAX_DIM)
        }
    };
    Some(SharedPixelBuffer::clone_from_slice(out.as_raw(), out.width(), out.height()))
}

async fn fetch(asked: String) -> Option<Decoded> {
    let key = hash(&asked);
    let (look, full) = parse_look(&asked);
    let full = full.to_string();
    static GATE: OnceLock<Semaphore> = OnceLock::new();
    let _permit = GATE.get_or_init(|| Semaphore::new(8)).acquire().await.ok()?;
    let (gray, url) = match full.strip_prefix("gray:") {
        Some(u) => (true, u.to_string()),
        None => (false, full),
    };
    let bytes = if url.starts_with("data:") {
        parse_data_url(&url)?
    } else if let Some(game) = url.strip_prefix("cover:") {
        match game {
            "lol" => include_bytes!("../assets/games/lol.webp").to_vec(),
            "valo" => include_bytes!("../assets/games/valo.webp").to_vec(),
            "deadlock" => include_bytes!("../assets/games/deadlock.webp").to_vec(),
            "fortnite" => include_bytes!("../assets/games/fortnite.webp").to_vec(),
            "apex" => include_bytes!("../assets/games/apex.webp").to_vec(),
            "rivals" => include_bytes!("../assets/games/rivals.webp").to_vec(),
            "dota" => include_bytes!("../assets/games/dota.webp").to_vec(),
            "tetrio" => include_bytes!("../assets/games/tetrio.webp").to_vec(),
            "tetrio-fond" => include_bytes!("../assets/games/tetrio-fond.webp").to_vec(),
            "echecs" => include_bytes!("../assets/games/echecs.webp").to_vec(),
            "echecs-fond" => include_bytes!("../assets/games/echecs-fond.webp").to_vec(),
            "rocket" => include_bytes!("../assets/games/rocket.webp").to_vec(),
            "cs2" => include_bytes!("../assets/games/cs2.webp").to_vec(),
            _ => include_bytes!("../assets/games/tft.webp").to_vec(),
        }
    } else if let Some(id) = url.strip_prefix("fiche:") {
        std::fs::read(crate::fiches::file(id)?).ok()?
    } else if let Some(game) = url.strip_prefix("local:") {
        crate::net::game_icon(game)?
    } else {
        let p = disk(&url);
        match std::fs::read(&p).ok().filter(|_| fresh(&p)) {
            Some(b) => b,
            None => {
                let r = net().http.get(&url).send().await.ok()?;
                if !r.status().is_success() {
                    return None;
                }
                let b = r.bytes().await.ok()?.to_vec();
                if let Some(dir) = p.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let tmp = p.with_extension(format!("{key:016x}"));
                if std::fs::write(&tmp, &b).is_ok() {
                    let _ = std::fs::rename(&tmp, &p);
                }
                b
            }
        }
    };
    if looks_svg(&bytes) {
        return Some(Decoded::Svg(bytes));
    }
    static DECODE: Semaphore = Semaphore::const_new(3);
    let _turn = DECODE.acquire().await.ok()?;
    let made = tokio::task::spawn_blocking(move || styled(&bytes, look).map(|b| Decoded::Rgba(if gray { grayscale(&b) } else { b }))).await.ok().flatten();
    if made.is_none() {
        let _ = std::fs::remove_file(disk(&url));
    }
    made
}

fn tick() -> u64 {
    CLOCK.with(|c| {
        c.set(c.get() + 1);
        c.get()
    })
}

fn shared(b: SharedPixelBuffer<Rgba8Pixel>) -> Image {
    Image::from(ImageInner::EmbeddedImage { cache_key: ImageCacheKey::EmbeddedData(tick() as usize), buffer: SharedImageBuffer::RGBA8(b) })
}

pub fn img(url: &str) -> Image {
    if url.is_empty() {
        return Image::default();
    }
    if let Some(i) = CACHE.with(|c| {
        c.borrow_mut().get_mut(url).map(|k| {
            k.used = tick();
            k.image.clone()
        })
    }) {
        return i;
    }
    if PENDING.with(|p| p.borrow_mut().insert(url.to_string())) {
        let u = url.to_string();
        crate::spawn(async move {
            let d = fetch(u.clone()).await;
            if d.is_none() {
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                let _ = slint::invoke_from_event_loop(move || {
                    PENDING.with(|p| p.borrow_mut().remove(&u));
                });
                return;
            }
            let _ = slint::invoke_from_event_loop(move || {
                let image = match d {
                    Some(Decoded::Rgba(b)) => {
                        let size = b.width() as usize * b.height() as usize * 4;
                        Some((shared(b), size))
                    }
                    Some(Decoded::Svg(b)) => Image::load_from_svg_data(&b).ok().map(|i| (i, b.len() * 16 + 8192)),
                    None => None,
                };
                if let Some((image, size)) = image {
                    PENDING.with(|p| p.borrow_mut().remove(&u));
                    CACHE.with(|c| c.borrow_mut().insert(u, Kept { image, size, used: tick() }));
                    DIRTY.with(|d| d.set(true));
                }
            });
        });
    }
    Image::default()
}

pub fn take_dirty() -> bool {
    let dirty = DIRTY.with(|d| d.replace(false));
    if dirty {
        trim(MAX_BYTES);
        mark();
    }
    dirty
}

pub fn widen(width: u32) {
    let width = width.clamp(1280, MAX_WIDE);
    if width <= WIDE.fetch_max(width, Ordering::Relaxed) {
        return;
    }
    let dropped = CACHE.with(|c| {
        let mut c = c.borrow_mut();
        let before = c.len();
        c.retain(|url, _| !url.starts_with("hd:"));
        before > c.len()
    });
    if dropped {
        DIRTY.with(|d| d.set(true));
    }
}

pub fn mark() {
    let now = tick();
    SHOWN.with(|s| s.set(now));
}

fn oldest(mut all: Vec<(u64, usize, String)>, shown: u64, max: usize) -> Vec<String> {
    let mut total: usize = all.iter().map(|x| x.1).sum();
    all.sort_unstable();
    let mut out = vec![];
    for (used, size, url) in all {
        if total <= max || used >= shown {
            break;
        }
        total -= size;
        out.push(url);
    }
    out
}

pub fn trim(max: usize) {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.values().map(|k| k.size).sum::<usize>() <= max {
            return;
        }
        let all = c.iter().map(|(u, k)| (k.used, k.size, u.clone())).collect();
        for u in oldest(all, SHOWN.with(|s| s.get()), max) {
            c.remove(&u);
        }
    });
}

pub fn clear_disk_cache() -> u64 {
    let dir = data_dir().join("cache");
    let total = std::fs::read_dir(&dir).map(|l| l.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()).unwrap_or(0);
    let _ = std::fs::remove_dir_all(&dir);
    total
}

pub fn disk_cache_size() -> u64 {
    std::fs::read_dir(data_dir().join("cache")).map(|l| l.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_urls() {
        assert_eq!(parse_data_url("data:image/png;base64,QUJD").unwrap(), b"ABC");
        assert!(parse_data_url("https://x").is_none());
        assert!(looks_svg(b"<?xml version=\"1.0\"?><svg>"));
        assert!(!looks_svg(b"\x89PNG"));
    }

    #[test]
    fn oldest_images_leave_first() {
        let all = || vec![(5, 10, "c".to_string()), (1, 10, "a".to_string()), (9, 10, "d".to_string()), (3, 10, "b".to_string())];
        assert!(oldest(all(), 9, 40).is_empty());
        assert_eq!(oldest(all(), 9, 25), ["a", "b"]);
        assert_eq!(oldest(all(), 9, 0), ["a", "b", "c"]);
        assert!(oldest(all(), 1, 0).is_empty());
    }

    #[test]
    fn shown_images_stay() {
        let put = |u: &str| CACHE.with(|c| c.borrow_mut().insert(u.to_string(), Kept { image: shared(SharedPixelBuffer::new(1, 1)), size: 4, used: tick() }));
        put("vieille");
        put("visible");
        mark();
        assert_eq!(img("visible").size().width, 1);
        trim(0);
        CACHE.with(|c| assert!(c.borrow().len() == 1 && c.borrow().contains_key("visible")));
    }

    #[test]
    fn decode_png() {
        let mut out = std::io::Cursor::new(vec![]);
        image::RgbaImage::new(3, 2).write_to(&mut out, image::ImageFormat::Png).unwrap();
        let b = decode_bytes(out.get_ref()).unwrap();
        assert_eq!((b.width(), b.height()), (3, 2));
    }

    #[test]
    fn rounds_corners() {
        assert_eq!(parse_round("r:32:32:8:https://a/b.png").unwrap(), ([32, 32, 8], "https://a/b.png"));
        assert!(parse_round("https://a/b.png").is_none());
        let mut out = std::io::Cursor::new(vec![]);
        image::RgbaImage::from_pixel(50, 40, image::Rgba([9, 9, 9, 255])).write_to(&mut out, image::ImageFormat::Png).unwrap();
        let b = rounded(out.get_ref(), [32, 32, 8]).unwrap();
        assert_eq!((b.width(), b.height()), (64, 64));
        assert_eq!((b.as_slice()[0].a, b.as_slice()[32 * 64 + 32].a, b.as_slice()[32].a), (0, 255, 255));
    }

    #[test]
    fn looks_are_read() {
        assert_eq!(parse_look("hd:178:100:0:https://a/b.jpg"), (Look::Wide { ratio: 178, x: 100, y: 0 }, "https://a/b.jpg"));
        assert_eq!(parse_look("s:300:https://a/b.png"), (Look::Small(300), "https://a/b.png"));
        assert_eq!(parse_look("logo:https://a/b.png"), (Look::Trim, "https://a/b.png"));
        assert_eq!(parse_look("r:32:32:8:u"), (Look::Round([32, 32, 8]), "u"));
        assert_eq!(parse_look("https://a/b.png"), (Look::Plain, "https://a/b.png"));
    }

    #[test]
    fn wide_images_stay_sharp() {
        assert_eq!(wide_box(3840, 1240, 178, 100, 0), [1633, 0, 2207, 1240]);
        assert_eq!(wide_box(3840, 1240, 500, 50, 25), [0, 118, 3840, 768]);
        let png = |im: image::RgbaImage| {
            let mut out = std::io::Cursor::new(vec![]);
            im.write_to(&mut out, image::ImageFormat::Png).unwrap();
            out.into_inner()
        };
        for (window, ratio, size) in [(1280, 0, (1920, 620)), (1280, 500, (1280, 256)), (1920, 500, (1920, 384))] {
            WIDE.store(window, Ordering::Relaxed);
            let b = styled(&png(image::RgbaImage::new(1920, 620)), Look::Wide { ratio, x: 0, y: 0 }).unwrap();
            assert_eq!((b.width(), b.height()), size);
        }
        let b = styled(&png(image::RgbaImage::from_pixel(400, 200, image::Rgba([200, 100, 0, 255]))), Look::Small(100)).unwrap();
        assert_eq!((b.width(), b.height(), b.as_slice()[0].r), (200, 100, 200));
        assert_eq!(fill(image::RgbaImage::new(3840, 1458), 1360, 870).dimensions(), (2291, 870));
        assert_eq!(fill(image::RgbaImage::new(2560, 1440), 1360, 700).dimensions(), (1360, 765));
        assert_eq!(fill(image::RgbaImage::new(800, 400), 1360, 870).dimensions(), (800, 400));
        let mut logo = image::RgbaImage::new(40, 40);
        logo.put_pixel(10, 5, image::Rgba([255; 4]));
        logo.put_pixel(19, 9, image::Rgba([255; 4]));
        let b = styled(&png(logo), Look::Trim).unwrap();
        assert_eq!((b.width(), b.height()), (10, 5));
    }
}
