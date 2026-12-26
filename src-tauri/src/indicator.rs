//! Icons that show a recording is in progress, drawn rather than shipped.
#![allow(dead_code)]

use tauri::image::Image;

const RED: [u8; 3] = [255, 59, 48];
const AMBER: [u8; 3] = [255, 159, 10];

/// Red while recording, amber while a recording is paused.
fn colour(paused: bool) -> [u8; 3] {
    if paused { AMBER } else { RED }
}

/// How much of the pixel at (x, y) a disc covers, 0.0..=1.0, with a soft edge.
fn cover(x: u32, y: u32, cx: f32, cy: f32, r: f32) -> f32 {
    let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
    (r - d + 0.5).clamp(0.0, 1.0)
}

/// A disc on a transparent square, `fill` (0.0..=1.0) of its width:
/// the macOS menu bar icon and the Windows taskbar overlay.
pub fn dot(size: u32, fill: f32, paused: bool) -> Image<'static> {
    let c0 = colour(paused);
    let c = size as f32 / 2.0;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            rgba.extend([c0[0], c0[1], c0[2], (cover(x, y, c, c, (c - 1.0) * fill) * 255.0) as u8]);
        }
    }
    Image::new_owned(rgba, size, size)
}

/// The icon with a white-ringed red disc in its lower right corner.
pub fn with_dot(icon: &Image<'_>, paused: bool) -> Image<'static> {
    let dot = colour(paused);
    let (w, h) = (icon.width(), icon.height());
    let mut rgba = icon.rgba().to_vec();
    let r = w.min(h) as f32 * 0.27;
    let (cx, cy) = (w as f32 - r - 1.0, h as f32 - r - 1.0);
    for y in 0..h {
        for x in 0..w {
            let p = &mut rgba[((y * w + x) * 4) as usize..][..4];
            for (colour, radius) in [([255, 255, 255], r), (dot, r * 0.78)] {
                let a = cover(x, y, cx, cy, radius);
                for i in 0..3 {
                    p[i] = (colour[i] as f32 * a + p[i] as f32 * (1.0 - a)) as u8;
                }
                p[3] = p[3].max((a * 255.0) as u8);
            }
        }
    }
    Image::new_owned(rgba, w, h)
}

/// A one-colour menu bar shape drawn in `colour`, with a red disc in its
/// lower right corner and a clear gap around the disc.
pub fn shape_with_dot(icon: &Image<'_>, colour: [u8; 3], paused: bool) -> Image<'static> {
    let dot = self::colour(paused);
    let (w, h) = (icon.width(), icon.height());
    let mut rgba: Vec<u8> = icon.rgba().chunks_exact(4).flat_map(|p| [colour[0], colour[1], colour[2], p[3]]).collect();
    let r = w.min(h) as f32 * 0.16;
    let (cx, cy) = (w as f32 - r - 1.0, h as f32 - r - 1.0);
    for y in 0..h {
        for x in 0..w {
            let p = &mut rgba[((y * w + x) * 4) as usize..][..4];
            let gap = cover(x, y, cx, cy, r + 2.0);
            p[3] = (p[3] as f32 * (1.0 - gap)) as u8;
            let a = cover(x, y, cx, cy, r);
            if a > 0.0 {
                p[..3].copy_from_slice(&dot);
                p[3] = (a * 255.0) as u8;
            }
        }
    }
    Image::new_owned(rgba, w, h)
}
