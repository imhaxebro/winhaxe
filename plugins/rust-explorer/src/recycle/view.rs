//! rust-explorer --bin: Recycle Bin view modes (Details, Medium, Large, Extra large icons),
//! persistence, icon-grid metrics, and view picker menu.

use super::{paint::rc, thumbs, ui::invalidate_header, *};
use crate::{menu, put};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::{Controls::*, WindowsAndMessaging::*},
};
use winrust_common::t;

/// View modes available in the Recycle Bin window.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum BinView {
    #[default]
    Details,
    Medium,
    Large,
    ExtraLarge,
}

impl BinView {
    pub(super) const ORDER: [BinView; 4] = [Self::Details, Self::Medium, Self::Large, Self::ExtraLarge];

    pub(super) fn is_icons(self) -> bool { self != Self::Details }

    /// Logical thumbnail/icon square side in DIP (96 DPI).
    pub(super) fn logical_px(self) -> i32 {
        match self {
            Self::Details => 16,
            Self::Medium => 64,
            Self::Large => 112,
            Self::ExtraLarge => 192,
        }
    }

    /// Physical thumbnail/icon square side scaled for the current monitor DPI.
    pub(super) fn thumb_px(self) -> i32 { crate::ui::sc(self.logical_px()).max(16) }

    /// Steps through view modes on Ctrl+wheel (`delta_steps > 0` zooms in, `< 0` zooms out).
    pub(super) fn step(self, delta_steps: i32) -> Self {
        let cur = Self::ORDER.iter().position(|&v| v == self).unwrap_or(0) as i32;
        let next = (cur + delta_steps).clamp(0, Self::ORDER.len() as i32 - 1) as usize;
        Self::ORDER[next]
    }

    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Details => "details",
            Self::Medium => "medium",
            Self::Large => "large",
            Self::ExtraLarge => "extra_large",
        }
    }

    pub(super) fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "medium" => Self::Medium,
            "large" => Self::Large,
            "extra_large" | "extralarge" | "xl" => Self::ExtraLarge,
            _ => Self::Details,
        }
    }

    pub(super) fn menu_id(self) -> usize {
        match self {
            Self::ExtraLarge => BIN_VIEW_XL,
            Self::Large => BIN_VIEW_LARGE,
            Self::Medium => BIN_VIEW_MEDIUM,
            Self::Details => BIN_VIEW_DETAILS,
        }
    }

    pub(super) fn from_menu_id(id: usize) -> Option<Self> {
        match id {
            BIN_VIEW_XL => Some(Self::ExtraLarge),
            BIN_VIEW_LARGE => Some(Self::Large),
            BIN_VIEW_MEDIUM => Some(Self::Medium),
            BIN_VIEW_DETAILS => Some(Self::Details),
            _ => None,
        }
    }

    pub(super) fn glyph(self) -> &'static str {
        match self {
            Self::ExtraLarge => "\u{E91B}",
            Self::Large => "\u{E80A}",
            Self::Medium => "\u{E8A9}",
            Self::Details => "\u{EA37}",
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::ExtraLarge => t!("Огромные значки", "Extra large icons", ar: "أيقونات كبيرة جدًا", ja: "特大アイコン", pt: "Ícones extra grandes", zh: "超大图标", es: "Íconos muy grandes", de: "Extra große Symbole", fr: "Très grandes icônes", tr: "Çok büyük simgeler", tw: "超大圖示", ko: "아주 큰 아이콘", uk: "Величезні значки", pl: "Bardzo duże ikony"),
            Self::Large => t!("Крупные значки", "Large icons", ar: "أيقونات كبيرة", ja: "大きいアイコン", pt: "Ícones grandes", zh: "大图标", es: "Íconos grandes", de: "Große Symbole", fr: "Grandes icônes", tr: "Büyük simgeler", tw: "大圖示", ko: "큰 아이콘", uk: "Великі значки", pl: "Duże ikony"),
            Self::Medium => t!("Обычные значки", "Medium icons", ar: "أيقونات متوسطة", ja: "中アイコン", pt: "Ícones médios", zh: "中等图标", es: "Íconos medianos", de: "Mittelgroße Symbole", fr: "Icônes moyennes", tr: "Orta boy simgeler", tw: "中圖示", ko: "보통 아이콘", uk: "Звичайні значки", pl: "Średnie ikony"),
            Self::Details => t!("Таблица", "Details", ar: "التفاصيل", ja: "詳細", pt: "Detalhes", zh: "详细信息", es: "Detalles", de: "Details", fr: "Détails", tr: "Ayrıntılar", tw: "詳細資料", ko: "자세히", uk: "Таблиця", pl: "Szczegóły"),
        }
    }
}

