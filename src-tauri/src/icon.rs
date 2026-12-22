use tauri::image::Image;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayVisualState {
    Idle,
    Armed,
    Warning,
}

/// Renders a crisp 32x32 anti-aliased RGBA power symbol icon for the Windows tray.
pub fn build_tray_icon(state: TrayVisualState) -> Image<'static> {
    const SIZE: usize = 32;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];

    let (ring_r, ring_g, ring_b) = match state {
        TrayVisualState::Idle => (212.0f32, 218.0f32, 228.0f32),
        TrayVisualState::Armed => (96.0f32, 205.0f32, 255.0f32),
        TrayVisualState::Warning => (251.0f32, 191.0f32, 36.0f32),
    };
    let (bg_r, bg_g, bg_b) = (26.0f32, 29.0f32, 35.0f32);

    let center = (SIZE as f32 - 1.0) / 2.0;

    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;

            // Rounded squircle background (SDF)
            let qx = dx.abs() - 10.5;
            let qy = dy.abs() - 10.5;
            let outside = ((qx.max(0.0)).powi(2) + (qy.max(0.0)).powi(2)).sqrt();
            let inside = qx.max(qy).min(0.0);
            let bg_dist = outside + inside - 4.2;
            let bg_alpha = (0.5 - bg_dist).clamp(0.0, 1.0);

            // Subtle border stroke around squircle
            let border_dist = (bg_dist + 0.7).abs() - 0.55;
            let border_alpha = (0.5 - border_dist).clamp(0.0, 1.0) * 0.25;

            // Power ring arc (open at top between -42° and +42° from top)
            let r = (dx * dx + dy * dy).sqrt();
            let angle_from_top = dx.atan2(-dy).abs(); // 0 at 12 o'clock
            let ring_radial = (r - 6.8).abs() - 1.35;
            let gap_limit = 0.68f32; // radians (~39 deg)
            let arc_mask = if angle_from_top < gap_limit {
                // Smooth rounded cap near gap ends
                let cx = gap_limit.sin() * 6.8 * dx.signum();
                let cy = -gap_limit.cos() * 6.8;
                let cap_d = ((dx - cx).powi(2) + (dy - cy).powi(2)).sqrt() - 1.35;
                (0.5 - cap_d).clamp(0.0, 1.0)
            } else {
                (0.5 - ring_radial).clamp(0.0, 1.0)
            };

            // Vertical power stem
            let stem_dx = dx.abs() - 1.35;
            let stem_y_top = -9.0 - dy;
            let stem_y_bot = dy - (-2.2);
            let stem_d = stem_dx.max(stem_y_top.max(stem_y_bot));
            let stem_alpha = (0.5 - stem_d).clamp(0.0, 1.0);

            let glyph_alpha = arc_mask.max(stem_alpha);

            // Composite background + border + glyph
            let mut out_a = bg_alpha;
            let mut out_r = bg_r * bg_alpha;
            let mut out_g = bg_g * bg_alpha;
            let mut out_b = bg_b * bg_alpha;

            // Border overlay
            let br_a = border_alpha;
            out_r = 255.0 * br_a + out_r * (1.0 - br_a);
            out_g = 255.0 * br_a + out_g * (1.0 - br_a);
            out_b = 255.0 * br_a + out_b * (1.0 - br_a);
            out_a = br_a + out_a * (1.0 - br_a);

            // Glyph overlay
            let gl_a = glyph_alpha;
            out_r = ring_r * gl_a + out_r * (1.0 - gl_a);
            out_g = ring_g * gl_a + out_g * (1.0 - gl_a);
            out_b = ring_b * gl_a + out_b * (1.0 - gl_a);
            out_a = gl_a + out_a * (1.0 - gl_a);

            // Un-premultiply for straight RGBA
            let (fr, fg, fb) = if out_a > 0.001 {
                (out_r / out_a, out_g / out_a, out_b / out_a)
            } else {
                (0.0, 0.0, 0.0)
            };

            let idx = (y * SIZE + x) * 4;
            rgba[idx] = fr.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = fg.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = fb.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    Image::new_owned(rgba, SIZE as u32, SIZE as u32)
}
