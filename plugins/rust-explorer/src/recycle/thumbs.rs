//! rust-explorer --bin: asynchronous thumbnails (from `$R*` data files via `IShellItemImageFactory`)
//! and high-DPI shell icon extraction (`SHIL_EXTRALARGE` / `SHIL_JUMBO`) for Recycle Bin icon views.

use super::*;
use crate::desk_icons::PX_PARGB;
use crate::put;
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicU64, Ordering::Relaxed},
    mpsc::{channel, Sender},
    Arc, Mutex, OnceLock,
};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::SIZE,
        System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED},
        UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_RESIZETOFIT, SIIGBF_THUMBNAILONLY},
    },
};
use windows_sys::Win32::{
    Graphics::{
        Gdi::*,
        GdiPlus::{GdipCreateBitmapFromScan0, GdipDisposeImage, GpBitmap, GpImage},
    },
    UI::{Controls::*, WindowsAndMessaging::{GetClientRect, PostMessageW}},
};

pub(super) const WM_BIN_THUMB: u32 = WM_APP + 53; // worker -> UI: wp = thumb_gen, lp = Box<Done>

const WORKERS: usize = 2;

static ACTIVE_GEN: AtomicU64 = AtomicU64::new(1);

struct CachedBmp {
    px: i32,
    gp: *mut GpBitmap,
    _buf: Box<[u32]>,
}

impl Drop for CachedBmp {
    fn drop(&mut self) {
        if !self.gp.is_null() {
            unsafe { GdipDisposeImage(self.gp as *mut GpImage); }
        }
    }
}

enum FileEntry {
    Loading { px: i32 },
    Ready(CachedBmp),
    UseIcon { px: i32 },
}

enum IconEntry {
    Loading,
    Ready(CachedBmp),
    Failed,
}

struct Job {
    era: u64,
    px: i32,
    data: Option<PathBuf>, // None => pure system icon extraction
    dir: bool,
    sys_icon: i32,
    hwnd: isize,
}

pub(super) struct Done {
    px: i32,
    data: Option<PathBuf>,
    sys_icon: i32,
    thumb: Option<Box<[u32]>>,
    icon_pixels: Option<Box<[u32]>>,
}

thread_local! {
    static CACHE_PX: Cell<i32> = const { Cell::new(0) };
    static FILE_CACHE: RefCell<HashMap<PathBuf, FileEntry>> = RefCell::new(HashMap::new());
    static ICON_CACHE: RefCell<HashMap<(i32, i32), IconEntry>> = RefCell::new(HashMap::new());
}

/// Drops every cached thumbnail & icon bitmap and invalidates all in-flight worker jobs.
pub(super) fn clear() {
    ACTIVE_GEN.fetch_add(1, Relaxed);
    FILE_CACHE.with_borrow_mut(HashMap::clear);
    ICON_CACHE.with_borrow_mut(HashMap::clear);
}

/// Clears cached bitmaps when the target thumbnail pixel size changed.
pub(super) fn reset_if_px_changed(px: i32) {
    if CACHE_PX.replace(px) != px {
        clear();
    }
}

fn loader() -> &'static Sender<Job> {
    static TX: OnceLock<Sender<Job>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..WORKERS {
            let rx = rx.clone();
            let _ = std::thread::Builder::new().name("rx-bin-thumbs".into()).spawn(move || unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                loop {
                    let next = rx.lock().map(|r| r.recv());
                    let Ok(Ok(job)) = next else { break };
                    if ACTIVE_GEN.load(Relaxed) != job.era { continue; }
                    let thumb = job.data.as_ref().and_then(|p| shell_thumbnail(p, job.dir, job.px));
                    if ACTIVE_GEN.load(Relaxed) != job.era { continue; }
                    let icon_pixels = if thumb.is_none() && job.sys_icon >= 0 {
                        crate::desk_icons::icon_pixels(job.sys_icon, job.px)
                    } else {
                        None
                    };
                    if ACTIVE_GEN.load(Relaxed) != job.era { continue; }
                    let payload = Box::into_raw(Box::new(Done {
                        px: job.px,
                        data: job.data,
                        sys_icon: job.sys_icon,
                        thumb,
                        icon_pixels,
                    }));
                    if PostMessageW(job.hwnd as HWND, WM_BIN_THUMB, job.era as usize, payload as isize) == 0 {
                        drop(Box::from_raw(payload));
                    }
                }
            });
        }
        tx
    })
}

