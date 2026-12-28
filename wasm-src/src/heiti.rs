use std::f64::consts::PI;

pub fn adaptive_width(base: f64, nstrokes: usize) -> f64 {
    if nstrokes <= 10 {
        base
    } else {
        let f = 1.0 - 0.022 * ((nstrokes - 10) as f64);
        base * f.max(0.68)
    }
}

fn clean(pts: &[(f64, f64)]) -> Vec<(f64, f64)> {
    if pts.is_empty() {
        return Vec::new();
    }
    let mut out = vec![pts[0]];
    for &p in &pts[1..] {
        let last = *out.last().unwrap();
        if (p.0 - last.0).abs() > 0.5 || (p.1 - last.1).abs() > 0.5 {
            out.push(p);
        }
    }
    out
}

fn dir_factor(dx: f64, dy: f64) -> f64 {
    let h_ratio = 0.84;
    let d_ratio = 0.92;
    let l = dx.hypot(dy);
    if l < 1e-9 {
        return 1.0;
    }
    let a = dy.atan2(dx).to_degrees().abs();
    let a = a.min(180.0 - a);
    if a <= 20.0 {
        return h_ratio;
    }
    if a >= 70.0 {
        return 1.0;
    }
    let t = (a - 20.0) / 50.0;
    if t < 0.5 {
        h_ratio + (d_ratio - h_ratio) * (t / 0.5)
    } else {
        d_ratio + (1.0 - d_ratio) * ((t - 0.5) / 0.5)
    }
}

fn split_corners(pts: &[(f64, f64)], angle_thresh: f64) -> Vec<Vec<(f64, f64)>> {
    if pts.len() <= 2 {
        return vec![pts.to_vec()];
    }
    let mut pieces = Vec::new();
    let mut cur = vec![pts[0]];
    for i in 1..pts.len() - 1 {
        cur.push(pts[i]);
        let v1 = (pts[i].0 - pts[i - 1].0, pts[i].1 - pts[i - 1].1);
        let v2 = (pts[i + 1].0 - pts[i].0, pts[i + 1].1 - pts[i].1);
        let a1 = v1.1.atan2(v1.0);
        let a2 = v2.1.atan2(v2.0);
        let mut da = (a2 - a1).to_degrees().abs() % 360.0;
        if da > 180.0 {
            da = 360.0 - da;
        }
        if da >= angle_thresh {
            pieces.push(cur);
            cur = vec![pts[i]];
        }
    }
    cur.push(*pts.last().unwrap());
    pieces.push(cur);
    pieces
}

fn piece_width(piece: &[(f64, f64)], base: f64) -> f64 {
    let mut tot = 0.0;
    let mut acc = 0.0;
    for i in 0..piece.len().saturating_sub(1) {
        let dx = piece[i + 1].0 - piece[i].0;
        let dy = piece[i + 1].1 - piece[i].1;
        let l = dx.hypot(dy);
        acc += dir_factor(dx, dy) * l;
        tot += l;
    }
    let f = if tot > 0.0 { acc / tot } else { 1.0 };
    base * f
}

fn extend_piece(piece: &[(f64, f64)], amount_start: f64, amount_end: f64) -> Vec<(f64, f64)> {
    let mut pts = piece.to_vec();
    let n = pts.len();
    if n >= 2 && amount_start > 0.0 {
        let dx = pts[0].0 - pts[1].0;
        let dy = pts[0].1 - pts[1].1;
        let l = dx.hypot(dy);
        if l > 1e-6 {
            pts[0] = (pts[0].0 + dx / l * amount_start, pts[0].1 + dy / l * amount_start);
        }
    }
    if n >= 2 && amount_end > 0.0 {
        let dx = pts[n - 1].0 - pts[n - 2].0;
        let dy = pts[n - 1].1 - pts[n - 2].1;
        let l = dx.hypot(dy);
        if l > 1e-6 {
            pts[n - 1] = (pts[n - 1].0 + dx / l * amount_end, pts[n - 1].1 + dy / l * amount_end);
        }
    }
    pts
}

