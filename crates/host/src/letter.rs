//! RefinedVI: what a key says on the player's own keyboard, and one letter drawn with a font of Windows.

use alloc::vec::Vec;
use core::ffi::c_void;

use crate::win::Lazy;

static GET_KEYBOARD_LAYOUT: Lazy = Lazy::new("user32.dll", "GetKeyboardLayout");
static MAP_VIRTUAL_KEY_EX_W: Lazy = Lazy::new("user32.dll", "MapVirtualKeyExW");
static CREATE_COMPATIBLE_DC: Lazy = Lazy::new("gdi32.dll", "CreateCompatibleDC");
static CREATE_DIB_SECTION: Lazy = Lazy::new("gdi32.dll", "CreateDIBSection");
static CREATE_FONT_W: Lazy = Lazy::new("gdi32.dll", "CreateFontW");
static SELECT_OBJECT: Lazy = Lazy::new("gdi32.dll", "SelectObject");
static SET_TEXT_COLOR: Lazy = Lazy::new("gdi32.dll", "SetTextColor");
static SET_BK_MODE: Lazy = Lazy::new("gdi32.dll", "SetBkMode");
static TEXT_OUT_W: Lazy = Lazy::new("gdi32.dll", "TextOutW");
static GDI_FLUSH: Lazy = Lazy::new("gdi32.dll", "GdiFlush");
static DELETE_OBJECT: Lazy = Lazy::new("gdi32.dll", "DeleteObject");
static DELETE_DC: Lazy = Lazy::new("gdi32.dll", "DeleteDC");

/// The character of a key on the player's keyboard, without Shift. Accents too, which wait for the next letter.
pub fn said_by(code: u16) -> Option<char> {
    let (layout, map) = (GET_KEYBOARD_LAYOUT.get(), MAP_VIRTUAL_KEY_EX_W.get());
    if layout == 0 || map == 0 {
        return None;
    }
    const VK_TO_CHAR: u32 = 2;
    // SAFETY: GetKeyboardLayout's and MapVirtualKeyExW's documented signatures.
    let said = unsafe {
        let layout = core::mem::transmute::<usize, extern "system" fn(u32) -> *mut c_void>(layout)(0);
        core::mem::transmute::<usize, extern "system" fn(u32, u32, *mut c_void) -> u32>(map)(code.into(), VK_TO_CHAR, layout)
    };
    legible(said)
}

/// What Windows says of a key, if it is something to draw. Some countries' keyboards have marks of their own (0xF000 and
/// the like) on keys that say nothing alone, or two letters.
fn legible(said: u32) -> Option<char> {
    char::from_u32(said & 0xFFFF).filter(|c| !c.is_control() && !c.is_whitespace() && !matches!(c, '\u{E000}'..='\u{F8FF}'))
}

#[repr(C)]
#[derive(Default)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    image: u32,
    per_metre: [i32; 2],
    colours: [u32; 2],
}

/// A letter in black and white: how solid it is at each point, in rows of `width`, without an edge around it.
pub struct Letter {
    pub width: usize,
    pub height: usize,
    pub solid: Vec<u8>,
}