fn make_gp(px: i32, mut buf: Box<[u32]>) -> Option<CachedBmp> {
    if px <= 0 || buf.len() < (px as usize).saturating_mul(px as usize) { return None; }
    let mut gp: *mut GpBitmap = ptr::null_mut();
    let ok = unsafe {
        GdipCreateBitmapFromScan0(px, px, px * 4, PX_PARGB, buf.as_mut_ptr() as *mut u8, &mut gp)
    };
    if ok == 0 && !gp.is_null() {
        Some(CachedBmp { px, gp, _buf: buf })
    } else {
        None
    }
}

fn cached_icon(sys_icon: i32, px: i32) -> *mut GpBitmap {
    if sys_icon < 0 { return ptr::null_mut(); }
    ICON_CACHE.with_borrow(|m| match m.get(&(sys_icon, px)) {
        Some(IconEntry::Ready(b)) => b.gp,
        _ => ptr::null_mut(),
    })
}

fn ensure_icon(hwnd: HWND, sys_icon: i32, px: i32) {
    if hwnd.is_null() || sys_icon < 0 || px <= 0 { return; }
    let need = ICON_CACHE.with_borrow_mut(|m| {
        if m.contains_key(&(sys_icon, px)) { return false; }
        m.insert((sys_icon, px), IconEntry::Loading);
        true
    });
    if need {
        let _ = loader().send(Job {
            era: ACTIVE_GEN.load(Relaxed),
            px,
            data: None,
            dir: false,
            sys_icon,
            hwnd: hwnd as isize,
        });
    }
}

/// Returns the cached `GpBitmap` for `data` (real thumbnail or crisp scaled system icon) at `px`.
/// Queues background extraction if not yet cached, and returns a cached system icon immediately if available.
pub(super) fn get_or_request(hwnd: HWND, data: &Path, dir: bool, sys_icon: i32, px: i32) -> *mut GpBitmap {
    if px <= 0 { return ptr::null_mut(); }
    if crate::icons_only::on() {
        let gp = cached_icon(sys_icon, px);
        if gp.is_null() { ensure_icon(hwnd, sys_icon, px); }
        return gp;
    }

    let state = FILE_CACHE.with_borrow_mut(|m| match m.get(data) {
        Some(FileEntry::Ready(b)) if b.px == px => (b.gp, false, false),
        Some(FileEntry::Loading { px: p }) if *p == px => (ptr::null_mut(), false, false),
        Some(FileEntry::UseIcon { px: p }) if *p == px => (ptr::null_mut(), false, true),
        _ => {
            m.insert(data.to_path_buf(), FileEntry::Loading { px });
            (ptr::null_mut(), true, false)
        }
    });

    if !state.0.is_null() { return state.0; }
    if state.1 && !hwnd.is_null() {
        let _ = loader().send(Job {
            era: ACTIVE_GEN.load(Relaxed),
            px,
            data: Some(data.to_path_buf()),
            dir,
            sys_icon,
            hwnd: hwnd as isize,
        });
    }
    let fallback = cached_icon(sys_icon, px);
    if fallback.is_null() && state.2 {
        ensure_icon(hwnd, sys_icon, px);
    }
    fallback
}

/// Applies a background thumbnail/icon result on the UI thread and repaints affected visible items.
pub(super) unsafe fn on_done(era: u64, done: Done) {
    if era != ACTIVE_GEN.load(Relaxed) || done.px != CACHE_PX.get() { return; }
    let Done { px, data, sys_icon, thumb, icon_pixels } = done;
    let mut repaint_data: Option<PathBuf> = None;
    let mut repaint_icon: Option<i32> = None;

    if let Some(buf) = icon_pixels {
        let inserted = ICON_CACHE.with_borrow_mut(|m| {
            if let Some(bmp) = make_gp(px, buf) {
                m.insert((sys_icon, px), IconEntry::Ready(bmp));
                true
            } else {
                m.insert((sys_icon, px), IconEntry::Failed);
                false
            }
        });
        if inserted { repaint_icon = Some(sys_icon); }
    } else if data.is_none() && sys_icon >= 0 {
        ICON_CACHE.with_borrow_mut(|m| { m.insert((sys_icon, px), IconEntry::Failed); });
    }

    if let Some(path) = data {
        if let Some(buf) = thumb {
            let inserted = FILE_CACHE.with_borrow_mut(|m| {
                if let Some(bmp) = make_gp(px, buf) {
                    m.insert(path.clone(), FileEntry::Ready(bmp));
                    true
                } else {
                    m.insert(path.clone(), FileEntry::UseIcon { px });
                    false
                }
            });
            if inserted { repaint_data = Some(path); }
        } else {
            FILE_CACHE.with_borrow_mut(|m| { m.insert(path.clone(), FileEntry::UseIcon { px }); });
            if repaint_icon.is_none() { repaint_data = Some(path); }
        }
    }

    let list = LIST.get();
    if list.is_null() { return; }
    if repaint_data.is_none() && repaint_icon.is_none() { return; }

    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    let pad = crate::ui::sc(6);
    ITEMS.with_borrow(|items| {
        for (i, it) in items.iter().enumerate() {
            let hit = repaint_data.as_ref().is_some_and(|p| p == &it.data)
                || repaint_icon.is_some_and(|s| s == it.icon);
            if !hit { continue; }
            let mut r = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
            if put(list, LVM_GETITEMRECT, i, &mut r as *mut _ as isize) != 0
                && r.bottom >= cr.top && r.top <= cr.bottom && r.right >= cr.left && r.left <= cr.right
            {
                let d = RECT {
                    left: (r.left - pad).max(0),
                    top: (r.top - pad).max(0),
                    right: (r.right + pad).min(cr.right),
                    bottom: (r.bottom + pad).min(cr.bottom),
                };
                InvalidateRect(list, &d, 0);
            }
        }
    });
}

