mod heiti;
mod model;
mod ttf;

use std::alloc::{alloc as std_alloc, dealloc as std_dealloc, Layout};
use std::collections::BTreeSet;
use std::ptr::{addr_of, addr_of_mut};
use std::slice;

use model::TinyCjkModel;
use ttf::{build_ttf, GlyphData};

static mut MODEL: Option<TinyCjkModel> = None;
static mut LAST_TTF: Vec<u8> = Vec::new();

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    if len == 0 {
        return std::ptr::null_mut();
    }
    let layout = match Layout::from_size_align(len, 8) {
        Ok(l) => l,
        Err(_) => return std::ptr::null_mut(),
    };
    unsafe { std_alloc(layout) }
}

#[no_mangle]
pub extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    if ptr.is_null() || len == 0 {
        return;
    }
    if let Ok(layout) = Layout::from_size_align(len, 8) {
        unsafe { std_dealloc(ptr, layout) }
    }
}

#[no_mangle]
pub extern "C" fn init_model(ptr: *const u8, len: usize) -> i32 {
    if ptr.is_null() || len == 0 {
        return -1;
    }
    let data = unsafe { slice::from_raw_parts(ptr, len) };
    match TinyCjkModel::from_bytes(data) {
        Ok(m) => {
            let count = m.char_count() as i32;
            unsafe {
                *addr_of_mut!(MODEL) = Some(m);
            }
            count
        }
        Err(code) => code,
    }
}

#[no_mangle]
pub extern "C" fn build_subset_ttf(utf8_ptr: *const u8, utf8_len: usize, stroke_width: f32) -> i32 {
    let model = unsafe {
        match (*addr_of!(MODEL)).as_ref() {
            Some(m) => m,
            None => return -1,
        }
    };
    if utf8_ptr.is_null() && utf8_len > 0 {
        return -2;
    }
    let bytes = if utf8_len == 0 {
        &[][..]
    } else {
        unsafe { slice::from_raw_parts(utf8_ptr, utf8_len) }
    };
    let text = match std::str::from_utf8(bytes) {
        Ok(s) => s,
        Err(_) => return -3,
    };

    let sw = if stroke_width.is_finite() && stroke_width > 5.0 {
        stroke_width as f64
    } else {
        56.0
    };

    let mut cps = BTreeSet::new();
    // Always include space so line layout works cleanly
    cps.insert(0x20u32);
    for ch in text.chars() {
        cps.insert(ch as u32);
    }

    let mut glyphs = Vec::with_capacity(cps.len() + 1);
    // .notdef glyph (hollow box: outer CW, inner CCW)
    glyphs.push(GlyphData {
        codepoint: None,
        advance: 500,
        contours: vec![
            vec![(50, 0), (50, 700), (450, 700), (450, 0)],
            vec![(100, 50), (400, 50), (400, 650), (100, 650)],
        ],
    });

    for cp in cps {
        if model.has_char(cp) {
            if let Some(strokes) = model.assemble(cp) {
                let contours = heiti::cjk_strokes_to_contours(&strokes, sw);
                glyphs.push(GlyphData {
                    codepoint: Some(cp),
                    advance: 1000,
                    contours,
                });
            }
        } else if let Some((adv, strokes)) = heiti::get_ascii_strokes(cp) {
            let contours = heiti::ascii_strokes_to_contours(&strokes, sw);
            glyphs.push(GlyphData {
                codepoint: Some(cp),
                advance: adv,
                contours,
            });
        }
    }

    let is_bold = sw >= 74.0;
    let ttf_bytes = build_ttf(&glyphs, is_bold);
    let len = ttf_bytes.len() as i32;
    unsafe {
        *addr_of_mut!(LAST_TTF) = ttf_bytes;
    }
    len
}

#[no_mangle]
pub extern "C" fn get_ttf_ptr() -> *const u8 {
    unsafe { (*addr_of!(LAST_TTF)).as_ptr() }
}

#[no_mangle]
pub extern "C" fn get_ttf_len() -> usize {
    unsafe { (*addr_of!(LAST_TTF)).len() }
}
