#[derive(Clone, Copy)]
pub struct Point {
    pub x: i16,
    pub y: i16,
    pub on_curve: bool,
}

struct GlyphEntry {
    advance: u16,
    contour_start: u32,
    contour_count: u16,
}

pub struct TinyCjkModel {
    codepoints: Vec<u32>,
    glyphs: Vec<GlyphEntry>,
    contour_pt_starts: Vec<u32>,
    contour_pt_lens: Vec<u16>,
    points: Vec<Point>,
}

fn read_u16_le(data: &[u8], off: usize) -> Option<u16> {
    if off + 2 > data.len() {
        return None;
    }
    Some(u16::from_le_bytes([data[off], data[off + 1]]))
}

fn read_u32_le(data: &[u8], off: usize) -> Option<u32> {
    if off + 4 > data.len() {
        return None;
    }
    Some(u32::from_le_bytes([
        data[off],
        data[off + 1],
        data[off + 2],
        data[off + 3],
    ]))
}

struct Cursor<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }
    fn u8(&mut self) -> Result<u8, i32> {
        if self.pos >= self.buf.len() {
            return Err(-10);
        }
        let v = self.buf[self.pos];
        self.pos += 1;
        Ok(v)
    }
    fn u16_le(&mut self) -> Result<u16, i32> {
        if self.pos + 2 > self.buf.len() {
            return Err(-11);
        }
        let v = u16::from_le_bytes([self.buf[self.pos], self.buf[self.pos + 1]]);
        self.pos += 2;
        Ok(v)
    }
    fn i16_le(&mut self) -> Result<i16, i32> {
        if self.pos + 2 > self.buf.len() {
            return Err(-12);
        }
        let v = i16::from_le_bytes([self.buf[self.pos], self.buf[self.pos + 1]]);
        self.pos += 2;
        Ok(v)
    }
    fn varint(&mut self) -> Result<u32, i32> {
        let mut out: u32 = 0;
        let mut shift: u32 = 0;
        loop {
            let b = self.u8()?;
            out |= ((b & 0x7F) as u32) << shift;
            if (b & 0x80) == 0 {
                return Ok(out);
            }
            shift += 7;
            if shift > 28 {
                return Err(-13);
            }
        }
    }
    fn s8_esc(&mut self) -> Result<i32, i32> {
        let b = self.u8()? as i8;
        if b == -128 {
            Ok(self.i16_le()? as i32)
        } else {
            Ok(b as i32)
        }
    }
}

impl TinyCjkModel {
    pub fn from_bytes(data: &[u8]) -> Result<Self, i32> {
        if data.len() < 42 || &data[0..4] != b"TCJ3" {
            return Err(-2);
        }
        let grid_scale = read_u16_le(data, 4).ok_or(-3)? as i32;
        let num_glyphs = read_u32_le(data, 6).ok_or(-3)? as usize;
        let len_cps = read_u32_le(data, 10).ok_or(-3)? as usize;
        let len_advs = read_u32_le(data, 14).ok_or(-3)? as usize;
        let len_meta = read_u32_le(data, 18).ok_or(-3)? as usize;
        let len_sx = read_u32_le(data, 22).ok_or(-3)? as usize;
        let len_sy = read_u32_le(data, 26).ok_or(-3)? as usize;
        let len_flags = read_u32_le(data, 30).ok_or(-3)? as usize;
        let len_dx = read_u32_le(data, 34).ok_or(-3)? as usize;
        let len_dy = read_u32_le(data, 38).ok_or(-3)? as usize;

        let total = 42usize
            .checked_add(len_cps)
            .and_then(|v| v.checked_add(len_advs))
            .and_then(|v| v.checked_add(len_meta))
            .and_then(|v| v.checked_add(len_sx))
            .and_then(|v| v.checked_add(len_sy))
            .and_then(|v| v.checked_add(len_flags))
            .and_then(|v| v.checked_add(len_dx))
            .and_then(|v| v.checked_add(len_dy))
            .ok_or(-4)?;
        if total > data.len() || len_advs != num_glyphs {
            return Err(-5);
        }

        let mut off = 42;
        let mut c_cps = Cursor::new(&data[off..off + len_cps]);
        off += len_cps;
        let advs_slice = &data[off..off + len_advs];
        off += len_advs;
        let mut c_meta = Cursor::new(&data[off..off + len_meta]);
        off += len_meta;
        let mut c_sx = Cursor::new(&data[off..off + len_sx]);
        off += len_sx;
        let mut c_sy = Cursor::new(&data[off..off + len_sy]);
        off += len_sy;
        let mut c_flags = Cursor::new(&data[off..off + len_flags]);
        off += len_flags;
        let mut c_dx = Cursor::new(&data[off..off + len_dx]);
        off += len_dx;
        let mut c_dy = Cursor::new(&data[off..off + len_dy]);

        let mut codepoints = Vec::with_capacity(num_glyphs);
        let mut glyphs = Vec::with_capacity(num_glyphs);
        let mut contour_pt_starts = Vec::with_capacity(num_glyphs * 5);
        let mut contour_pt_lens = Vec::with_capacity(num_glyphs * 5);
        let mut points = Vec::with_capacity(len_flags);

        let mut prev_cp: u32 = 0;
        for g_idx in 0..num_glyphs {
            prev_cp = prev_cp.wrapping_add(c_cps.varint()?);
            codepoints.push(prev_cp);

            let advance = (advs_slice[g_idx] as u16) * (grid_scale as u16);
            let contour_count = c_meta.u8()? as u16;
            let contour_start = contour_pt_starts.len() as u32;

            let mut prev_sx: i32 = 0;
            let mut prev_sy: i32 = 0;

            for _ in 0..contour_count {
                let n_raw = c_meta.u8()?;
                let n = if n_raw < 255 {
                    n_raw as usize
                } else {
                    c_meta.u16_le()? as usize
                };
                let pt_start = points.len() as u32;
                contour_pt_starts.push(pt_start);
                contour_pt_lens.push(n as u16);

                if n == 0 {
                    continue;
                }
                let x0 = prev_sx + c_sx.s8_esc()?;
                let y0 = prev_sy + c_sy.s8_esc()?;
                prev_sx = x0;
                prev_sy = y0;
                let f0 = c_flags.u8()?;
                points.push(Point {
                    x: (x0 * grid_scale) as i16,
                    y: (y0 * grid_scale) as i16,
                    on_curve: (f0 & 1) != 0,
                });

                let mut px = x0;
                let mut py = y0;
                for _ in 1..n {
                    let f = c_flags.u8()?;
                    if (f & 2) != 0 {
                        px += c_dx.s8_esc()?;
                    }
                    if (f & 4) != 0 {
                        py += c_dy.s8_esc()?;
                    }
                    points.push(Point {
                        x: (px * grid_scale) as i16,
                        y: (py * grid_scale) as i16,
                        on_curve: (f & 1) != 0,
                    });
                }
            }

            glyphs.push(GlyphEntry {
                advance,
                contour_start,
                contour_count,
            });
        }

        Ok(Self {
            codepoints,
            glyphs,
            contour_pt_starts,
            contour_pt_lens,
            points,
        })
    }

