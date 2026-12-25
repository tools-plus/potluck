//! Icons that show a recording is in progress, drawn rather than shipped.
#![allow(dead_code)]

use tauri::image::Image;

const RED: [u8; 3] = [255, 59, 48];

/// The same shape in red: for the macOS menu bar icon.
pub fn tinted(icon: &Image<'_>) -> Image<'static> {
    let rgba = icon.rgba().chunks_exact(4).flat_map(|p| [RED[0], RED[1], RED[2], p[3]]).collect();
    Image::new_owned(rgba, icon.width(), icon.height())
}

/// How much of the pixel at (x, y) a disc covers, 0.0..=1.0, with a soft edge.
fn cover(x: u32, y: u32, cx: f32, cy: f32, r: f32) -> f32 {
    let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
    (r - d + 0.5).clamp(0.0, 1.0)
}

/// A red disc on a transparent square: the Windows taskbar overlay.
pub fn dot(size: u32) -> Image<'static> {
    let c = size as f32 / 2.0;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            rgba.extend([RED[0], RED[1], RED[2], (cover(x, y, c, c, c - 1.0) * 255.0) as u8]);
        }
    }
    Image::new_owned(rgba, size, size)
}

/// The icon with a white-ringed red disc in its lower right corner.
pub fn with_dot(icon: &Image<'_>) -> Image<'static> {
    let (w, h) = (icon.width(), icon.height());
    let mut rgba = icon.rgba().to_vec();
    let r = w.min(h) as f32 * 0.27;
    let (cx, cy) = (w as f32 - r - 1.0, h as f32 - r - 1.0);
    for y in 0..h {
        for x in 0..w {
            let p = &mut rgba[((y * w + x) * 4) as usize..][..4];
            for (colour, radius) in [([255, 255, 255], r), (RED, r * 0.78)] {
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
