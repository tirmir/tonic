//! Renders the 1024px app icon: off-white macOS squircle with a soft shadow, a very faint dot
//! grid, and a large black dot-matrix eighth note with a single red dot.
use image::{Rgba, RgbaImage};

const N: usize = 1024;
const ART: f32 = 824.0;

type Buf = Vec<[f32; 4]>; // premultiplied RGBA

fn over(dst: &mut [f32; 4], rgb: [f32; 3], a: f32) {
    if a <= 0.0 {
        return;
    }
    let k = 1.0 - a;
    dst[0] = rgb[0] * a + dst[0] * k;
    dst[1] = rgb[1] * a + dst[1] * k;
    dst[2] = rgb[2] * a + dst[2] * k;
    dst[3] = a + dst[3] * k;
}

/// Superellipse coverage at a pixel (3x3 supersampling).
fn squircle_cov(x: usize, y: usize) -> f32 {
    let c = N as f32 / 2.0;
    let half = ART / 2.0;
    let mut hit = 0;
    for sy in 0..3 {
        for sx in 0..3 {
            let fx = (x as f32 + (sx as f32 + 0.5) / 3.0 - c).abs() / half;
            let fy = (y as f32 + (sy as f32 + 0.5) / 3.0 - c).abs() / half;
            if fx.powf(5.0) + fy.powf(5.0) <= 1.0 {
                hit += 1;
            }
        }
    }
    hit as f32 / 9.0
}

fn box_blur(src: &[f32], r: usize) -> Vec<f32> {
    let mut tmp = vec![0.0f32; N * N];
    let mut out = vec![0.0f32; N * N];
    let w = (2 * r + 1) as f32;
    for y in 0..N {
        let mut acc = 0.0;
        for x in 0..=r.min(N - 1) {
            acc += src[y * N + x];
        }
        for x in 0..N {
            tmp[y * N + x] = acc / w;
            let add = x + r + 1;
            if add < N {
                acc += src[y * N + add];
            }
            if x >= r {
                acc -= src[y * N + x - r];
            }
        }
    }
    for x in 0..N {
        let mut acc = 0.0;
        for y in 0..=r.min(N - 1) {
            acc += tmp[y * N + x];
        }
        for y in 0..N {
            out[y * N + x] = acc / w;
            let add = y + r + 1;
            if add < N {
                acc += tmp[add * N + x];
            }
            if y >= r {
                acc -= tmp[(y - r) * N + x];
            }
        }
    }
    out
}

fn dot(buf: &mut Buf, cx: f32, cy: f32, rad: f32, rgb: [f32; 3], alpha: f32, clip: Option<&[f32]>) {
    let lo_x = (cx - rad - 2.0).max(0.0) as usize;
    let hi_x = ((cx + rad + 2.0) as usize).min(N - 1);
    let lo_y = (cy - rad - 2.0).max(0.0) as usize;
    let hi_y = ((cy + rad + 2.0) as usize).min(N - 1);
    for y in lo_y..=hi_y {
        for x in lo_x..=hi_x {
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let mut a = (rad - d + 0.5).clamp(0.0, 1.0) * alpha;
            if let Some(m) = clip {
                a *= m[y * N + x];
            }
            over(&mut buf[y * N + x], rgb, a);
        }
    }
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "icon_1024.png".to_string());
    let mut buf: Buf = vec![[0.0; 4]; N * N];

    // squircle mask
    let mut mask = vec![0.0f32; N * N];
    for y in 0..N {
        for x in 0..N {
            mask[y * N + x] = squircle_cov(x, y);
        }
    }
    // soft shadow: blurred, offset downwards
    let off = 16usize;
    let mut sh = vec![0.0f32; N * N];
    for y in off..N {
        for x in 0..N {
            sh[y * N + x] = mask[(y - off) * N + x];
        }
    }
    for _ in 0..3 {
        sh = box_blur(&sh, 11);
    }
    for i in 0..N * N {
        over(&mut buf[i], [0.0, 0.0, 0.0], sh[i] * 0.34);
    }
    // body
    let paper = [0xF0 as f32 / 255.0, 0xF0 as f32 / 255.0, 0xEE as f32 / 255.0];
    for i in 0..N * N {
        over(&mut buf[i], paper, mask[i]);
    }

    // note geometry on a dot grid (9 columns x 11 rows)
    let note = [
        ".....X...",
        ".....XX..",
        ".....XXX.",
        ".....X.XX",
        ".....X..X",
        ".....X..R",
        ".....X...",
        ".....X...",
        "..XX.X...",
        ".XXXXX...",
        ".XXXX....",
        "..XX.....",
    ];

    let rows = note.len();
    let cols = 9usize;
    let pitch = 58.0f32;
    let ox = (N as f32 - cols as f32 * pitch) / 2.0 - 19.0;
    let oy = (N as f32 - rows as f32 * pitch) / 2.0 + 2.0;

    // very faint dot grid across the squircle, aligned with the note grid
    let ink = [0.04, 0.04, 0.04];
    let kx = ((ox / pitch).ceil() as i32) + 1;
    let ky = ((oy / pitch).ceil() as i32) + 1;
    for gy in -ky..(N as f32 / pitch) as i32 + 2 {
        for gx in -kx..(N as f32 / pitch) as i32 + 2 {
            let cx = ox + (gx as f32 + 0.5) * pitch;
            let cy = oy + (gy as f32 + 0.5) * pitch;
            let (ix, iy) = (cx as i32, cy as i32);
            if ix < 0 || iy < 0 || ix >= N as i32 || iy >= N as i32 {
                continue;
            }
            // keep the grid inside an inset of the squircle
            let c = N as f32 / 2.0;
            let half = ART / 2.0 - 44.0;
            let fx = (cx - c).abs() / half;
            let fy = (cy - c).abs() / half;
            if fx.powf(5.0) + fy.powf(5.0) > 1.0 {
                continue;
            }
            dot(&mut buf, cx, cy, 4.2, ink, 0.10, Some(&mask));
        }
    }

    // the note
    let red = [0xD7 as f32 / 255.0, 0x19 as f32 / 255.0, 0x21 as f32 / 255.0];
    let black = [0.04, 0.04, 0.04];
    for (ry, row) in note.iter().enumerate() {
        for (rx, ch) in row.chars().enumerate() {
            let cx = ox + (rx as f32 + 0.5) * pitch;
            let cy = oy + (ry as f32 + 0.5) * pitch;
            match ch {
                'X' => dot(&mut buf, cx, cy, pitch * 0.445, black, 1.0, None),
                'R' => dot(&mut buf, cx, cy, pitch * 0.445, red, 1.0, None),
                _ => {}
            }
        }
    }

    let mut img = RgbaImage::new(N as u32, N as u32);
    for y in 0..N {
        for x in 0..N {
            let p = buf[y * N + x];
            let a = p[3];
            let c = |v: f32| if a > 0.0 { ((v / a).clamp(0.0, 1.0) * 255.0).round() as u8 } else { 0 };
            img.put_pixel(x as u32, y as u32, Rgba([c(p[0]), c(p[1]), c(p[2]), (a.clamp(0.0, 1.0) * 255.0).round() as u8]));
        }
    }
    img.save(out).expect("write png");
}