fn signed_area(pts: &[(f64, f64)]) -> f64 {
    let n = pts.len();
    if n < 3 {
        return 0.0;
    }
    let mut a = 0.0;
    for i in 0..n {
        let p1 = pts[i];
        let p2 = pts[(i + 1) % n];
        a += p1.0 * p2.1 - p2.0 * p1.1;
    }
    a * 0.5
}

fn finalize_contour(mut pts: Vec<(f64, f64)>, want_cw: bool) -> Option<Vec<(i16, i16)>> {
    let area = signed_area(&pts);
    if area.abs() < 1.0 {
        return None;
    }
    // In y-up TrueType coords: CW has negative area, CCW has positive area
    let is_ccw = area > 0.0;
    if (want_cw && is_ccw) || (!want_cw && !is_ccw) {
        pts.reverse();
    }
    let mut out: Vec<(i16, i16)> = Vec::with_capacity(pts.len());
    for (x, y) in pts {
        let ix = x.round().clamp(-30000.0, 30000.0) as i16;
        let iy = y.round().clamp(-30000.0, 30000.0) as i16;
        if out.last().copied() != Some((ix, iy)) {
            out.push((ix, iy));
        }
    }
    if out.len() > 1 && out.first() == out.last() {
        out.pop();
    }
    if out.len() >= 3 { Some(out) } else { None }
}

fn dot_contour(cx: f64, cy: f64, r: f64) -> Option<Vec<(i16, i16)>> {
    let mut pts = Vec::with_capacity(8);
    for i in 0..8 {
        let a = -2.0 * PI * (i as f64) / 8.0; // clockwise
        pts.push((cx + r * a.cos(), cy + r * a.sin()));
    }
    finalize_contour(pts, true)
}

fn closed_ring_contours(pts: &[(f64, f64)], width: f64) -> Vec<Vec<(i16, i16)>> {
    // pts[0] ~= pts[last]; use unique vertices 0..m
    let mut ring = pts.to_vec();
    if ring.len() >= 2 {
        let first = ring[0];
        let last = *ring.last().unwrap();
        if (first.0 - last.0).hypot(first.1 - last.1) < 1.5 {
            ring.pop();
        }
    }
    let m = ring.len();
    if m < 3 {
        return Vec::new();
    }
    let hw = piece_width(pts, width) * 0.5;
    let mut normals = Vec::with_capacity(m);
    for i in 0..m {
        let p0 = ring[i];
        let p1 = ring[(i + 1) % m];
        let dx = p1.0 - p0.0;
        let dy = p1.1 - p0.1;
        let l = dx.hypot(dy).max(1e-9);
        normals.push((-dy / l, dx / l));
    }
    let mut loop_a = Vec::with_capacity(m);
    let mut loop_b = Vec::with_capacity(m);
    for i in 0..m {
        let n0 = normals[(i + m - 1) % m];
        let n1 = normals[i];
        let dot = n0.0 * n1.0 + n0.1 * n1.1;
        let denom = 1.0 + dot;
        let (bx, by) = if denom > 1e-4 {
            let mut bx = (n0.0 + n1.0) / denom;
            let mut by = (n0.1 + n1.1) / denom;
            let ml = bx.hypot(by);
            if ml > 2.5 {
                bx *= 2.5 / ml;
                by *= 2.5 / ml;
            }
            (bx, by)
        } else {
            n1
        };
        loop_a.push((ring[i].0 + bx * hw, ring[i].1 + by * hw));
        loop_b.push((ring[i].0 - bx * hw, ring[i].1 - by * hw));
    }
    let area_a = signed_area(&loop_a).abs();
    let area_b = signed_area(&loop_b).abs();
    let (outer, inner) = if area_a >= area_b { (loop_a, loop_b) } else { (loop_b, loop_a) };
    let mut out = Vec::new();
    if let Some(c) = finalize_contour(outer, true) {
        out.push(c);
    }
    if let Some(c) = finalize_contour(inner, false) {
        out.push(c);
    }
    out
}