/// Geometry of a single icon-grid tile at the active view size and font metrics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CellLayout {
    pub thumb_px: i32,
    pub card_w: i32,
    pub img_top_pad: i32,
    pub label_gap: i32,
    pub line_h: i32,
    pub bottom_pad: i32,
    pub card_h: i32,
    pub himl_w: i32,
    pub himl_h: i32,
    pub spacing_x: i32,
    pub spacing_y: i32,
}

pub(super) fn cell_layout(view: BinView, line_h: i32) -> CellLayout {
    let thumb_px = view.thumb_px();
    let line_h = line_h.max(crate::ui::sc(16));
    let card_w = (thumb_px + crate::ui::sc(32)).max(crate::ui::sc(104));
    let img_top_pad = crate::ui::sc(10);
    let label_gap = crate::ui::sc(6);
    let bottom_pad = crate::ui::sc(8);
    let card_h = img_top_pad + thumb_px + label_gap + line_h * 2 + bottom_pad;
    let gap_x = crate::ui::sc(10);
    let gap_y = crate::ui::sc(8);
    CellLayout {
        thumb_px,
        card_w,
        img_top_pad,
        label_gap,
        line_h,
        bottom_pad,
        card_h,
        // Match LVSIL_NORMAL width to the rounded tile card so LVIR_BOUNDS and hit-testing always cover the card.
        himl_w: card_w,
        himl_h: img_top_pad + thumb_px,
        spacing_x: card_w + gap_x,
        spacing_y: card_h + gap_y,
    }
}

thread_local! {
    static VIEW: Cell<BinView> = const { Cell::new(BinView::Details) };
    static BIN_HIML: Cell<isize> = const { Cell::new(0) };
    static LINE_H: Cell<i32> = const { Cell::new(18) };
    static WHEEL_REST: Cell<i32> = const { Cell::new(0) };
}

pub(super) fn current() -> BinView { VIEW.get() }
pub(super) fn line_height() -> i32 { LINE_H.get().max(crate::ui::sc(16)) }

pub(super) fn button_title() -> &'static str {
    t!("Просмотр", "View", ar: "عرض", ja: "表示", pt: "Exibir", zh: "查看", es: "Ver", de: "Ansicht", fr: "Affichage", tr: "Görünüm", tw: "檢視", ko: "보기", uk: "Перегляд", pl: "Widok")
}

fn pref_file() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|d| d.join(r"rust-explorer\bin-view.txt"))
}

pub(super) fn load_saved() -> BinView {
    pref_file()
        .and_then(|p| fs::read_to_string(p).ok())
        .map(|s| BinView::parse(&s))
        .unwrap_or_default()
}

pub(super) fn save_pref(v: BinView) {
    let Some(p) = pref_file() else { return };
    if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); }
    let _ = fs::write(p, v.as_str());
}

unsafe fn measure_line_h(list: HWND) -> i32 {
    let dc = GetDC(list);
    if dc.is_null() { return crate::ui::sc(18); }
    let font = SendMessageW(list, WM_GETFONT, 0, 0) as HGDIOBJ;
    let old = if !font.is_null() { SelectObject(dc, font) } else { ptr::null_mut() };
    let mut tm: TEXTMETRICW = std::mem::zeroed();
    let ok = GetTextMetricsW(dc, &mut tm) != 0;
    if !old.is_null() { SelectObject(dc, old); }
    ReleaseDC(list, dc);
    if ok { (tm.tmHeight + tm.tmExternalLeading).max(crate::ui::sc(16)) } else { crate::ui::sc(18) }
}

pub(super) unsafe fn destroy_imagelist() {
    let old = BIN_HIML.replace(0);
    if old != 0 { ImageList_Destroy(old as _); }
}