/// Draws one letter, a capital one so many points high. None: Windows can't.
pub fn draw(letter: char, capital: usize) -> Option<Letter> {
    let mut wide = [0u16; 2];
    let wide = letter.encode_utf16(&mut wide);
    let all = [&CREATE_COMPATIBLE_DC, &CREATE_DIB_SECTION, &CREATE_FONT_W, &SELECT_OBJECT, &SET_TEXT_COLOR, &SET_BK_MODE,
        &TEXT_OUT_W, &GDI_FLUSH, &DELETE_OBJECT, &DELETE_DC];
    if wide.len() != 1 || !(4..=200).contains(&capital) || all.iter().any(|f| f.get() == 0) {
        return None;
    }
    // A capital letter of Segoe UI is 0.7 of the font's size high. The letter's place: three times that size.
    let size = capital * 10 / 7;
    let side = size * 3;
    let info = BitmapInfoHeader {
        size: core::mem::size_of::<BitmapInfoHeader>() as u32,
        width: side as i32,
        // Rows from the top.
        height: -(side as i32),
        planes: 1,
        bits: 32,
        ..Default::default()
    };
    let name = b"Segoe UI\0".map(u16::from);
    const BOLD: i32 = 700;
    const ANY_CHARSET: u32 = 1;
    const SMOOTH: u32 = 4;
    const SEE_THROUGH: i32 = 1;
    type Handle = *mut c_void;
    // SAFETY: the documented signatures of these functions of gdi32.dll. The picture's memory is `side` rows of
    // `side` points of four bytes and lives until its DeleteObject; GdiFlush ends the drawing before it is read.
    let points = unsafe {
        let select = core::mem::transmute::<usize, extern "system" fn(Handle, Handle) -> Handle>(SELECT_OBJECT.get());
        let delete = core::mem::transmute::<usize, extern "system" fn(Handle) -> i32>(DELETE_OBJECT.get());
        let dc = core::mem::transmute::<usize, extern "system" fn(Handle) -> Handle>(CREATE_COMPATIBLE_DC.get())(core::ptr::null_mut());
        if dc.is_null() {
            return None;
        }
        let mut bits: *mut u32 = core::ptr::null_mut();
        let picture = core::mem::transmute::<usize, extern "system" fn(Handle, *const BitmapInfoHeader, u32, *mut *mut u32, Handle, u32) -> Handle>(
            CREATE_DIB_SECTION.get(),
        )(dc, &info, 0, &mut bits, core::ptr::null_mut(), 0);
        let font = core::mem::transmute::<
            usize,
            extern "system" fn(i32, i32, i32, i32, i32, u32, u32, u32, u32, u32, u32, u32, u32, *const u16) -> Handle,
        >(CREATE_FONT_W.get())(-(size as i32), 0, 0, 0, BOLD, 0, 0, 0, ANY_CHARSET, 0, 0, SMOOTH, 0, name.as_ptr());
        let mut points = Vec::new();
        if !picture.is_null() && !bits.is_null() && !font.is_null() {
            let before = (select(dc, picture), select(dc, font));
            core::mem::transmute::<usize, extern "system" fn(Handle, u32) -> u32>(SET_TEXT_COLOR.get())(dc, 0x00FF_FFFF);
            core::mem::transmute::<usize, extern "system" fn(Handle, i32) -> i32>(SET_BK_MODE.get())(dc, SEE_THROUGH);
            let drawn = core::mem::transmute::<usize, extern "system" fn(Handle, i32, i32, *const u16, i32) -> i32>(TEXT_OUT_W.get())(
                dc, size as i32, size as i32, wide.as_ptr(), 1,
            );
            core::mem::transmute::<usize, extern "system" fn() -> i32>(GDI_FLUSH.get())();
            if drawn != 0 {
                points.extend(core::slice::from_raw_parts(bits, side * side).iter().map(|p| (p >> 8) as u8));
            }
            select(dc, before.1);
            select(dc, before.0);
        }
        for made in [font, picture] {
            if !made.is_null() {
                delete(made);
            }
        }
        core::mem::transmute::<usize, extern "system" fn(Handle) -> i32>(DELETE_DC.get())(dc);
        points
    };
    // Only the letter itself.
    let (mut x0, mut y0, mut x1, mut y1) = (side, side, 0, 0);
    for (i, _) in points.iter().enumerate().filter(|(_, &p)| p > 40) {
        let (x, y) = (i % side, i / side);
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
    }
    if x1 == 0 {
        return None;
    }
    let solid = (y0..y1).flat_map(|y| points[y * side + x0..y * side + x1].iter().copied()).collect();
    Some(Letter { width: x1 - x0, height: y1 - y0, solid })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryA(name: *const u8) -> *mut core::ffi::c_void;
    }

    /// The game has these two; a test program doesn't.
    fn with_windows() {
        for name in [&b"user32.dll\0"[..], b"gdi32.dll\0"] {
            // SAFETY: LoadLibraryA's documented signature; the names end with a 0.
            assert!(!unsafe { LoadLibraryA(name.as_ptr()) }.is_null());
        }
    }

    #[test]
    fn windows_draws_a_letter() {
        with_windows();
        let (o, dots) = (draw('O', 24).unwrap(), draw('\u{D6}', 24).unwrap());
        assert_eq!([o.solid.len(), dots.solid.len()], [o.width * o.height, dots.width * dots.height]);
        // An O is as high as a capital letter and a hollow ring; the one with dots is higher and as wide.
        assert!((23..=28).contains(&o.height) && (20..=32).contains(&o.width), "{} x {}", o.width, o.height);
        assert!(dots.height > o.height + 3 && dots.width.abs_diff(o.width) <= 1, "{} x {}", dots.width, dots.height);
        assert_eq!(o.solid[o.height / 2 * o.width + o.width / 2], 0);
        assert!(o.solid[o.height / 2 * o.width + 2] > 200);
        // Nothing to see, and no single letter.
        assert!(draw(' ', 24).is_none() && draw('\u{1F600}', 24).is_none());
    }

    #[test]
    fn marks_that_are_no_letters_are_nothing_to_draw() {
        // An accent that waits for the next letter has the highest bit set.
        assert_eq!([legible(0xF6), legible(0x8000_00B4)], [Some('\u{f6}'), Some('\u{b4}')]);
        assert_eq!([0, 0x1B, 0x20, 0xF000, 0xF002, 0xD800].map(legible), [None; 6]);
    }

    #[test]
    fn a_keyboard_says_something() {
        with_windows();
        // Whatever the country: the letters' keys say one, F1 nothing.
        assert!(said_by(u16::from(b'A')).is_some_and(char::is_alphabetic));
        assert_eq!(said_by(0x70), None);
    }
}
