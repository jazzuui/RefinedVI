//! RefinedVI: pictures with several keys on them, for what a controller does with one stick ("Pitch / Roll").
//!
//! The game draws one picture beside such a word: a list of several is drawn one on top of the other. So the
//! library has a class for each (tools/build_icon_library.py, SEVERAL), and its picture is drawn here with the
//! player's own keys, out of the keycaps: the library is copied with other bitmaps in the place of the tool's.
//! A single key's picture goes in the same way (own_letters.rs).

use alloc::vec::Vec;

/// A picture is so wide and high.
pub const SIZE: usize = 64;
/// See-through points between two keys.
const GAP: usize = 2;

/// A keycap: its points in rows, four bytes each (red, green, blue, how solid).
pub type Cap<'a> = &'a [u8];

/// Where a keycap isn't see-through: left, top, width, height.
fn content(cap: Cap) -> (usize, usize, usize, usize) {
    let (mut x0, mut y0, mut x1, mut y1) = (SIZE, SIZE, 0, 0);
    for y in 0..SIZE {
        for x in 0..SIZE {
            if cap[4 * (y * SIZE + x) + 3] != 0 {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
            }
        }
    }
    if x1 == 0 { (0, 0, SIZE, SIZE) } else { (x0, y0, x1 - x0, y1 - y0) }
}

/// One key's picture, with four bytes a point as a movie has them: how solid, then red, green and blue times that.
pub fn whole(cap: Cap) -> Vec<u8> {
    let times = |v: u8, solid: u8| ((u32::from(v) * u32::from(solid) + 127) / 255) as u8;
    cap.chunks_exact(4).flat_map(|p| [p[3], times(p[0], p[3]), times(p[1], p[3]), times(p[2], p[3])]).collect()
}

/// The same with several keys in rows (two, or three when there are more than four), as large as they go.
pub fn draw(caps: &[Cap]) -> Vec<u8> {
    let mut out = alloc::vec![0u8; 4 * SIZE * SIZE];
    let across = if caps.len() > 4 { 3 } else { 2 };
    let cell = (SIZE - GAP * (across - 1)) / across;
    // Each key: its part of the keycap, its width and height here.
    let fit = |&cap: &Cap| {
        let part = content(cap);
        let (w, h, long) = (part.2, part.3, part.2.max(part.3).max(cell));
        ((w * cell * 2 + long) / (2 * long), (h * cell * 2 + long) / (2 * long), part)
    };
    let rows: Vec<Vec<_>> = caps.chunks(across).map(|row| row.iter().map(|c| (*c, fit(c))).collect()).collect();
    let tall = |row: &Vec<(Cap, (usize, usize, _))>| row.iter().map(|k| k.1.1).max().unwrap_or(0);
    let mut y = SIZE.saturating_sub(rows.iter().map(tall).sum::<usize>() + GAP * rows.len().saturating_sub(1)) / 2;
    for row in &rows {
        let mut x = SIZE.saturating_sub(row.iter().map(|k| k.1.0).sum::<usize>() + GAP * (row.len() - 1)) / 2;
        for &(cap, (w, h, part)) in row {
            shrink(cap, part, &mut out, (x, y + (tall(row) - h) / 2, w, h));
            x += w + GAP;
        }
        y += tall(row) + GAP;
    }
    out
}

/// Draws a part of a keycap into a smaller place: each point is the mean of those it covers.
fn shrink(cap: Cap, part: (usize, usize, usize, usize), out: &mut [u8], to: (usize, usize, usize, usize)) {
    // How much of the point `at` lies between a and b.
    let share = |at: usize, a: f32, b: f32| (b.min(at as f32 + 1.0) - a.max(at as f32)).max(0.0);
    for ty in 0..to.3 {
        for tx in 0..to.2 {
            let (fx, fy) = (part.2 as f32 / to.2 as f32, part.3 as f32 / to.3 as f32);
            let (x0, x1, y0, y1) = (tx as f32 * fx, (tx + 1) as f32 * fx, ty as f32 * fy, (ty + 1) as f32 * fy);
            let mut sum = [0.0f32; 4];
            for sy in y0 as usize..(y1 as usize + 1).min(part.3) {
                for sx in x0 as usize..(x1 as usize + 1).min(part.2) {
                    let at = 4 * ((part.1 + sy) * SIZE + part.0 + sx);
                    let solid = share(sx, x0, x1) * share(sy, y0, y1) * f32::from(cap[at + 3]) / 255.0;
                    sum[0] += solid * 255.0;
                    for c in 0..3 {
                        sum[c + 1] += solid * f32::from(cap[at + c]);
                    }
                }
            }
            let (x, y) = (to.0 + tx, to.1 + ty);
            if x < SIZE && y < SIZE {
                for (c, v) in sum.iter().enumerate() {
                    out[4 * (y * SIZE + x) + c] = (v / (fx * fy) + 0.5).min(255.0) as u8;
                }
            }
        }
    }
}

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?).into())
}

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

