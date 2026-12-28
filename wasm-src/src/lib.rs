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

    // Map v2 stroke_width convention (56.0 = Regular, 92.0 = Bold) to synthetic embolden offset
    let sw = if stroke_width.is_finite() && stroke_width > 5.0 {
        stroke_width
    } else {
        56.0
    };
    let embolden = if sw > 62.0 {
        ((sw - 56.0) * 0.34).clamp(0.0, 14.0)
    } else {
        0.0
    };
    let is_bold = sw >= 74.0;

    let mut cps = BTreeSet::new();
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
            vec![(50, 0, true), (50, 700, true), (450, 700, true), (450, 0, true)],
            vec![(100, 50, true), (400, 50, true), (400, 650, true), (100, 650, true)],
        ],
    });

    for cp in cps {
        if let Some((advance, contours)) = model.get_glyph(cp, embolden) {
            glyphs.push(GlyphData {
                codepoint: Some(cp),
                advance,
                contours,
            });
        }
    }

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