    pub fn char_count(&self) -> usize {
        self.codepoints.len()
    }

    pub fn get_glyph(&self, cp: u32, embolden: f32) -> Option<(u16, Vec<Vec<(i16, i16, bool)>>)> {
        let idx = self.codepoints.binary_search(&cp).ok()?;
        let entry = &self.glyphs[idx];
        let c_start = entry.contour_start as usize;
        let c_end = c_start + entry.contour_count as usize;
        let mut contours = Vec::with_capacity(entry.contour_count as usize);

        for c_idx in c_start..c_end {
            let p_start = self.contour_pt_starts[c_idx] as usize;
            let p_len = self.contour_pt_lens[c_idx] as usize;
            let slice = &self.points[p_start..p_start + p_len];
            if embolden <= 0.5 || p_len < 3 {
                let pts = slice.iter().map(|p| (p.x, p.y, p.on_curve)).collect();
                contours.push(pts);
            } else {
                contours.push(offset_contour(slice, embolden));
            }
        }
        Some((entry.advance, contours))
    }
}

/// Outward contour-normal offset for clean synthetic Bold.
/// TrueType outer contours are CW and inner holes are CCW; in both cases,
/// the left-hand normal (-dy, +dx) points outward from the filled stroke!
fn offset_contour(pts: &[Point], offset: f32) -> Vec<(i16, i16, bool)> {
    let n = pts.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let p_prev = pts[(i + n - 1) % n];
        let p_curr = pts[i];
        let p_next = pts[(i + 1) % n];

        let dx1 = (p_curr.x - p_prev.x) as f32;
        let dy1 = (p_curr.y - p_prev.y) as f32;
        let len1 = (dx1 * dx1 + dy1 * dy1).sqrt();

        let dx2 = (p_next.x - p_curr.x) as f32;
        let dy2 = (p_next.y - p_curr.y) as f32;
        let len2 = (dx2 * dx2 + dy2 * dy2).sqrt();

        let (nx1, ny1) = if len1 > 1e-3 {
            (-dy1 / len1, dx1 / len1)
        } else {
            (0.0, 0.0)
        };
        let (nx2, ny2) = if len2 > 1e-3 {
            (-dy2 / len2, dx2 / len2)
        } else {
            (nx1, ny1)
        };

        let bx = nx1 + nx2;
        let by = ny1 + ny2;
        let blen = (bx * bx + by * by).sqrt();

        let (ox, oy) = if blen > 1e-3 {
            let ux = bx / blen;
            let uy = by / blen;
            // Miter scale = 1 / dot(u, n1), clamped to 1.35 to prevent spikes at acute tips
            let dot = (ux * nx1 + uy * ny1).max(0.74);
            let scale = (offset / dot).min(offset * 1.35);
            (ux * scale, uy * scale)
        } else {
            (nx1 * offset, ny1 * offset)
        };

        let nx = (p_curr.x as f32 + ox).round().clamp(-3000.0, 3000.0) as i16;
        let ny = (p_curr.y as f32 + oy).round().clamp(-3000.0, 3000.0) as i16;
        out.push((nx, ny, p_curr.on_curve));
    }
    out
}