const BITMAP: usize = 36;
const NAMES: usize = 76;

/// The movie's parts: what each is, where it starts, where its content starts and ends. None: not such a movie.
fn parts(movie: &[u8]) -> Option<Vec<(usize, usize, usize, usize)>> {
    if !movie.starts_with(b"GFX") || u32_at(movie, 4)? != movie.len() {
        return None;
    }
    // The stage's size takes as many bits as its first five say; then the speed and the count of frames.
    let bits = usize::from(movie.get(8)? >> 3);
    let mut at = 8 + (5 + 4 * bits).div_ceil(8) + 4;
    let mut out = Vec::new();
    while at < movie.len() {
        let head = u16_at(movie, at)?;
        let (from, len) = if head & 0x3F == 0x3F { (at + 6, u32_at(movie, at + 2)?) } else { (at + 2, head & 0x3F) };
        let to = from.checked_add(len).filter(|&to| to <= movie.len())?;
        out.push((head >> 6, at, from, to));
        at = to;
    }
    Some(out)
}

/// The numbers of the bitmaps of the pictures' classes. The tool numbers a class' bitmap, shape and sprite one after
/// the other, and the names tell the sprite's.
fn bitmaps(movie: &[u8], parts: &[(usize, usize, usize, usize)], pictures: &[(u32, Vec<u8>)]) -> Option<Vec<usize>> {
    let &(_, _, from, to) = parts.iter().find(|p| p.0 == NAMES)?;
    let mut found = alloc::vec![None; pictures.len()];
    let mut at = from + 2;
    for _ in 0..u16_at(movie, from)? {
        let sprite = u16_at(movie, at)?;
        let end = at + 2 + movie.get(at + 2..to)?.iter().position(|&b| b == 0)?;
        let name = core::str::from_utf8(&movie[at + 2..end]).ok()?;
        let number = name.rsplit_once("Main_Button_").and_then(|(_, n)| n.parse::<u32>().ok());
        if let Some(i) = pictures.iter().position(|p| Some(p.0) == number) {
            found[i] = sprite.checked_sub(2);
        }
        at = end + 1;
    }
    found.into_iter().collect()
}

/// A bitmap part with this number and picture (zlib's plain form: nothing pressed together).
fn bitmap(number: usize, picture: &[u8]) -> Vec<u8> {
    let mut content = Vec::with_capacity(picture.len() + 32);
    content.extend((number as u16).to_le_bytes());
    content.push(5);
    content.extend((SIZE as u16).to_le_bytes());
    content.extend((SIZE as u16).to_le_bytes());
    let len = picture.len() as u16;
    content.extend([0x78, 0x01, 0x01]);
    content.extend(len.to_le_bytes());
    content.extend((!len).to_le_bytes());
    content.extend(picture);
    let (a, b) = picture.iter().fold((1u32, 0u32), |(a, b), &v| {
        let a = (a + u32::from(v)) % 65521;
        (a, (b + a) % 65521)
    });
    content.extend((b << 16 | a).to_be_bytes());
    let mut out = Vec::with_capacity(content.len() + 6);
    out.extend(((BITMAP << 6 | 0x3F) as u16).to_le_bytes());
    out.extend((content.len() as u32).to_le_bytes());
    out.extend(content);
    out
}

