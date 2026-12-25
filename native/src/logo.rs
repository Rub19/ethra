use crate::lang::Tr;
use crate::{opt, store, App, Data, Opt};
use slint::winit_030::{winit, WinitWindowAccessor};
use slint::ComponentHandle;
use std::path::PathBuf;

const OWN: &str = "perso";

const LOGOS: [(&str, Tr, &[u8]); 7] = [
    ("", Tr("Kairo", "Kairo"), include_bytes!("../assets/logo-256.png")),
    ("plein", Tr("Orange", "Orange"), include_bytes!("../assets/logos/plein.png")),
    ("clair", Tr("Clair", "Light"), include_bytes!("../assets/logos/clair.png")),
    ("bleu", Tr("Bleu", "Blue"), include_bytes!("../assets/logos/bleu.png")),
    ("violet", Tr("Violet", "Purple"), include_bytes!("../assets/logos/violet.png")),
    ("vert", Tr("Vert", "Green"), include_bytes!("../assets/logos/vert.png")),
    ("mono", Tr("Noir et blanc", "Black and white"), include_bytes!("../assets/logos/mono.png")),
];

fn own() -> PathBuf {
    store::data_dir().join("logo.png")
}

fn square(bytes: &[u8]) -> Result<image::RgbaImage, String> {
    let im = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let small = im.resize(256, 256, image::imageops::FilterType::Lanczos3).to_rgba8();
    let mut out = image::RgbaImage::new(256, 256);
    let (x, y) = ((256 - small.width()) / 2, (256 - small.height()) / 2);
    image::imageops::overlay(&mut out, &small, i64::from(x), i64::from(y));
    Ok(out)
}

fn read(key: &str) -> image::RgbaImage {
    let kept = (key == OWN).then(|| std::fs::read(own()).ok().and_then(|b| square(&b).ok())).flatten();
    let known = LOGOS.iter().find(|l| l.0 == key).unwrap_or(&LOGOS[0]).2;
    kept.or_else(|| square(known).ok()).unwrap_or_else(|| image::RgbaImage::new(256, 256))
}

pub fn small(size: u32) -> image::RgbaImage {
    image::imageops::resize(&read(&store::settings().logo), size, size, image::imageops::FilterType::Lanczos3)
}

pub fn apply(ui: &crate::AppWindow) {
    let im = read(&store::settings().logo);
    let pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(im.as_raw(), im.width(), im.height());
    ui.global::<Data>().set_logo(slint::Image::from_rgba8(pixels));
    let bar = image::imageops::resize(&im, 64, 64, image::imageops::FilterType::Lanczos3);
    if let Ok(icon) = winit::window::Icon::from_rgba(bar.into_raw(), 64, 64) {
        ui.window().with_winit_window(|w: &winit::window::Window| {
            use winit::platform::windows::WindowExtWindows;
            w.set_taskbar_icon(Some(icon));
        });
    }
    crate::tray::repaint();
}

pub fn label() -> &'static str {
    let key = store::settings().logo;
    if key == OWN {
        return tr!("Ton image", "Your picture");
    }
    LOGOS.iter().find(|l| l.0 == key).unwrap_or(&LOGOS[0]).1.get()
}

pub fn options() -> Vec<Opt> {
    let now = store::settings().logo;
    let mut out: Vec<Opt> = LOGOS.iter().map(|l| opt(format!("setlogo:{}", l.0), l.1, now == l.0)).collect();
    out.push(opt(format!("setlogo:{OWN}"), tr!("Choisir une image", "Choose a picture"), now == OWN));
    out
}

pub fn choose(a: &mut App, key: &str) {
    if key == OWN {
        let Some(from) = crate::fiches::picked() else { return };
        let done = std::fs::read(from).map_err(|e| e.to_string()).and_then(|b| square(&b)).and_then(|im| im.save_with_format(own(), image::ImageFormat::Png).map_err(|e| e.to_string()));
        if done.is_err() {
            return a.toast(tr!("Cette image ne peut pas être lue. Essaie un PNG ou un JPG.", "This picture can't be read. Try a PNG or a JPG."));
        }
    }
    let mut s = store::settings();
    s.logo = key.into();
    store::save_settings(&s);
    apply(&a.ui);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_logo_opens_and_a_bad_one_falls_back() {
        for l in &LOGOS {
            assert!(read(l.0).pixels().any(|p| p.0[3] == 255), "{}", l.0);
        }
        assert_eq!(read("inconnu"), read(""));
        assert!(square(b"rien").is_err());
        let mut wide = vec![];
        image::RgbaImage::from_pixel(400, 100, image::Rgba([9, 9, 9, 255])).write_to(&mut std::io::Cursor::new(&mut wide), image::ImageFormat::Png).unwrap();
        let im = square(&wide).unwrap();
        assert_eq!((im.dimensions(), im.get_pixel(5, 5).0[3], im.get_pixel(128, 128).0[3]), ((256, 256), 0, 255));
    }
}