fn expand_open_piece(pts: &[(f64, f64)], hw: f64) -> Option<Vec<(i16, i16)>> {
    let m = pts.len();
    if m < 2 {
        return None;
    }
    let mut normals = Vec::with_capacity(m - 1);
    for i in 0..m - 1 {
        let dx = pts[i + 1].0 - pts[i].0;
        let dy = pts[i + 1].1 - pts[i].1;
        let l = dx.hypot(dy);
        if l < 1e-9 {
            normals.push((0.0, 1.0));
        } else {
            normals.push((-dy / l, dx / l));
        }
    }

    let mut left = Vec::with_capacity(m + 2);
    let mut right = Vec::with_capacity(m + 2);

    // Start cap (flat)
    left.push((pts[0].0 + normals[0].0 * hw, pts[0].1 + normals[0].1 * hw));
    right.push((pts[0].0 - normals[0].0 * hw, pts[0].1 - normals[0].1 * hw));

    // Interior joins (miter with limit 2.5, bevel if exceeded)
    for i in 1..m - 1 {
        let n0 = normals[i - 1];
        let n1 = normals[i];
        let dot = n0.0 * n1.0 + n0.1 * n1.1;
        let denom = 1.0 + dot;
        if denom > 1e-4 {
            let bx = (n0.0 + n1.0) / denom;
            let by = (n0.1 + n1.1) / denom;
            let ml = bx.hypot(by);
            if ml <= 2.5 {
                left.push((pts[i].0 + bx * hw, pts[i].1 + by * hw));
                right.push((pts[i].0 - bx * hw, pts[i].1 - by * hw));
            } else {
                left.push((pts[i].0 + n0.0 * hw, pts[i].1 + n0.1 * hw));
                left.push((pts[i].0 + n1.0 * hw, pts[i].1 + n1.1 * hw));
                right.push((pts[i].0 - n0.0 * hw, pts[i].1 - n0.1 * hw));
                right.push((pts[i].0 - n1.0 * hw, pts[i].1 - n1.1 * hw));
            }
        } else {
            left.push((pts[i].0 + n0.0 * hw, pts[i].1 + n0.1 * hw));
            left.push((pts[i].0 + n1.0 * hw, pts[i].1 + n1.1 * hw));
            right.push((pts[i].0 - n0.0 * hw, pts[i].1 - n0.1 * hw));
            right.push((pts[i].0 - n1.0 * hw, pts[i].1 - n1.1 * hw));
        }
    }

    // End cap (flat)
    let nl = *normals.last().unwrap();
    let pl = pts[m - 1];
    left.push((pl.0 + nl.0 * hw, pl.1 + nl.1 * hw));
    right.push((pl.0 - nl.0 * hw, pl.1 - nl.1 * hw));

    let mut poly = Vec::with_capacity(left.len() + right.len());
    poly.extend_from_slice(&left);
    for &p in right.iter().rev() {
        poly.push(p);
    }
    finalize_contour(poly, true)
}

pub fn stroke_to_contours(pts: &[(f64, f64)], width: f64, out: &mut Vec<Vec<(i16, i16)>>) {
    let pts = clean(pts);
    if pts.is_empty() {
        return;
    }
    if pts.len() == 1 {
        if let Some(c) = dot_contour(pts[0].0, pts[0].1, width * 0.42) {
            out.push(c);
        }
        return;
    }
    // Check if closed loop (e.g. '0', 'O', 'o', '。', '8', '%', '@')
    if pts.len() >= 4 {
        let first = pts[0];
        let last = *pts.last().unwrap();
        if (first.0 - last.0).hypot(first.1 - last.1) < 1.5 {
            out.extend(closed_ring_contours(&pts, width));
            return;
        }
    }

    let pieces = split_corners(&pts, 38.0);
    let np = pieces.len();
    for (pi, piece) in pieces.iter().enumerate() {
        let mut w = piece_width(piece, width);
        let mut plen = 0.0;
        for i in 0..piece.len().saturating_sub(1) {
            plen += (piece[i + 1].0 - piece[i].0).hypot(piece[i + 1].1 - piece[i].1);
        }
        if plen < width * 1.6 {
            w *= 0.9;
        }
        let ext_s = if pi == 0 { 0.0 } else { w * 0.55 };
        let ext_e = if pi + 1 == np { 0.0 } else { w * 0.55 };
        let piece2 = extend_piece(piece, ext_s, ext_e);
        if piece2.len() == 1 {
            if let Some(c) = dot_contour(piece2[0].0, piece2[0].1, w * 0.5) {
                out.push(c);
            }
        } else if let Some(c) = expand_open_piece(&piece2, w * 0.5) {
            out.push(c);
        }
    }
}