/// Applies `view` to the Recycle Bin ListView, updating image lists, icon spacing, and thumbnail cache size.
pub(super) unsafe fn set(h: HWND, view: BinView, persist: bool) {
    VIEW.set(view);
    WHEEL_REST.set(0);
    if persist { save_pref(view); }
    let list = LIST.get();
    if list.is_null() { return; }

    let line_h = measure_line_h(list);
    LINE_H.set(line_h);

    if view == BinView::Details {
        thumbs::clear();
        put(list, LVM_SETVIEW, LV_VIEW_DETAILS as usize, 0);
        put(list, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, 0);
        destroy_imagelist();
        crate::navigate::repitch_details(list);
        crate::ui::fit_columns(list);
    } else {
        let cl = cell_layout(view, line_h);
        thumbs::reset_if_px_changed(cl.thumb_px);
        // Clear details row-height state image list so icon tiles use our exact spacing.
        let old_state = put(list, LVM_SETIMAGELIST, LVSIL_STATE as usize, 0);
        if old_state != 0 { ImageList_Destroy(old_state as _); }
        let new_himl = ImageList_Create(cl.himl_w, cl.himl_h, ILC_COLOR32, 1, 1) as isize;
        put(list, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, new_himl);
        let old = BIN_HIML.replace(new_himl);
        if old != 0 && old != new_himl { ImageList_Destroy(old as _); }
        put(list, LVM_SETVIEW, LV_VIEW_ICON as usize, 0);
        let spacing = ((cl.spacing_y as isize) << 16) | (cl.spacing_x as isize & 0xFFFF);
        put(list, LVM_SETICONSPACING, 0, spacing);
        put(list, LVM_SETITEMCOUNT, super::paint::count(), LVSICF_NOSCROLL as isize);
        put(list, LVM_ARRANGE, LVA_DEFAULT as usize, 0);
    }
    InvalidateRect(list, ptr::null(), 1);
    invalidate_header(h);
}

/// Steps the active view on Ctrl+MouseWheel. Returns true when a view change occurred.
pub(super) unsafe fn on_ctrl_wheel(h: HWND, delta: i32) -> bool {
    let (steps, rest) = crate::navigate::wheel_steps(WHEEL_REST.get(), delta);
    WHEEL_REST.set(rest);
    if steps == 0 { return false; }
    let cur = current();
    let next = cur.step(steps);
    if next != cur {
        set(h, next, true);
        true
    } else {
        false
    }
}

/// Appends the four Recycle Bin view choices to popup menu `m`, ticking the active one.
pub(super) unsafe fn append_menu(m: HMENU) {
    let cur = current();
    for (v, shortcut) in [
        (BinView::ExtraLarge, "Ctrl+Shift+1"),
        (BinView::Large, "Ctrl+Shift+2"),
        (BinView::Medium, "Ctrl+Shift+3"),
        (BinView::Details, "Ctrl+Shift+6"),
    ] {
        menu::item(m, v.menu_id(), v.glyph(), &format!("{}\t{shortcut}", v.label()), v == cur);
    }
}

/// Shows the View dropdown anchored under the header View button (or at cursor when `anchor` is `None`).
pub(super) unsafe fn open_menu(h: HWND, anchor: Option<POINT>) {
    let m = CreatePopupMenu();
    append_menu(m);
    let id = menu::track_at(h, m, anchor);
    if let Some(v) = BinView::from_menu_id(id as usize) {
        set(h, v, true);
    }
}

/// Client-to-screen anchor directly beneath `r` for the header View button dropdown.
pub(super) unsafe fn menu_anchor(h: HWND, r: RECT) -> POINT {
    let mut pt = POINT { x: r.left, y: r.bottom + crate::ui::sc(4) };
    ClientToScreen(h, &mut pt);
    pt
}

