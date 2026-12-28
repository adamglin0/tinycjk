pub struct GlyphData {
    pub codepoint: Option<u32>, // None for .notdef
    pub advance: u16,
    pub contours: Vec<Vec<(i16, i16, bool)>>,
}

struct Buf(Vec<u8>);

impl Buf {
    fn new() -> Self {
        Self(Vec::new())
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn i16(&mut self, v: i16) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn i64(&mut self, v: i64) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn bytes(&mut self, b: &[u8]) {
        self.0.extend_from_slice(b);
    }
    fn pad4(&mut self) {
        while self.0.len() % 4 != 0 {
            self.0.push(0);
        }
    }
}

fn table_checksum(data: &[u8]) -> u32 {
    let mut sum: u32 = 0;
    let mut i = 0;
    while i < data.len() {
        let b0 = data[i] as u32;
        let b1 = if i + 1 < data.len() { data[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < data.len() { data[i + 2] as u32 } else { 0 };
        let b3 = if i + 3 < data.len() { data[i + 3] as u32 } else { 0 };
        sum = sum.wrapping_add((b0 << 24) | (b1 << 16) | (b2 << 8) | b3);
        i += 4;
    }
    sum
}

fn encode_glyph(contours: &[Vec<(i16, i16, bool)>]) -> (Vec<u8>, [i16; 4], u16, u16) {
    let non_empty: Vec<&Vec<(i16, i16, bool)>> = contours.iter().filter(|c| c.len() >= 2).collect();
    if non_empty.is_empty() {
        return (Vec::new(), [0, 0, 0, 0], 0, 0);
    }
    let mut x_min = i16::MAX;
    let mut y_min = i16::MAX;
    let mut x_max = i16::MIN;
    let mut y_max = i16::MIN;
    let mut total_pts = 0usize;
    for c in &non_empty {
        for &(x, y, _) in *c {
            if x < x_min { x_min = x; }
            if x > x_max { x_max = x; }
            if y < y_min { y_min = y; }
            if y > y_max { y_max = y; }
        }
        total_pts += c.len();
    }

    let mut b = Buf::new();
    b.i16(non_empty.len() as i16);
    b.i16(x_min);
    b.i16(y_min);
    b.i16(x_max);
    b.i16(y_max);

    let mut end_pt: u16 = 0;
    for c in &non_empty {
        end_pt += c.len() as u16;
        b.u16(end_pt - 1);
    }
    b.u16(0); // instructionLength = 0

    let mut flags = Vec::with_capacity(total_pts);
    let mut x_bytes = Vec::with_capacity(total_pts * 2);
    let mut y_bytes = Vec::with_capacity(total_pts * 2);

    let mut prev_x: i32 = 0;
    let mut prev_y: i32 = 0;
    for c in &non_empty {
        for &(x, y, on_curve) in *c {
            let dx = x as i32 - prev_x;
            let dy = y as i32 - prev_y;
            prev_x = x as i32;
            prev_y = y as i32;

            let mut flag: u8 = if on_curve { 0x01 } else { 0x00 }; // ON_CURVE
            if dx == 0 {
                flag |= 0x10; // X_IS_SAME
            } else if (-255..=255).contains(&dx) {
                flag |= 0x02; // X_SHORT
                if dx > 0 {
                    flag |= 0x10; // POSITIVE
                    x_bytes.push(dx as u8);
                } else {
                    x_bytes.push((-dx) as u8);
                }
            } else {
                x_bytes.extend_from_slice(&(dx as i16).to_be_bytes());
            }

            if dy == 0 {
                flag |= 0x20; // Y_IS_SAME
            } else if (-255..=255).contains(&dy) {
                flag |= 0x04; // Y_SHORT
                if dy > 0 {
                    flag |= 0x20; // POSITIVE
                    y_bytes.push(dy as u8);
                } else {
                    y_bytes.push((-dy) as u8);
                }
            } else {
                y_bytes.extend_from_slice(&(dy as i16).to_be_bytes());
            }
            flags.push(flag);
        }
    }

    b.bytes(&flags);
    b.bytes(&x_bytes);
    b.bytes(&y_bytes);
    b.pad4();
    (b.0, [x_min, y_min, x_max, y_max], total_pts as u16, non_empty.len() as u16)
}

fn build_cmap(mapping: &[(u32, u16)]) -> Vec<u8> {
    // mapping is sorted by codepoint
    // Build Format 4 (BMP)
    let bmp: Vec<(u16, u16)> = mapping
        .iter()
        .filter(|&&(cp, _)| cp <= 0xFFFF)
        .map(|&(cp, gid)| (cp as u16, gid))
        .collect();

    // Group into contiguous segments where (cp - prev_cp == 1) && (gid - prev_gid == 1)
    let mut segs: Vec<(u16, u16, i16)> = Vec::new();
    for &(cp, gid) in &bmp {
        if let Some(last) = segs.last_mut() {
            let expected_gid = (cp as i32 + last.2 as i32) as u16;
            if cp == last.1 + 1 && gid == expected_gid {
                last.1 = cp;
                continue;
            }
        }
        let delta = (gid as i32 - cp as i32) as i16;
        segs.push((cp, cp, delta));
    }
    segs.push((0xFFFF, 0xFFFF, 1)); // required sentinel

    let seg_count = segs.len() as u16;
    let seg_count_x2 = seg_count * 2;
    let mut entry_selector: u16 = 0;
    let mut search_range: u16 = 2;
    while (search_range << 1) <= seg_count_x2 {
        search_range <<= 1;
        entry_selector += 1;
    }
    let range_shift = seg_count_x2 - search_range;

    let mut fmt4 = Buf::new();
    let fmt4_len = 16 + (seg_count as usize) * 8;
    fmt4.u16(4); // format
    fmt4.u16(fmt4_len as u16);
    fmt4.u16(0); // language
    fmt4.u16(seg_count_x2);
    fmt4.u16(search_range);
    fmt4.u16(entry_selector);
    fmt4.u16(range_shift);
    for &(_, end, _) in &segs {
        fmt4.u16(end);
    }
    fmt4.u16(0); // reservedPad
    for &(start, _, _) in &segs {
        fmt4.u16(start);
    }
    for &(_, _, delta) in &segs {
        fmt4.i16(delta);
    }
    for _ in 0..segs.len() {
        fmt4.u16(0); // idRangeOffset
    }

    // Build Format 12 (Full Unicode)
    let mut groups: Vec<(u32, u32, u32)> = Vec::new();
    for &(cp, gid) in mapping {
        let gid32 = gid as u32;
        if let Some(last) = groups.last_mut() {
            if cp == last.1 + 1 && gid32 == last.2 + (cp - last.0) {
                last.1 = cp;
                continue;
            }
        }
        groups.push((cp, cp, gid32));
    }
    let mut fmt12 = Buf::new();
    let fmt12_len = 16 + groups.len() * 12;
    fmt12.u16(12);
    fmt12.u16(0);
    fmt12.u32(fmt12_len as u32);
    fmt12.u32(0); // language
    fmt12.u32(groups.len() as u32);
    for &(start, end, start_gid) in &groups {
        fmt12.u32(start);
        fmt12.u32(end);
        fmt12.u32(start_gid);
    }

    // Header: 3 encoding records: (0, 3)->fmt4, (3, 1)->fmt4, (3, 10)->fmt12
    let mut out = Buf::new();
    out.u16(0); // version
    out.u16(3); // numTables
    let off_fmt4 = 4 + 3 * 8;
    let off_fmt12 = off_fmt4 + fmt4.0.len();

    out.u16(0); out.u16(3); out.u32(off_fmt4 as u32);
    out.u16(3); out.u16(1); out.u32(off_fmt4 as u32);
    out.u16(3); out.u16(10); out.u32(off_fmt12 as u32);
    out.bytes(&fmt4.0);
    out.bytes(&fmt12.0);
    out.0
}

fn build_name(family: &str, style: &str) -> Vec<u8> {
    let full = format!("{} {}", family, style);
    let ps = format!("{}-{}", family, style);
    let entries: [(u16, &str); 6] = [
        (1, family),
        (2, style),
        (3, &ps),
        (4, &full),
        (5, "Version 3.0"),
        (6, &ps),
    ];

    let mut records: Vec<(u16, u16, u16, u16, Vec<u8>)> = Vec::new();
    // Platform 1 (Mac), Encoding 0 (Roman), Language 0
    for &(id, s) in &entries {
        records.push((1, 0, 0, id, s.as_bytes().to_vec()));
    }
    // Platform 3 (Windows), Encoding 1 (Unicode BMP), Language 0x0409 (en-US)
    for &(id, s) in &entries {
        let mut u16b = Vec::with_capacity(s.len() * 2);
        for cu in s.encode_utf16() {
            u16b.extend_from_slice(&cu.to_be_bytes());
        }
        records.push((3, 1, 0x0409, id, u16b));
    }

    let count = records.len() as u16;
    let string_offset = 6 + count * 12;
    let mut b = Buf::new();
    b.u16(0); // format
    b.u16(count);
    b.u16(string_offset);

    let mut strings = Vec::new();
    for (plat, enc, lang, id, data) in records {
        let off = strings.len() as u16;
        let len = data.len() as u16;
        strings.extend_from_slice(&data);
        b.u16(plat);
        b.u16(enc);
        b.u16(lang);
        b.u16(id);
        b.u16(len);
        b.u16(off);
    }
    b.bytes(&strings);
    b.0
}

pub fn build_ttf(glyphs: &[GlyphData], is_bold: bool) -> Vec<u8> {
    let num_glyphs = glyphs.len() as u16;
    let mut glyf = Buf::new();
    let mut loca = Buf::new();
    let mut hmtx = Buf::new();

    let mut g_xmin = i16::MAX;
    let mut g_ymin = i16::MAX;
    let mut g_xmax = i16::MIN;
    let mut g_ymax = i16::MIN;
    let mut max_points: u16 = 0;
    let mut max_contours: u16 = 0;
    let mut max_adv: u16 = 0;
    let mut min_lsb: i16 = i16::MAX;
    let mut min_rsb: i16 = i16::MAX;
    let mut max_extent: i16 = i16::MIN;

    let mut mapping: Vec<(u32, u16)> = Vec::new();

    for (gid, g) in glyphs.iter().enumerate() {
        loca.u32(glyf.0.len() as u32);
        let (gbytes, bbox, npts, ncnt) = encode_glyph(&g.contours);
        let lsb = if gbytes.is_empty() { 0 } else { bbox[0] };
        if !gbytes.is_empty() {
            if bbox[0] < g_xmin { g_xmin = bbox[0]; }
            if bbox[1] < g_ymin { g_ymin = bbox[1]; }
            if bbox[2] > g_xmax { g_xmax = bbox[2]; }
            if bbox[3] > g_ymax { g_ymax = bbox[3]; }
            if npts > max_points { max_points = npts; }
            if ncnt > max_contours { max_contours = ncnt; }
            if lsb < min_lsb { min_lsb = lsb; }
            let rsb = (g.advance as i32 - bbox[2] as i32).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
            if rsb < min_rsb { min_rsb = rsb; }
            if bbox[2] > max_extent { max_extent = bbox[2]; }
        }
        if g.advance > max_adv { max_adv = g.advance; }
        glyf.bytes(&gbytes);
        hmtx.u16(g.advance);
        hmtx.i16(lsb);
        if let Some(cp) = g.codepoint {
            mapping.push((cp, gid as u16));
        }
    }
    loca.u32(glyf.0.len() as u32);

    if g_xmin == i16::MAX {
        g_xmin = 0; g_ymin = 0; g_xmax = 0; g_ymax = 0;
        min_lsb = 0; min_rsb = 0; max_extent = 0;
    }

    mapping.sort_by_key(|&(cp, _)| cp);
    let first_cp = mapping.first().map(|&(cp, _)| cp.min(0xFFFF) as u16).unwrap_or(0x20);
    let last_cp = mapping.last().map(|&(cp, _)| cp.min(0xFFFF) as u16).unwrap_or(0x20);

    let cmap_bytes = build_cmap(&mapping);
    let style = if is_bold { "Bold" } else { "Regular" };
    let name_bytes = build_name("TinyCJK-Heiti", style);

    // head (54 bytes)
    let mut head = Buf::new();
    head.u16(1); head.u16(0); // version 1.0
    head.u32(0x00010000); // fontRevision
    head.u32(0); // checkSumAdjustment (filled later)
    head.u32(0x5F0F3CF5); // magicNumber
    head.u16(0x000B); // flags
    head.u16(1000); // unitsPerEm
    head.i64(3881300000); // created (Dec 2026, Mac epoch)
    head.i64(3881300000); // modified
    head.i16(g_xmin);
    head.i16(g_ymin);
    head.i16(g_xmax);
    head.i16(g_ymax);
    head.u16(if is_bold { 1 } else { 0 }); // macStyle
    head.u16(8); // lowestRecPPEM
    head.i16(2); // fontDirectionHint
    head.i16(1); // indexToLocFormat (32-bit long)
    head.i16(0); // glyphDataFormat

    // hhea (36 bytes)
    let mut hhea = Buf::new();
    hhea.u16(1); hhea.u16(0);
    hhea.i16(880); // ascender
    hhea.i16(-140); // descender
    hhea.i16(0); // lineGap
    hhea.u16(max_adv);
    hhea.i16(min_lsb);
    hhea.i16(min_rsb);
    hhea.i16(max_extent);
    hhea.i16(1); // caretSlopeRise
    hhea.i16(0); // caretSlopeRun
    hhea.i16(0); // caretOffset
    hhea.i16(0); hhea.i16(0); hhea.i16(0); hhea.i16(0);
    hhea.i16(0); // metricDataFormat
    hhea.u16(num_glyphs);

    // maxp (version 1.0, 32 bytes)
    let mut maxp = Buf::new();
    maxp.u32(0x00010000);
    maxp.u16(num_glyphs);
    maxp.u16(max_points);
    maxp.u16(max_contours);
    for _ in 0..11 {
        maxp.u16(0);
    }

    // OS/2 (version 4, 96 bytes)
    let mut os2 = Buf::new();
    os2.u16(4); // version
    os2.i16(900); // xAvgCharWidth
    os2.u16(if is_bold { 700 } else { 400 }); // usWeightClass
    os2.u16(5); // usWidthClass
    os2.u16(0); // fsType
    os2.i16(650); os2.i16(600); os2.i16(0); os2.i16(75); // subscript
    os2.i16(650); os2.i16(600); os2.i16(0); os2.i16(350); // superscript
    os2.i16(50); os2.i16(300); // strikeout
    os2.i16(0); // sFamilyClass
    os2.bytes(&[0u8; 10]); // panose
    os2.u32(1); // ulUnicodeRange1 (Basic Latin)
    os2.u32(1 << 27); // ulUnicodeRange2 (bit 59: CJK Unified Ideographs)
    os2.u32(0);
    os2.u32(0);
    os2.bytes(b"TCJK"); // achVendID
    os2.u16(if is_bold { 0x00A0 } else { 0x00C0 }); // fsSelection (BOLD|USE_TYPO or REGULAR|USE_TYPO)
    os2.u16(first_cp);
    os2.u16(last_cp);
    os2.i16(880); // sTypoAscender
    os2.i16(-120); // sTypoDescender
    os2.i16(0); // sTypoLineGap
    os2.u16(1160); // usWinAscent
    os2.u16(288); // usWinDescent
    os2.u32(1 | (1 << 18)); // ulCodePageRange1 (Latin 1 + Chinese Simplified)
    os2.u32(0);
    os2.i16(500); // sxHeight
    os2.i16(700); // sCapHeight
    os2.u16(0); // usDefaultChar
    os2.u16(32); // usBreakChar
    os2.u16(0); // usMaxContext

    // post (version 3.0, 32 bytes)
    let mut post = Buf::new();
    post.u32(0x00030000);
    post.u32(0); // italicAngle
    post.i16(-100); // underlinePosition
    post.i16(50); // underlineThickness
    post.u32(0); // isFixedPitch
    post.u32(0); post.u32(0); post.u32(0); post.u32(0);

    // Tables sorted alphabetically by 4-byte tag
    let tables: [(&[u8; 4], Vec<u8>); 10] = [
        (b"OS/2", os2.0),
        (b"cmap", cmap_bytes),
        (b"glyf", glyf.0),
        (b"head", head.0),
        (b"hhea", hhea.0),
        (b"hmtx", hmtx.0),
        (b"loca", loca.0),
        (b"maxp", maxp.0),
        (b"name", name_bytes),
        (b"post", post.0),
    ];

    let num_tables = tables.len() as u16; // 10
    let entry_selector: u16 = 3; // floor(log2(10)) = 3
    let search_range: u16 = (1 << entry_selector) * 16; // 128
    let range_shift: u16 = num_tables * 16 - search_range; // 32

    let mut out = Buf::new();
    out.u32(0x00010000); // sfntVersion (TrueType)
    out.u16(num_tables);
    out.u16(search_range);
    out.u16(entry_selector);
    out.u16(range_shift);

    let mut offset = 12 + (num_tables as usize) * 16;
    let mut head_offset = 0usize;
    for (tag, data) in &tables {
        if *tag == b"head" {
            head_offset = offset;
        }
        let csum = table_checksum(data);
        out.bytes(*tag);
        out.u32(csum);
        out.u32(offset as u32);
        out.u32(data.len() as u32);
        offset += (data.len() + 3) & !3;
    }

    for (_, data) in &tables {
        out.bytes(data);
        out.pad4();
    }

    // Compute whole-font checksum and patch head.checkSumAdjustment
    let whole_csum = table_checksum(&out.0);
    let adj = 0xB1B0AFBA_u32.wrapping_sub(whole_csum);
    let adj_bytes = adj.to_be_bytes();
    out.0[head_offset + 8..head_offset + 12].copy_from_slice(&adj_bytes);

    out.0
}