pub fn cjk_strokes_to_contours(strokes: &[Vec<(f64, f64)>], stroke_width: f64) -> Vec<Vec<(i16, i16)>> {
    let scale = 1000.0 / 1024.0;
    let w = adaptive_width(stroke_width, strokes.len());
    let mut out = Vec::new();
    for s in strokes {
        if s.is_empty() {
            continue;
        }
        let scaled: Vec<(f64, f64)> = s.iter().map(|&(x, y)| (x * scale, y * scale)).collect();
        stroke_to_contours(&scaled, w, &mut out);
    }
    out
}

pub fn ascii_strokes_to_contours(strokes: &[Vec<(f64, f64)>], stroke_width: f64) -> Vec<Vec<(i16, i16)>> {
    let w = stroke_width * 0.95;
    let mut out = Vec::new();
    for s in strokes {
        if !s.is_empty() {
            stroke_to_contours(s, w, &mut out);
        }
    }
    out
}

fn arc(cx: f64, cy: f64, rx: f64, ry: f64, a0_deg: f64, a1_deg: f64, n: usize) -> Vec<(f64, f64)> {
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        let t = if n > 1 { (i as f64) / ((n - 1) as f64) } else { 0.0 };
        let a = (a0_deg + (a1_deg - a0_deg) * t).to_radians();
        pts.push((cx + rx * a.cos(), cy + ry * a.sin()));
    }
    pts
}

