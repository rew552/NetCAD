//! Stamp the actual synchronous write. egui's copy_text runs later, after
//! update, so sampling a counter before it or on the next frame is racy.
use super::{Clipboard, Context};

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
}

#[cfg(not(any(windows, target_os = "macos")))]
impl Clipboard {
    pub(super) fn native_write(&self, ctx: &Context, text: &str) -> Option<u64> {
        ctx.copy_text(text.to_owned());
        None
    }

    pub(super) fn native_generation(&self) -> Option<u64> {
        None
    }
}
