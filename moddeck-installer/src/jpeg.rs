//! JPEG decoding through GDI+, which is part of every Windows installation.
use std::ffi::c_void;
use std::ptr::null_mut;

#[repr(C)]
struct StartupInput {
    version: u32,
    callback: *mut c_void,
    no_thread: i32,
    no_codecs: i32,
}

#[repr(C)]
struct BitmapData {
    w: u32,
    h: u32,
    stride: i32,
    format: i32,
    scan: *mut c_void,
    reserved: usize,
}

const RGB32: i32 = 0x22009;
/// ImageLockModeRead | ImageLockModeUserInputBuf: GDI+ writes straight into our buffer.
const READ_INTO: u32 = 1 | 4;

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const StartupInput, output: *mut c_void) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipCreateBitmapFromStream(stream: *mut c_void, bitmap: *mut *mut c_void) -> i32;
    fn GdipGetImageWidth(image: *mut c_void, w: *mut u32) -> i32;
    fn GdipGetImageHeight(image: *mut c_void, h: *mut u32) -> i32;
    fn GdipBitmapLockBits(bitmap: *mut c_void, rect: *const [i32; 4], flags: u32, format: i32, data: *mut BitmapData) -> i32;
    fn GdipBitmapUnlockBits(bitmap: *mut c_void, data: *mut BitmapData) -> i32;
    fn GdipDisposeImage(image: *mut c_void) -> i32;
}
#[link(name = "shlwapi")]
extern "system" {
    fn SHCreateMemStream(data: *const u8, len: u32) -> *mut c_void;
}

pub struct Session(usize);

/// Keep the returned value alive for as long as images are decoded.
pub fn start() -> Session {
    let mut token = 0;
    let input = StartupInput { version: 1, callback: null_mut(), no_thread: 0, no_codecs: 0 };
    unsafe { GdiplusStartup(&mut token, &input, null_mut()) };
    Session(token)
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe { GdiplusShutdown(self.0) }
    }
}

/// Decodes into `out`, whose rows are `stride` pixels apart. False if the size is not `size`.
pub fn decode(bytes: &[u8], out: &mut [u32], stride: usize, (w, h): (usize, usize)) -> bool {
    if w == 0 || h == 0 || out.len() < (h - 1) * stride + w {
        return false;
    }
    unsafe {
        let stream = SHCreateMemStream(bytes.as_ptr(), bytes.len() as u32);
        if stream.is_null() {
            return false;
        }
        let mut image = null_mut();
        let mut done = false;
        if GdipCreateBitmapFromStream(stream, &mut image) == 0 {
            let (mut iw, mut ih) = (0, 0);
            GdipGetImageWidth(image, &mut iw);
            GdipGetImageHeight(image, &mut ih);
            if (iw as usize, ih as usize) == (w, h) {
                let mut data = BitmapData {
                    w: iw,
                    h: ih,
                    stride: stride as i32 * 4,
                    format: RGB32,
                    scan: out.as_mut_ptr().cast(),
                    reserved: 0,
                };
                done = GdipBitmapLockBits(image, &[0, 0, w as i32, h as i32], READ_INTO, RGB32, &mut data) == 0;
                if done {
                    GdipBitmapUnlockBits(image, &mut data);
                }
            }
            GdipDisposeImage(image);
        }
        let vtable = *(stream as *const *const extern "system" fn(*mut c_void) -> u32);
        (*vtable.add(2))(stream); // IUnknown::Release
        if done {
            for row in out.chunks_mut(stride).take(h) {
                row[..w].iter_mut().for_each(|p| *p |= 0xff000000);
            }
        }
        done
    }
}
