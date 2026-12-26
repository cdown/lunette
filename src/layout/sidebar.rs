use std::rc::Rc;

use windows::Win32::UI::WindowsAndMessaging::{
    LBN_SELCHANGE, LBS_NOINTEGRALHEIGHT, LBS_NOTIFY, WINDOW_STYLE, WS_EX_CLIENTEDGE, WS_GROUP,
    WS_TABSTOP,
};

use super::{Container, LayoutContext, LayoutNode, Panel, Rect, Size, SizeHint};
use crate::control::{Class, Control, Entry, Notification};
use crate::controls;
use crate::state::{Message, WindowState};
use crate::sys::control::LIST_BOX;
use crate::sys::font::Font;
use crate::window::Ui;

/// A list of page names beside the selected page. Selecting a name switches pages automatically.
/// The window reserves space for the largest page.
#[derive(Clone)]
pub struct Sidebar {
    entry: Rc<Entry<PageList>>,
}

impl Sidebar {
    /// Return the sidebar layout. Supply one layout per name in the order passed to
    /// [`Ui::sidebar`]. Extra layouts are ignored and names without a layout have an empty page.
    pub fn with_pages<N: Into<LayoutNode>>(
        &self,
        pages: impl IntoIterator<Item = N>,
    ) -> LayoutNode {
        let pages = pages
            .into_iter()
            .zip(&self.entry.control.pages)
            .map(|(page, panel)| panel.wrap(page))
            .collect();
        LayoutNode::container(SidebarNode {
            list: self.entry.index,
            pages,
        })
    }

    /// Show the page at zero-based index `page` and hide the others. An out-of-range index leaves
    /// the selection unchanged.
    pub fn select_page(&self, page: usize) {
        if page >= self.entry.control.pages.len() {
            return;
        }
        if let Some(hwnd) = self.entry.hwnd() {
            LIST_BOX.select(hwnd, page);
        }
        self.entry.control.show_page(page);
    }
}

struct PageList {
    names: Vec<String>,
    pages: Vec<Panel>,
}

impl PageList {
    fn show_page(&self, page: usize) {
        for (index, panel) in self.pages.iter().enumerate() {
            panel.set_visible(index == page);
        }
    }
}

impl Control for PageList {
    fn class(&self) -> Class {
        Class {
            name: "LISTBOX",
            style: WINDOW_STYLE((LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32) | WS_GROUP | WS_TABSTOP,
            ex_style: WS_EX_CLIENTEDGE,
            notification: Notification::Command(LBN_SELCHANGE),
            ..Class::default()
        }
    }

    fn size_hint(&self, _: &Entry, font: &Font) -> SizeHint {
        SizeHint {
            size: Size {
                width: controls::max_item_width(&self.names, font) + font.px(24),
                height: controls::list_height(self.names.len() as i32, font),
            },
            stretch: false,
        }
    }

    fn on_notification(&self, entry: &Entry) -> Option<Message> {
        self.show_page(LIST_BOX.selected(entry.hwnd()?)?);
        None
    }

    fn item_labels(&self) -> Vec<String> {
        self.names.clone()
    }
}

struct SidebarNode {
    list: usize,
    pages: Vec<LayoutNode>,
}

impl SidebarNode {
    fn page_offset(&self, ctx: &LayoutContext) -> i32 {
        ctx.size_hints[self.list].size.width + ctx.spacing()
    }
}

impl Container for SidebarNode {
    fn width(&self, ctx: &LayoutContext) -> i32 {
        let widths = self.pages.iter().map(|page| page.width(ctx));
        self.page_offset(ctx) + widths.max().unwrap_or(0)
    }

    fn height(&self, ctx: &LayoutContext, width: i32) -> i32 {
        let content = width - self.page_offset(ctx);
        let list = ctx.size_hints[self.list].size.height;
        let pages = self.pages.iter().map(|page| page.cell_height(ctx, content));
        pages.fold(list, i32::max)
    }

    fn arrange(&self, rect: Rect, ctx: &LayoutContext, place: &mut dyn FnMut(usize, Rect)) {
        let list = Rect {
            width: ctx.size_hints[self.list].size.width,
            ..rect
        };
        place(self.list, list);
        let content = rect.inset_left(self.page_offset(ctx));
        for page in &self.pages {
            let height = page.cell_height(ctx, content.width);
            page.arrange_in_cell(Rect { height, ..content }, ctx, place);
        }
    }

    fn install(&mut self, window: &WindowState, order: &mut Vec<usize>) {
        order.push(self.list);
        for page in &mut self.pages {
            page.install(window, order);
        }
    }
}

impl<Msg: Clone + 'static> Ui<Msg> {
    /// Create a sidebar with the first page selected. Supply the page contents with
    /// [`Sidebar::with_pages`] in [`App::layout`](crate::App::layout).
    pub fn sidebar<L: AsRef<str>>(&self, names: impl IntoIterator<Item = L>) -> Sidebar {
        let names: Vec<String> = names
            .into_iter()
            .map(|name| name.as_ref().to_owned())
            .collect();
        let pages = names.iter().map(|_| self.panel()).collect();
        // The list box caption doubles as its accessible name.
        let entry = self.create_control("Pages", PageList { names, pages });
        if let Some(hwnd) = entry.hwnd() {
            LIST_BOX.replace_items(hwnd, &entry.control.names);
            LIST_BOX.select(hwnd, 0);
        }
        entry.control.show_page(0);
        Sidebar { entry }
    }
}
