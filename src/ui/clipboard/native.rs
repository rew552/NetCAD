//! Stamp the actual synchronous write. egui's copy_text runs later, after
//! update, so sampling a counter before it or on the next frame is racy.
use super::{Clipboard, Context, Snapshot};

#[cfg(any(windows, target_os = "macos"))]
fn read_html(size: usize, read: impl FnOnce() -> Option<Vec<u8>>) -> netcad::Result<Vec<u8>> {
    netcad::ensure!(
        size <= super::table::MAX_HTML,
        "書式データが 2 MiB を超えています。"
    );
    read().ok_or_else(|| netcad::Error::invalid("表の書式を読み取れませんでした。"))
}

#[cfg(target_os = "macos")]
use objc2_app_kit::NSPasteboard;

#[cfg(target_os = "macos")]
impl Clipboard {
    fn pasteboard(&self) -> objc2::rc::Retained<NSPasteboard> {
        #[cfg(feature = "ui-test")]
        if let Some(board) = &self.board {
            return board.clone();
        }
        NSPasteboard::generalPasteboard()
    }

    pub(super) fn native_write(&self, _: &Context, text: &str) -> Option<u64> {
        use objc2_foundation::{NSString, ns_string};
        let board = self.pasteboard();
        let text = NSString::from_str(text);
        let owner = board.clearContents();
        if !board.setString_forType(&text, ns_string!("public.utf8-plain-text"))
            || board.changeCount() != owner
        {
            return None;
        }
        owner.try_into().ok()
    }

    pub(super) fn native_generation(&self) -> Option<u64> {
        self.pasteboard().changeCount().try_into().ok()
    }

    pub(super) fn native_table(&self) -> Option<Snapshot> {
        use objc2_foundation::ns_string;
        let board = self.pasteboard();
        let generation = board.changeCount();
        let data = board.dataForType(ns_string!("public.html"))?;
        let text = board.stringForType(ns_string!("public.utf8-plain-text"))?;
        if text.len() > netcad::tsv::MAX_BYTES || board.changeCount() != generation {
            return None;
        }
        Some(Snapshot {
            text: text.to_string().replace("\r\n", "\n"),
            html: read_html(data.len(), || Some(data.to_vec())),
        })
    }
}

#[cfg(windows)]
impl Clipboard {
    pub(super) fn native_write(&self, _: &Context, text: &str) -> Option<u64> {
        let hwnd = self.window?.get() as clipboard_win::types::HWND;
        {
            let _clipboard = clipboard_win::Clipboard::new_attempts_for(hwnd, 10).ok()?;
            clipboard_win::raw::set_string(text).ok()?;
        }
        // Windows can add synthesized formats at close. Take the final
        // sequence only if our window still owns this write.
        self.native_generation()
    }

    pub(super) fn native_generation(&self) -> Option<u64> {
        let seq = clipboard_win::seq_num()?;
        let owner = clipboard_win::get_owner()?;
        (owner.as_ptr() as isize == self.window?.get() && clipboard_win::seq_num() == Some(seq))
            .then_some(u64::from(seq.get()))
    }

    pub(super) fn native_table(&self) -> Option<Snapshot> {
        use clipboard_win::{formats, raw};
        let format = raw::register_format("HTML Format")?.get();
        // Keep the clipboard open across both reads. get_html would discard
        // the stylesheet outside StartFragment, so read the raw CF_HTML here.
        let _clipboard = clipboard_win::Clipboard::new_attempts(10).ok()?;
        let size = raw::size(format)?.get();
        if raw::size(formats::CF_UNICODETEXT)?.get() > 2 * (netcad::tsv::MAX_BYTES + 1) {
            return None;
        }
        let mut text = Vec::new();
        raw::get_string(&mut text).ok()?;
        Some(Snapshot {
            text: String::from_utf8(text).ok()?.replace("\r\n", "\n"),
            html: read_html(size, || {
                let mut data = vec![0; size];
                (raw::get(format, &mut data).ok()? == size).then_some(data)
            }),
        })
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
impl Clipboard {
    pub(super) fn native_table(&self) -> Option<Snapshot> {
        None
    }

    pub(super) fn native_write(&self, ctx: &Context, text: &str) -> Option<u64> {
        ctx.copy_text(text.to_owned());
        None
    }

    pub(super) fn native_generation(&self) -> Option<u64> {
        None
    }
}
