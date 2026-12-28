//! 界面图标：程序内用代码画一个 64×64 的 DAREU A980 风格图标（深色圆角底 + 白色指针弧）。
//! 不依赖外部 PNG 文件，单 exe 自包含。

use cpui::Bitmap;

/// 生成 64×64 RGBA 图标（std 圆角底 + 白色鼠标轮廓 + 五档刻度点）
pub fn app_icon() -> Bitmap {
    let size = 64u32;
    let mut px = vec![0u8; (size * size * 4) as usize];
    let bg = (0x18u32, 0x1bu32, 0x22u32);
    let fg = (0xf4u32, 0xf4u32, 0xf5u32);
    let accent = (0x3bu32, 0x82u32, 0xf6u32);

    let put = |px: &mut Vec<u8>, x: i32, y: i32, c: (u32, u32, u32), a: u8| {
        if x < 0 || y < 0 || x >= size as i32 || y >= size as i32 {
            return;
        }
        let o = ((y as u32 * size + x as u32) * 4) as usize;
        if a == 255 {
            px[o] = c.0 as u8;
            px[o + 1] = c.1 as u8;
            px[o + 2] = c.2 as u8;
            px[o + 3] = 255;
        } else {
            // 简单混合
            let aa = a as u32;
            px[o] = ((c.0 * aa + px[o] as u32 * (255 - aa)) / 255) as u8;
            px[o + 1] = ((c.1 * aa + px[o + 1] as u32 * (255 - aa)) / 255) as u8;
            px[o + 2] = ((c.2 * aa + px[o + 2] as u32 * (255 - aa)) / 255) as u8;
            px[o + 3] = 255;
        }
    };

    // 圆角方形底
    let r = 12.0f32;
    for y in 0..size as i32 {
        for x in 0..size as i32 {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let cx = fx.clamp(r, size as f32 - r);
            let cy = fy.clamp(r, size as f32 - r);
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            if d <= r {
                let a = ((r - d).clamp(0.0, 1.0) * 255.0) as u8;
                put(&mut px, x, y, bg, a);
            }
        }
    }

    // 鼠标轮廓：圆角矩形 32×44 居中
    let (mx, my, mw, mh) = (16.0f32, 10.0f32, 32.0f32, 44.0f32);
    let mr = 12.0f32;
    for y in 0..size as i32 {
        for x in 0..size as i32 {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let cx = fx.clamp(mx + mr, mx + mw - mr);
            let cy = fy.clamp(my + mr, my + mh - mr);
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            if d <= mr && d >= mr - 2.2 {
                put(&mut px, x, y, fg, 255);
            }
        }
    }

    // 中缝 + 滚轮
    for y in 14..28i32 {
        for x in 31..34i32 {
            put(&mut px, x, y, fg, 200);
        }
    }
    for y in 15..22i32 {
        for x in 29..35i32 {
            put(&mut px, x, y, accent, 255);
        }
    }

    // 五档 DPI 刻度点（右侧弧线）
    for i in 0..5i32 {
        let cy = 30 + i * 6;
        for dy in 0..3i32 {
            for dx in 0..3i32 {
                put(&mut px, 50 + dx, cy + dy, if i == 2 { accent } else { fg }, 255);
            }
        }
    }

    Bitmap::from_rgba(size, size, px).expect("icon rgba length")
}

/// 给托盘用的 32×32 图标（缩小版，直接最近邻缩放）
pub fn tray_icon() -> Bitmap {
    let big = app_icon();
    let (w, h) = big.size();
    let rgba = big.rgba();
    let nw = 32u32;
    let nh = 32u32;
    let mut out = vec![0u8; (nw * nh * 4) as usize];
    for y in 0..nh {
        for x in 0..nw {
            let sx = (x * w / nw) as usize;
            let sy = (y * h / nh) as usize;
            let so = (sy * w as usize + sx) * 4;
            let doff = ((y * nw + x) * 4) as usize;
            out[doff..doff + 4].copy_from_slice(&rgba[so..so + 4]);
        }
    }
    Bitmap::from_rgba(nw, nh, out).expect("tray icon rgba length")
}