/// Computes the rounded card rect and image/text rects for an icon tile whose `LVIR_ICON` is `icon_rc`.
pub(super) fn tile_rects(icon_rc: RECT, cl: CellLayout, text_h: i32) -> (RECT, RECT, RECT) {
    let left = icon_rc.left;
    let right = left + cl.card_w;
    let top = icon_rc.top;
    let img_x = left + (cl.card_w - cl.thumb_px) / 2;
    let img_y = top + cl.img_top_pad;
    let img = rc(img_x, img_y, img_x + cl.thumb_px, img_y + cl.thumb_px);
    let label_top = img.bottom + cl.label_gap;
    let max_text_h = cl.line_h * 2;
    let shown_h = text_h.clamp(cl.line_h, max_text_h);
    let label = rc(left + crate::ui::sc(6), label_top, right - crate::ui::sc(6), label_top + max_text_h);
    let card = rc(left, top, right, (label_top + shown_h + cl.bottom_pad).min(top + cl.card_h));
    (card, img, label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bin_view_round_trips_and_steps_cleanly() {
        for v in BinView::ORDER {
            assert_eq!(BinView::parse(v.as_str()), v);
            assert_eq!(BinView::from_menu_id(v.menu_id()), Some(v));
        }
        assert_eq!(BinView::parse("unknown"), BinView::Details);
        assert_eq!(BinView::Details.step(-2), BinView::Details);
        assert_eq!(BinView::Details.step(1), BinView::Medium);
        assert_eq!(BinView::Medium.step(1), BinView::Large);
        assert_eq!(BinView::Large.step(1), BinView::ExtraLarge);
        assert_eq!(BinView::ExtraLarge.step(3), BinView::ExtraLarge);
        assert_eq!(BinView::ExtraLarge.step(-2), BinView::Medium);
    }

    #[test]
    fn tile_metrics_grow_monotonically_and_fit_inside_spacing() {
        let layouts: Vec<CellLayout> = [BinView::Medium, BinView::Large, BinView::ExtraLarge]
            .into_iter()
            .map(|v| cell_layout(v, 18))
            .collect();
        for w in layouts.windows(2) {
            assert!(w[0].thumb_px < w[1].thumb_px);
            assert!(w[0].card_w < w[1].card_w);
            assert!(w[0].card_h < w[1].card_h);
        }
        for cl in layouts {
            assert!(cl.card_w < cl.spacing_x);
            assert!(cl.card_h < cl.spacing_y);
            assert_eq!(cl.himl_w, cl.card_w);
            let icon_rc = rc(10, 20, 10 + cl.himl_w, 20 + cl.himl_h);
            let (card, img, label) = tile_rects(icon_rc, cl, cl.line_h);
            assert!(img.left >= card.left && img.right <= card.right);
            assert!(img.bottom <= label.top);
            assert!(card.bottom - card.top <= cl.card_h);
        }
    }

    #[test]
    fn switching_bin_views_updates_real_listview_metrics_and_cleans_imagelist() {
        unsafe {
            InitCommonControlsEx(&INITCOMMONCONTROLSEX {
                dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_LISTVIEW_CLASSES,
            });
            let inst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(ptr::null());
            let host = CreateWindowExW(0, w("STATIC").as_ptr(), ptr::null(), WS_POPUP, 0, 0, 900, 600, ptr::null_mut(), ptr::null_mut(), inst, ptr::null());
            let lv = CreateWindowExW(
                0,
                w("SysListView32").as_ptr(),
                ptr::null(),
                WS_CHILD | LVS_REPORT | LVS_SHOWSELALWAYS | LVS_SHAREIMAGELISTS | LVS_OWNERDATA | LVS_AUTOARRANGE,
                0, 0, 860, 440,
                host, ptr::null_mut(), inst, ptr::null(),
            );
            assert!(!lv.is_null());
            let prev_list = LIST.replace(lv);
            let prev_view = VIEW.get();

            set(host, BinView::Medium, false);
            assert_eq!(put(lv, LVM_GETVIEW, 0, 0) as u32, LV_VIEW_ICON);
            let med_himl = put(lv, LVM_GETIMAGELIST, LVSIL_NORMAL as usize, 0);
            assert_ne!(med_himl, 0);
            let (mut mw, mut mh) = (0, 0);
            assert_ne!(ImageList_GetIconSize(med_himl as _, &mut mw, &mut mh), 0);

            set(host, BinView::ExtraLarge, false);
            assert_eq!(put(lv, LVM_GETVIEW, 0, 0) as u32, LV_VIEW_ICON);
            let xl_himl = put(lv, LVM_GETIMAGELIST, LVSIL_NORMAL as usize, 0);
            assert_ne!(xl_himl, 0);
            assert_ne!(xl_himl, med_himl);
            let (mut xw, mut xh) = (0, 0);
            assert_ne!(ImageList_GetIconSize(xl_himl as _, &mut xw, &mut xh), 0);
            assert!(xw > mw && xh > mh);

            set(host, BinView::Details, false);
            assert_eq!(put(lv, LVM_GETVIEW, 0, 0) as u32, LV_VIEW_DETAILS);
            assert_eq!(put(lv, LVM_GETIMAGELIST, LVSIL_NORMAL as usize, 0), 0);

            destroy_imagelist();
            thumbs::clear();
            VIEW.set(prev_view);
            LIST.set(prev_list);
            DestroyWindow(lv);
            DestroyWindow(host);
        }
    }
}
