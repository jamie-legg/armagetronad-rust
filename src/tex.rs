//! The original pictures, decoded by Windows itself (GDI+), so there is no decoder in here.
use crate::win::{wide, GetProcAddress, H};
#[link(name = "kernel32")] extern "system" { fn LoadLibraryW(n: *const u16) -> H; }
#[repr(C)] struct Data { w: u32, h: u32, stride: i32, format: i32, px: *const u8, res: usize }
macro_rules! f { ($m:expr, $n:literal, ($($t:ty),* $(,)?)) => { std::mem::transmute::<H, unsafe extern "system" fn($($t),*) -> isize>({ let p = GetProcAddress($m, concat!($n, "\0").as_ptr()); if p.is_null() { return None } p }) } }

pub type Picture = (i32, i32, Vec<u8>);
/// Width, height and BGRA pixels, top row first.
pub fn decode(b: &[u8]) -> Option<Picture> {
    unsafe {
        let g = LoadLibraryW(wide("gdiplus.dll").as_ptr());
        let s = LoadLibraryW(wide("shlwapi.dll").as_ptr());
        if g.is_null() || s.is_null() { return None }
        let mut token = 0usize;
        let input = [1usize, 0, 0];
        f!(g, "GdiplusStartup", (*mut usize, *const usize, usize))(&mut token, input.as_ptr(), 0);
        let stream = f!(s, "SHCreateMemStream", (*const u8, u32))(b.as_ptr(), b.len() as u32);
        let mut img = 0isize;
        if f!(g, "GdipCreateBitmapFromStream", (isize, *mut isize))(stream, &mut img) as i32 != 0 { return None }
        let mut d = Data { w: 0, h: 0, stride: 0, format: 0, px: std::ptr::null(), res: 0 };
        if f!(g, "GdipBitmapLockBits", (isize, usize, u32, i32, *mut Data))(img, 0, 1, 0x26200A, &mut d) as i32 != 0 { return None }
        let mut v = Vec::with_capacity((d.w * d.h * 4) as usize);
        for y in 0..d.h as isize { v.extend_from_slice(std::slice::from_raw_parts(d.px.offset(y * d.stride as isize), d.w as usize * 4)) }
        let (w, h) = (d.w as i32, d.h as i32);
        f!(g, "GdipBitmapUnlockBits", (isize, *mut Data))(img, &mut d);
        f!(g, "GdipDisposeImage", (isize,))(img);
        Some((w, h, v))
    }
}
