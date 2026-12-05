//! The panel icon, drawn in code (a knob with a pointer) so no image files are needed.

const SIZE: i32 = 32;

/// ARGB32 pixmap in network byte order, green when the knob daemon runs, grey otherwise.
pub fn render(active: bool) -> ksni::Icon {
    let (r, g, b): (u8, u8, u8) = if active {
        (0x2f, 0xb3, 0x6a)
    } else {
        (0x8a, 0x8f, 0x98)
    };
    let mut data: Vec<u8> = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dx = px - 16.0;
            let dy = py - 16.0;
            let rad = (dx * dx + dy * dy).sqrt();
            let ring = (rad - 11.25).min(14.75 - rad);
            let dot = 7.0 - rad;
            let pointer = (px - 14.5).min(17.5 - px).min(py - 3.0).min(12.0 - py);
            let cover = |d: f32| (d + 0.5).clamp(0.0, 1.0);
            let alpha = cover(ring).max(cover(dot)).max(cover(pointer));
            data.extend_from_slice(&[(alpha * 255.0) as u8, r, g, b]);
        }
    }
    ksni::Icon {
        width: SIZE,
        height: SIZE,
        data,
    }
}