/// Extracts a shell thumbnail for `path` (the `$R*` data file on disk) centered on a `px × px` transparent canvas.
unsafe fn shell_thumbnail(path: &Path, is_dir: bool, px: i32) -> Option<Box<[u32]>> {
    let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
    if !is_dir && matches!(ext.as_str(), "lnk" | "url") { return None; }
    let norm = path.to_string_lossy().replace('/', "\\");
    let item = SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(PCWSTR(w(&norm).as_ptr()), None).ok()?;
    let flags = if is_dir { SIIGBF_RESIZETOFIT } else { SIIGBF_RESIZETOFIT | SIIGBF_THUMBNAILONLY };
    let bmp = item.GetImage(SIZE { cx: px, cy: px }, flags).ok()?;
    let out = pad_pixels(bmp.0, px);
    DeleteObject(bmp.0 as HGDIOBJ);
    out
}

/// Centers `src` on a transparent `px × px` top-down 32-bit canvas and returns premultiplied ARGB pixels.
unsafe fn pad_pixels(src: *mut core::ffi::c_void, px: i32) -> Option<Box<[u32]>> {
    let mut bm: BITMAP = std::mem::zeroed();
    if GetObjectW(src as HGDIOBJ, size_of::<BITMAP>() as i32, &mut bm as *mut _ as _) == 0 { return None; }
    let (bw, bh) = (bm.bmWidth, bm.bmHeight.abs());
    if bw <= 0 || bh <= 0 || bw > 8192 || bh > 8192 { return None; }
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: px,
        biHeight: -px,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..std::mem::zeroed()
    };
    let mut bits: *mut core::ffi::c_void = ptr::null_mut();
    let dst = CreateDIBSection(ptr::null_mut(), &bi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
    if dst.is_null() || bits.is_null() { return None; }
    let (dc, sdc) = (CreateCompatibleDC(ptr::null_mut()), CreateCompatibleDC(ptr::null_mut()));
    if dc.is_null() || sdc.is_null() {
        if !dc.is_null() { DeleteDC(dc); }
        if !sdc.is_null() { DeleteDC(sdc); }
        DeleteObject(dst);
        return None;
    }
    let (ox, oy) = ((px - bw) / 2, (px - bh) / 2);
    let (o1, o2) = (SelectObject(dc, dst), SelectObject(sdc, src as HGDIOBJ));
    let ok = BitBlt(dc, ox, oy, bw, bh, sdc, 0, 0, SRCCOPY) != 0;
    SelectObject(dc, o1);
    SelectObject(sdc, o2);
    DeleteDC(dc);
    DeleteDC(sdc);
    let buf = if ok {
        Some(std::slice::from_raw_parts(bits as *const u32, (px * px) as usize).to_vec().into_boxed_slice())
    } else {
        None
    };
    DeleteObject(dst);
    let mut buf = buf?;
    if !buf.iter().any(|p| p >> 24 != 0) {
        for y in oy.max(0)..(oy + bh).min(px) {
            for x in ox.max(0)..(ox + bw).min(px) {
                buf[(y * px + x) as usize] |= 0xFF00_0000;
            }
        }
    } else {
        for pixel in &mut buf { *pixel = pargb(*pixel); }
    }
    Some(buf)
}

fn pargb(pixel: u32) -> u32 {
    let [a, r, g, b] = pixel.to_be_bytes();
    if a == 0 { return 0; }
    if r <= a && g <= a && b <= a { return pixel; }
    let scale = |c: u8| ((c as u16 * a as u16 + 127) / 255) as u8;
    u32::from_be_bytes([a, scale(r), scale(g), scale(b)])
}