pub fn get_ascii_strokes(cp: u32) -> Option<(u16, Vec<Vec<(f64, f64)>>)> {
    let adv: u16 = if cp < 128 { 520 } else { 1000 };
    let strokes: Vec<Vec<(f64, f64)>> = match cp {
        0x20 => vec![],
        0x21 | 0xFF01 => vec![vec![(250.0, 700.0), (250.0, 220.0)], vec![(250.0, 60.0), (250.0, 40.0)]],
        0x22 => vec![vec![(180.0, 700.0), (180.0, 540.0)], vec![(320.0, 700.0), (320.0, 540.0)]],
        0x23 => vec![vec![(180.0, 700.0), (120.0, 0.0)], vec![(380.0, 700.0), (320.0, 0.0)], vec![(80.0, 470.0), (440.0, 470.0)], vec![(60.0, 230.0), (420.0, 230.0)]],
        0x24 => vec![vec![(400.0, 600.0), (330.0, 660.0), (200.0, 660.0), (130.0, 590.0), (140.0, 500.0), (250.0, 450.0), (360.0, 400.0), (380.0, 300.0), (300.0, 230.0), (170.0, 240.0), (100.0, 300.0)], vec![(255.0, 740.0), (255.0, 150.0)]],
        0x25 => vec![vec![(80.0, 0.0), (420.0, 700.0)], arc(160.0, 580.0, 80.0, 90.0, 0.0, 360.0, 14), arc(340.0, 120.0, 80.0, 90.0, 0.0, 360.0, 14)],
        0x26 => vec![vec![(420.0, 0.0), (150.0, 330.0), (130.0, 470.0), (200.0, 560.0), (290.0, 540.0), (300.0, 440.0), (180.0, 300.0), (110.0, 180.0), (150.0, 50.0), (280.0, 20.0), (400.0, 160.0)]],
        0x27 => vec![vec![(250.0, 700.0), (250.0, 540.0)]],
        0x28 | 0xFF08 => vec![arc(360.0, 330.0, 170.0, 420.0, 120.0, 240.0, 14)],
        0x29 | 0xFF09 => vec![arc(140.0, 330.0, 170.0, 420.0, -60.0, 60.0, 14)],
        0x2A => vec![vec![(250.0, 700.0), (250.0, 400.0)], vec![(120.0, 625.0), (380.0, 475.0)], vec![(120.0, 475.0), (380.0, 625.0)]],
        0x2B => vec![vec![(250.0, 560.0), (250.0, 140.0)], vec![(60.0, 350.0), (440.0, 350.0)]],
        0x2C => vec![vec![(260.0, 60.0), (200.0, -120.0)]],
        0x2D => vec![vec![(80.0, 350.0), (420.0, 350.0)]],
        0x2E => vec![vec![(250.0, 50.0), (250.0, 30.0)]],
        0x2F => vec![vec![(80.0, -80.0), (420.0, 740.0)]],
        0x30 => vec![arc(250.0, 350.0, 170.0, 350.0, 0.0, 360.0, 24)],
        0x31 => vec![vec![(140.0, 560.0), (270.0, 700.0), (270.0, 0.0)], vec![(140.0, 0.0), (400.0, 0.0)]],
        0x32 => vec![vec![(90.0, 540.0), (150.0, 670.0), (270.0, 700.0), (390.0, 640.0), (400.0, 520.0), (330.0, 400.0), (90.0, 0.0)], vec![(90.0, 0.0), (420.0, 0.0)]],
        0x33 => vec![vec![(100.0, 620.0), (200.0, 700.0), (340.0, 690.0), (400.0, 600.0), (360.0, 480.0), (230.0, 380.0)], vec![(230.0, 380.0), (370.0, 340.0), (420.0, 220.0), (370.0, 70.0), (230.0, 0.0), (100.0, 70.0)]],
        0x34 => vec![vec![(330.0, 0.0), (330.0, 700.0), (70.0, 230.0), (440.0, 230.0)]],
        0x35 => vec![vec![(400.0, 700.0), (130.0, 700.0), (110.0, 400.0), (250.0, 440.0), (380.0, 380.0), (420.0, 230.0), (360.0, 70.0), (220.0, 0.0), (90.0, 60.0)]],
        0x36 => vec![vec![(380.0, 660.0), (260.0, 700.0), (140.0, 600.0), (90.0, 380.0), (90.0, 180.0), (160.0, 40.0), (290.0, 0.0), (400.0, 80.0), (410.0, 220.0), (340.0, 340.0), (210.0, 370.0), (100.0, 300.0)]],
        0x37 => vec![vec![(80.0, 700.0), (430.0, 700.0), (190.0, 0.0)]],
        0x38 => vec![arc(250.0, 530.0, 140.0, 170.0, 0.0, 360.0, 18), arc(250.0, 180.0, 165.0, 185.0, 0.0, 360.0, 18)],
        0x39 => vec![vec![(120.0, 40.0), (240.0, 0.0), (360.0, 100.0), (410.0, 320.0), (410.0, 520.0), (340.0, 660.0), (210.0, 700.0), (100.0, 620.0), (90.0, 480.0), (160.0, 360.0), (290.0, 330.0), (400.0, 400.0)]],
        0x3A | 0xFF1A => vec![vec![(250.0, 480.0), (250.0, 460.0)], vec![(250.0, 50.0), (250.0, 30.0)]],
        0x3B | 0xFF1B => vec![vec![(250.0, 480.0), (250.0, 460.0)], vec![(260.0, 60.0), (200.0, -120.0)]],
        0x3C => vec![vec![(400.0, 600.0), (100.0, 350.0), (400.0, 100.0)]],
        0x3D => vec![vec![(70.0, 450.0), (430.0, 450.0)], vec![(70.0, 250.0), (430.0, 250.0)]],
        0x3E => vec![vec![(100.0, 600.0), (400.0, 350.0), (100.0, 100.0)]],
        0x3F | 0xFF1F => vec![vec![(110.0, 540.0), (160.0, 670.0), (280.0, 700.0), (400.0, 630.0), (390.0, 500.0), (260.0, 400.0), (250.0, 250.0)], vec![(250.0, 60.0), (250.0, 40.0)]],
        0x40 => vec![arc(250.0, 330.0, 210.0, 330.0, 0.0, 360.0, 24), arc(250.0, 330.0, 80.0, 120.0, 0.0, 360.0, 14)],
        0x41 => vec![vec![(60.0, 0.0), (250.0, 700.0), (440.0, 0.0)], vec![(130.0, 250.0), (370.0, 250.0)]],
        0x42 => vec![vec![(100.0, 0.0), (100.0, 700.0), (300.0, 700.0), (400.0, 620.0), (390.0, 480.0), (300.0, 380.0), (100.0, 380.0)], vec![(100.0, 380.0), (320.0, 380.0), (420.0, 280.0), (410.0, 100.0), (310.0, 0.0), (100.0, 0.0)]],
        0x43 => vec![arc(260.0, 350.0, 190.0, 350.0, 50.0, 310.0, 20)],
        0x44 => vec![vec![(100.0, 0.0), (100.0, 700.0), (250.0, 700.0)], arc(250.0, 350.0, 180.0, 350.0, -90.0, 90.0, 16), vec![(250.0, 0.0), (100.0, 0.0)]],
        0x45 => vec![vec![(420.0, 700.0), (100.0, 700.0), (100.0, 0.0), (420.0, 0.0)], vec![(100.0, 360.0), (360.0, 360.0)]],
        0x46 => vec![vec![(420.0, 700.0), (100.0, 700.0), (100.0, 0.0)], vec![(100.0, 370.0), (360.0, 370.0)]],
        0x47 => vec![arc(260.0, 350.0, 190.0, 350.0, 40.0, 320.0, 22), vec![(270.0, 330.0), (440.0, 330.0), (440.0, 60.0)]],
        0x48 => vec![vec![(100.0, 700.0), (100.0, 0.0)], vec![(410.0, 700.0), (410.0, 0.0)], vec![(100.0, 360.0), (410.0, 360.0)]],
        0x49 => vec![vec![(250.0, 700.0), (250.0, 0.0)], vec![(140.0, 700.0), (360.0, 700.0)], vec![(140.0, 0.0), (360.0, 0.0)]],
        0x4A => vec![vec![(360.0, 700.0), (360.0, 160.0), (300.0, 30.0), (180.0, 10.0), (100.0, 100.0)]],
        0x4B => vec![vec![(100.0, 700.0), (100.0, 0.0)], vec![(410.0, 700.0), (110.0, 330.0)], vec![(200.0, 420.0), (430.0, 0.0)]],
        0x4C => vec![vec![(110.0, 700.0), (110.0, 0.0), (420.0, 0.0)]],
        0x4D => vec![vec![(70.0, 0.0), (70.0, 700.0), (250.0, 250.0), (430.0, 700.0), (430.0, 0.0)]],
        0x4E => vec![vec![(90.0, 0.0), (90.0, 700.0), (410.0, 0.0), (410.0, 700.0)]],
        0x4F => vec![arc(250.0, 350.0, 190.0, 350.0, 0.0, 360.0, 26)],
        0x50 => vec![vec![(100.0, 0.0), (100.0, 700.0), (300.0, 700.0), (410.0, 610.0), (410.0, 470.0), (300.0, 370.0), (100.0, 370.0)]],
        0x51 => vec![arc(250.0, 350.0, 190.0, 350.0, 0.0, 360.0, 26), vec![(300.0, 160.0), (440.0, -40.0)]],
        0x52 => vec![vec![(100.0, 0.0), (100.0, 700.0), (300.0, 700.0), (410.0, 610.0), (410.0, 470.0), (300.0, 370.0), (100.0, 370.0)], vec![(250.0, 370.0), (430.0, 0.0)]],
        0x53 => vec![vec![(410.0, 600.0), (330.0, 690.0), (190.0, 700.0), (100.0, 610.0), (120.0, 490.0), (250.0, 400.0), (380.0, 320.0), (410.0, 190.0), (330.0, 40.0), (180.0, 0.0), (90.0, 90.0)]],
        0x54 => vec![vec![(60.0, 700.0), (440.0, 700.0)], vec![(250.0, 700.0), (250.0, 0.0)]],
        0x55 => vec![vec![(90.0, 700.0), (90.0, 200.0)], arc(250.0, 200.0, 160.0, 200.0, 180.0, 360.0, 12), vec![(410.0, 200.0), (410.0, 700.0)]],
        0x56 => vec![vec![(60.0, 700.0), (250.0, 0.0), (440.0, 700.0)]],
        0x57 => vec![vec![(40.0, 700.0), (150.0, 0.0), (250.0, 450.0), (350.0, 0.0), (460.0, 700.0)]],
        0x58 => vec![vec![(80.0, 700.0), (420.0, 0.0)], vec![(420.0, 700.0), (80.0, 0.0)]],
        0x59 => vec![vec![(70.0, 700.0), (250.0, 360.0), (430.0, 700.0)], vec![(250.0, 360.0), (250.0, 0.0)]],
        0x5A => vec![vec![(80.0, 700.0), (420.0, 700.0), (80.0, 0.0), (420.0, 0.0)]],
        0x5B => vec![vec![(340.0, 740.0), (160.0, 740.0), (160.0, -120.0), (340.0, -120.0)]],
        0x5C => vec![vec![(80.0, 740.0), (420.0, -80.0)]],
        0x5D => vec![vec![(160.0, 740.0), (340.0, 740.0), (340.0, -120.0), (160.0, -120.0)]],
        0x5E => vec![vec![(100.0, 480.0), (250.0, 700.0), (400.0, 480.0)]],
        0x5F => vec![vec![(40.0, -100.0), (460.0, -100.0)]],
        0x60 => vec![vec![(180.0, 720.0), (280.0, 580.0)]],
        0x61 => vec![arc(240.0, 250.0, 150.0, 250.0, 0.0, 360.0, 22), vec![(390.0, 500.0), (390.0, 0.0)]],
        0x62 => vec![vec![(100.0, 720.0), (100.0, 0.0)], arc(250.0, 250.0, 150.0, 250.0, 0.0, 360.0, 22)],
        0x63 => vec![arc(260.0, 250.0, 160.0, 250.0, 50.0, 310.0, 18)],
        0x64 => vec![arc(240.0, 250.0, 150.0, 250.0, 0.0, 360.0, 22), vec![(390.0, 720.0), (390.0, 0.0)]],
        0x65 => vec![vec![(90.0, 250.0), (400.0, 250.0), (390.0, 400.0), (300.0, 500.0), (180.0, 490.0), (100.0, 380.0), (90.0, 200.0), (150.0, 50.0), (280.0, 0.0), (400.0, 70.0)]],
        0x66 => vec![vec![(360.0, 680.0), (280.0, 720.0), (210.0, 660.0), (200.0, 0.0)], vec![(90.0, 500.0), (340.0, 500.0)]],
        0x67 => vec![arc(240.0, 250.0, 150.0, 250.0, 0.0, 360.0, 22), vec![(390.0, 500.0), (390.0, -120.0), (320.0, -220.0), (180.0, -210.0), (110.0, -140.0)]],
        0x68 => vec![vec![(100.0, 720.0), (100.0, 0.0)], vec![(100.0, 330.0), (180.0, 480.0), (300.0, 500.0), (390.0, 400.0), (390.0, 0.0)]],
        0x69 => vec![vec![(250.0, 500.0), (250.0, 0.0)], vec![(250.0, 680.0), (250.0, 660.0)]],
        0x6A => vec![vec![(300.0, 500.0), (300.0, -120.0), (230.0, -220.0), (130.0, -190.0)], vec![(300.0, 680.0), (300.0, 660.0)]],
        0x6B => vec![vec![(110.0, 720.0), (110.0, 0.0)], vec![(380.0, 500.0), (120.0, 220.0)], vec![(210.0, 310.0), (400.0, 0.0)]],
        0x6C => vec![vec![(230.0, 720.0), (230.0, 80.0), (280.0, 0.0), (340.0, 20.0)]],
        0x6D => vec![vec![(60.0, 500.0), (60.0, 0.0)], vec![(60.0, 340.0), (120.0, 480.0), (210.0, 500.0), (250.0, 390.0), (250.0, 0.0)], vec![(250.0, 340.0), (310.0, 480.0), (400.0, 500.0), (450.0, 390.0), (450.0, 0.0)]],
        0x6E => vec![vec![(100.0, 500.0), (100.0, 0.0)], vec![(100.0, 330.0), (180.0, 480.0), (300.0, 500.0), (390.0, 400.0), (390.0, 0.0)]],
        0x6F => vec![arc(250.0, 250.0, 170.0, 250.0, 0.0, 360.0, 24)],
        0x70 => vec![vec![(100.0, 500.0), (100.0, -220.0)], arc(250.0, 250.0, 150.0, 250.0, 0.0, 360.0, 22)],
        0x71 => vec![arc(240.0, 250.0, 150.0, 250.0, 0.0, 360.0, 22), vec![(390.0, 500.0), (390.0, -220.0)]],
        0x72 => vec![vec![(130.0, 500.0), (130.0, 0.0)], vec![(130.0, 320.0), (210.0, 470.0), (320.0, 500.0), (390.0, 450.0)]],
        0x73 => vec![vec![(390.0, 420.0), (320.0, 500.0), (180.0, 500.0), (110.0, 420.0), (140.0, 320.0), (260.0, 270.0), (370.0, 210.0), (390.0, 100.0), (310.0, 10.0), (170.0, 0.0), (100.0, 70.0)]],
        0x74 => vec![vec![(220.0, 680.0), (220.0, 90.0), (280.0, 0.0), (370.0, 30.0)], vec![(90.0, 500.0), (360.0, 500.0)]],
        0x75 => vec![vec![(100.0, 500.0), (100.0, 120.0), (170.0, 10.0), (300.0, 0.0), (390.0, 120.0)], vec![(390.0, 500.0), (390.0, 0.0)]],
        0x76 => vec![vec![(70.0, 500.0), (250.0, 0.0), (430.0, 500.0)]],
        0x77 => vec![vec![(40.0, 500.0), (140.0, 0.0), (250.0, 360.0), (360.0, 0.0), (460.0, 500.0)]],
        0x78 => vec![vec![(90.0, 500.0), (410.0, 0.0)], vec![(410.0, 500.0), (90.0, 0.0)]],
        0x79 => vec![vec![(70.0, 500.0), (250.0, 40.0)], vec![(430.0, 500.0), (200.0, -180.0), (110.0, -210.0)]],
        0x7A => vec![vec![(90.0, 500.0), (410.0, 500.0), (90.0, 0.0), (410.0, 0.0)]],
        0x7B => vec![vec![(340.0, 740.0), (250.0, 700.0), (230.0, 560.0), (230.0, 420.0), (150.0, 320.0), (230.0, 220.0), (230.0, 60.0), (250.0, -80.0), (340.0, -120.0)]],
        0x7C => vec![vec![(250.0, 740.0), (250.0, -120.0)]],
        0x7D => vec![vec![(160.0, 740.0), (250.0, 700.0), (270.0, 560.0), (270.0, 420.0), (350.0, 320.0), (270.0, 220.0), (270.0, 60.0), (250.0, -80.0), (160.0, -120.0)]],
        0x7E => vec![vec![(70.0, 320.0), (150.0, 400.0), (250.0, 400.0), (330.0, 300.0), (420.0, 320.0)]],
        0x3001 => vec![vec![(200.0, 120.0), (330.0, -20.0)]],
        0x3002 => vec![arc(230.0, 40.0, 90.0, 90.0, 0.0, 360.0, 16)],
        0xFF0C => vec![vec![(260.0, 60.0), (180.0, -140.0)]],
        0x300C => vec![vec![(520.0, 700.0), (300.0, 700.0), (300.0, 380.0)]],
        0x300D => vec![vec![(480.0, 320.0), (700.0, 320.0), (700.0, 0.0)]],
        0x300A => vec![vec![(560.0, 700.0), (300.0, 350.0), (560.0, 0.0)], vec![(720.0, 700.0), (460.0, 350.0), (720.0, 0.0)]],
        0x300B => vec![vec![(300.0, 700.0), (560.0, 350.0), (300.0, 0.0)], vec![(460.0, 700.0), (720.0, 350.0), (460.0, 0.0)]],
        0x2014 => vec![vec![(40.0, 350.0), (960.0, 350.0)]],
        0x2026 => vec![vec![(150.0, 50.0), (150.0, 30.0)], vec![(500.0, 50.0), (500.0, 30.0)], vec![(850.0, 50.0), (850.0, 30.0)]],
        0x00B7 => vec![vec![(500.0, 360.0), (500.0, 340.0)]],
        _ => return None,
    };
    Some((adv, strokes))
}