/// The library with these pictures ([`whole`], [`draw`]) for its classes `Main_Button_<number>`.
pub fn library(movie: &[u8], pictures: &[(u32, Vec<u8>)]) -> Option<Vec<u8>> {
    let parts = parts(movie)?;
    let numbers = bitmaps(movie, &parts, pictures)?;
    let mut out = Vec::with_capacity(movie.len() + pictures.len() * (4 * SIZE * SIZE + 32));
    out.extend(&movie[..parts.first()?.1]);
    for &(kind, start, from, to) in &parts {
        let at = if kind == BITMAP { numbers.iter().position(|&n| Some(n) == u16_at(movie, from)) } else { None };
        match at {
            Some(i) => out.extend(bitmap(numbers[i], &pictures[i].1)),
            None => out.extend(&movie[start..to]),
        }
    }
    let len = out.len() as u32;
    out[4..8].copy_from_slice(&len.to_le_bytes());
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheme;

    static LIBRARY: &[u8] = include_bytes!("../../../out/input_icons_truekeys.gfx");

    /// A keycap of one colour with a see-through edge of three points.
    fn cap(w: usize, h: usize, rgb: [u8; 3]) -> Vec<u8> {
        let mut out = alloc::vec![0; 4 * SIZE * SIZE];
        for y in (SIZE - h) / 2..(SIZE + h) / 2 {
            for x in (SIZE - w) / 2..(SIZE + w) / 2 {
                out[4 * (y * SIZE + x)..][..4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
        }
        out
    }

    #[test]
    fn keys_stand_in_rows_of_two() {
        let (red, blue) = (cap(58, 58, [200, 0, 0]), cap(58, 38, [0, 0, 200]));
        let at = |p: &[u8], x: usize, y: usize| <[u8; 4]>::try_from(&p[4 * (y * SIZE + x)..][..4]).unwrap();
        let two = draw(&[&red, &red]);
        assert_eq!([at(&two, 15, 32), at(&two, 48, 32)], [[255, 200, 0, 0]; 2]);
        assert_eq!([at(&two, 31, 32), at(&two, 32, 32), at(&two, 15, 15), at(&two, 15, 48)], [[0; 4]; 4]);
        let four = draw(&[&blue, &blue, &red, &red]);
        // 20 high, a gap of two, 31 high: 53, from 5 on.
        assert_eq!([at(&four, 0, 4), at(&four, 0, 25), at(&four, 0, 26), at(&four, 0, 58)], [[0; 4]; 4]);
        assert_eq!([at(&four, 0, 5), at(&four, 63, 24), at(&four, 0, 27), at(&four, 63, 57)], [[255, 0, 0, 200], [255, 0, 0, 200], [255, 200, 0, 0], [255, 200, 0, 0]]);
        // Three: the last one in the middle. Six: rows of three.
        let three = draw(&[&red, &red, &red]);
        assert_eq!([at(&three, 15, 50), at(&three, 32, 50)], [[0; 4], [255, 200, 0, 0]]);
        let six = draw(&[&red[..]; 6]);
        assert_eq!([at(&six, 10, 20), at(&six, 32, 20), at(&six, 54, 43)], [[255, 200, 0, 0]; 3]);
    }

    #[test]
    fn one_key_fills_its_picture() {
        let mut half = cap(58, 58, [200, 100, 0]);
        half[4 * (32 * SIZE + 32) + 3] = 51;
        let at = |p: &[u8], x: usize, y: usize| <[u8; 4]>::try_from(&p[4 * (y * SIZE + x)..][..4]).unwrap();
        let made = whole(&half);
        assert_eq!([at(&made, 2, 32), at(&made, 3, 32), at(&made, 32, 32)], [[0; 4], [255, 200, 100, 0], [51, 40, 20, 0]]);
    }

    #[test]
    fn the_library_gets_the_players_keys() {
        let (red, blue) = (cap(58, 58, [200, 0, 0]), cap(58, 38, [0, 0, 200]));
        let last = scheme::STICKS_BASE + scheme::sticks(&crate::config::Config::parse("").0).len() as u32 - 1;
        let made = library(LIBRARY, &[(last, draw(&[&red, &blue]))]).unwrap();
        let (old, new) = (parts(LIBRARY).unwrap(), parts(&made).unwrap());
        assert_eq!(old.len(), new.len());
        let changed: Vec<_> = old.iter().zip(&new).filter(|(a, b)| LIBRARY[a.1..a.3] != made[b.1..b.3]).collect();
        let [(_, new)] = changed[..] else { panic!("{} parts are others", changed.len()) };
        assert_eq!(new.0, BITMAP);
        // Its number, the kind of points, its size, then the points themselves.
        let content = &made[new.2..new.3];
        assert_eq!(content[2..7], [5, 64, 0, 64, 0]);
        assert_eq!(content[14..content.len() - 4], draw(&[&red, &blue]));
        // All of them and a keycap, and none.
        let mut all: Vec<_> = (scheme::STICKS_BASE..=last).map(|n| (n, draw(&[&red, &red]))).collect();
        all.push((crate::icons::KEYCAP_BASE, whole(&red)));
        assert!(library(LIBRARY, &all).is_some());
        assert_eq!(library(LIBRARY, &[]).unwrap(), LIBRARY);
        // A class the library hasn't, and something else than a movie.
        assert!(library(LIBRARY, &[(9000, draw(&[&red]))]).is_none());
        assert!(library(&LIBRARY[..5000], &all).is_none());
        assert!(library(b"", &all).is_none());
    }
}
