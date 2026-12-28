//! macOS 27 hides the pictures of menu items in an app built with its SDK, unless each item asks
//! for its own to be shown (technical design 24). Tauri does not give out the Mac menu, so this
//! waits for a menu to open and asks then.

use std::ptr::{self, NonNull};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{msg_send, sel};
use objc2_foundation::NSString;

/// `NSMenuItemImageVisibilityVisible`, new in macOS 27.
const VISIBLE: isize = 1;

/// Called once, at the start.
pub fn show_menu_icons() {
    let Some(class) = AnyClass::get(c"NSNotificationCenter") else {
        return;
    };
    let opened = RcBlock::new(|note: NonNull<AnyObject>| {
        // SAFETY: AppKit posts this on the main thread with the NSMenu as its object, and the
        // selectors are NSNotification's and NSMenu's, with their argument and return types.
        unsafe {
            let menu: *mut AnyObject = msg_send![note.as_ref(), object];
            if let Some(menu) = menu.as_ref() {
                ask_for_pictures(menu);
            }
        }
    });
    let name = NSString::from_str("NSMenuDidBeginTrackingNotification");
    // SAFETY: NSNotificationCenter's own selectors. No object and no queue are allowed, and the
    // block takes the one argument the center gives it.
    unsafe {
        let center: *mut AnyObject = msg_send![class, defaultCenter];
        let Some(center) = center.as_ref() else {
            return;
        };
        let observer: Option<Retained<AnyObject>> = msg_send![
            center,
            addObserverForName: &*name,
            object: ptr::null::<AnyObject>(),
            queue: ptr::null::<AnyObject>(),
            usingBlock: &*opened
        ];
        // It watches for as long as the app runs.
        std::mem::forget(observer);
    }
}

/// # Safety
/// `menu` is an `NSMenu`, and this is the main thread.
unsafe fn ask_for_pictures(menu: &AnyObject) {
    // SAFETY: the caller's promise. The last selector is sent only to an item that has it,
    // so an older macOS, which shows the pictures anyway, is left alone.
    unsafe {
        let count: isize = msg_send![menu, numberOfItems];
        for index in 0..count {
            let item: *mut AnyObject = msg_send![menu, itemAtIndex: index];
            let Some(item) = item.as_ref() else {
                continue;
            };
            let has: bool = msg_send![item, respondsToSelector: sel!(setPreferredImageVisibility:)];
            if has {
                let _: () = msg_send![item, setPreferredImageVisibility: VISIBLE];
            }
        }
    }
}
