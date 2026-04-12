//! Platform-native window creation for hosting wry webviews.
//!
//! Creates a bare native window (no event loop, no application delegate) that
//! participates in whatever event loop is already running. On macOS this is an
//! `NSWindow` created via the `cocoa` crate; on other platforms, a stub that
//! returns an error directing users to Session 13.
//!
//! The returned [`NativeWindow`] implements [`HasWindowHandle`] and
//! [`HasDisplayHandle`] from `raw-window-handle 0.6`, which is all that
//! `wry::WebViewBuilder::build()` requires.

use crate::WindowError;

// ---------------------------------------------------------------------------
// macOS implementation
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::c_void;
    use std::ptr::NonNull;

    use cocoa::appkit::{NSBackingStoreType, NSWindow, NSWindowStyleMask};
    use cocoa::base::{NO, id, nil};
    use cocoa::foundation::{NSPoint, NSRect, NSSize, NSString};
    use objc::{msg_send, sel, sel_impl};
    use raw_window_handle::{
        AppKitDisplayHandle, AppKitWindowHandle, DisplayHandle, HandleError, HasDisplayHandle,
        HasWindowHandle, RawDisplayHandle, RawWindowHandle, WindowHandle,
    };

    use crate::WindowError;

    /// A native macOS window that owns an `NSWindow` and implements the
    /// `raw-window-handle` traits for wry webview attachment.
    ///
    /// Dropping this struct closes and releases the underlying `NSWindow`.
    /// The window participates in the host application's event loop (e.g.,
    /// Iced's winit loop) — it does not create its own.
    pub struct NativeWindow {
        /// Retained `NSWindow` — released on drop.
        ns_window: id,
        /// The window's `contentView`, used for the raw window handle.
        ns_view: id,
    }

    impl NativeWindow {
        /// Create a native macOS `NSWindow` with the given title, dimensions,
        /// and optional position.
        ///
        /// The window is titled, closable, resizable, and miniaturizable. It is
        /// shown immediately via `makeKeyAndOrderFront`. No `NSApplication` or
        /// event loop is created — one must already be running (Iced provides this).
        ///
        /// When both `x` and `y` are `Some`, the window is placed at those
        /// screen coordinates (Cocoa bottom-left origin) via `setFrameOrigin`.
        /// When either is `None`, the window is centered on screen.
        ///
        /// All Cocoa FFI is contained within this function.
        ///
        /// # Errors
        ///
        /// Returns [`WindowError::WebviewCreation`] if window or view creation
        /// fails (nil pointer from Cocoa).
        pub fn new(
            title: &str,
            width: u32,
            height: u32,
            x: Option<i32>,
            y: Option<i32>,
        ) -> Result<Self, WindowError> {
            // SAFETY: All Cocoa FFI calls are unsafe because they cross the
            // Objective-C runtime boundary. Each call is individually justified:
            // - NSWindow::alloc/init: standard Cocoa allocation pattern
            // - setTitle_: sets a copied NSString property
            // - center/makeKeyAndOrderFront_: standard window display methods
            // - contentView: returns the window's content view (retained by window)
            // Nil checks guard against allocation failures.
            unsafe {
                let style = NSWindowStyleMask::NSTitledWindowMask
                    | NSWindowStyleMask::NSClosableWindowMask
                    | NSWindowStyleMask::NSResizableWindowMask
                    | NSWindowStyleMask::NSMiniaturizableWindowMask;

                let content_rect = NSRect::new(
                    NSPoint::new(0.0, 0.0),
                    NSSize::new(f64::from(width), f64::from(height)),
                );

                let ns_window = NSWindow::alloc(nil).initWithContentRect_styleMask_backing_defer_(
                    content_rect,
                    style,
                    NSBackingStoreType::NSBackingStoreBuffered,
                    NO,
                );

                if ns_window.is_null() {
                    return Err(WindowError::WebviewCreation(
                        "NSWindow allocation returned nil".into(),
                    ));
                }

                let ns_title = NSString::alloc(nil).init_str(title);
                ns_window.setTitle_(ns_title);

                // Position the window: explicit coordinates or OS default (center).
                match (x, y) {
                    (Some(px), Some(py)) => {
                        let origin = NSPoint::new(f64::from(px), f64::from(py));
                        ns_window.setFrameOrigin_(origin);
                    }
                    _ => {
                        ns_window.center();
                    }
                }

                ns_window.makeKeyAndOrderFront_(nil);

                let ns_view: id = ns_window.contentView();
                if ns_view.is_null() {
                    // Window created but has no content view — should not happen
                    // with standard NSWindow, but guard defensively.
                    let _: () = objc::msg_send![ns_window, close];
                    return Err(WindowError::WebviewCreation(
                        "NSWindow contentView returned nil".into(),
                    ));
                }

                Ok(Self { ns_window, ns_view })
            }
        }
    }

    impl NativeWindow {
        /// Reposition the window to the given screen coordinates.
        ///
        /// Coordinates use macOS convention (origin at bottom-left of primary
        /// screen). The consuming app is responsible for coordinate conversion
        /// if needed.
        pub fn set_position(&self, x: i32, y: i32) {
            // SAFETY: setFrameOrigin_ is a standard NSWindow method that
            // moves the window. The ns_window pointer is valid for the
            // lifetime of self (owned and released on drop).
            unsafe {
                let origin = NSPoint::new(f64::from(x), f64::from(y));
                self.ns_window.setFrameOrigin_(origin);
            }
        }

        /// Resize the window's content area to the given dimensions.
        ///
        /// The title bar (if present) is not included in the height.
        pub fn set_size(&self, width: u32, height: u32) {
            // SAFETY: setContentSize_ is a standard NSWindow method that
            // resizes the content area. The ns_window pointer is valid for
            // the lifetime of self (owned and released on drop).
            unsafe {
                let size = NSSize::new(f64::from(width), f64::from(height));
                self.ns_window.setContentSize_(size);
            }
        }
    }

    impl HasWindowHandle for NativeWindow {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            // SAFETY: The ns_view pointer is valid for the lifetime of self
            // because the NSWindow retains its contentView, and self owns
            // the NSWindow.
            let ns_view_ptr = unsafe { NonNull::new_unchecked(self.ns_view as *mut c_void) };
            let handle = AppKitWindowHandle::new(ns_view_ptr);
            // SAFETY: The handle borrows from self, which owns the NSWindow
            // and its contentView. The lifetime is correct.
            Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::AppKit(handle)) })
        }
    }

    impl HasDisplayHandle for NativeWindow {
        fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
            let handle = AppKitDisplayHandle::new();
            // SAFETY: AppKit display handle is a zero-sized marker — always valid.
            Ok(unsafe { DisplayHandle::borrow_raw(RawDisplayHandle::AppKit(handle)) })
        }
    }

    impl Drop for NativeWindow {
        fn drop(&mut self) {
            // SAFETY: Closing an NSWindow releases it from the window server
            // and decrements its retain count. We allocated this window in new(),
            // so we are responsible for closing it.
            unsafe {
                let _: () = objc::msg_send![self.ns_window, close];
            }
        }
    }

    // NativeWindow holds Objective-C object pointers that are not Send/Sync
    // by default. NSWindow operations must happen on the main thread, which
    // matches our usage (created and dropped on the GUI/main thread).
    // We do NOT implement Send or Sync.
}

#[cfg(target_os = "macos")]
pub use macos::NativeWindow;

// ---------------------------------------------------------------------------
// macOS public constructor — delegates to NativeWindow::new()
// ---------------------------------------------------------------------------

/// Create a platform-native window for hosting a wry webview.
///
/// On macOS, creates an `NSWindow` via the `cocoa` crate. The window is
/// shown immediately and participates in the host application's event loop.
/// When both `x` and `y` are `Some`, the window is positioned at those
/// screen coordinates; otherwise it is centered.
///
/// On other platforms, returns an error — native window creation for Windows
/// and Linux is deferred to Session 13.
///
/// # Errors
///
/// Returns [`WindowError::WebviewCreation`] if window creation fails or if
/// the current platform is not yet supported.
#[cfg(target_os = "macos")]
pub fn create_native_window(
    title: &str,
    width: u32,
    height: u32,
    x: Option<i32>,
    y: Option<i32>,
) -> Result<NativeWindow, WindowError> {
    NativeWindow::new(title, width, height, x, y)
}

// ---------------------------------------------------------------------------
// Non-macOS stub
// ---------------------------------------------------------------------------

#[cfg(not(target_os = "macos"))]
/// Placeholder for non-macOS platforms.
///
/// Native window creation for Windows (`CreateWindowExW`) and Linux
/// (`gtk::Window`) is planned for Session 13.
pub struct NativeWindow {
    _private: (),
}

#[cfg(not(target_os = "macos"))]
impl NativeWindow {
    /// Reposition the window (no-op on unsupported platforms).
    ///
    /// Native window creation is not yet supported on this platform, so
    /// this method cannot be called on a live window. Provided for API
    /// compatibility.
    pub fn set_position(&self, _x: i32, _y: i32) {
        // No-op: NativeWindow cannot be constructed on this platform.
    }

    /// Resize the window (no-op on unsupported platforms).
    ///
    /// Native window creation is not yet supported on this platform, so
    /// this method cannot be called on a live window. Provided for API
    /// compatibility.
    pub fn set_size(&self, _width: u32, _height: u32) {
        // No-op: NativeWindow cannot be constructed on this platform.
    }
}

#[cfg(not(target_os = "macos"))]
impl raw_window_handle::HasWindowHandle for NativeWindow {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        unreachable!("NativeWindow cannot be constructed on this platform")
    }
}

#[cfg(not(target_os = "macos"))]
impl raw_window_handle::HasDisplayHandle for NativeWindow {
    fn display_handle(
        &self,
    ) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        unreachable!("NativeWindow cannot be constructed on this platform")
    }
}

/// Create a platform-native window for hosting a wry webview.
///
/// On non-macOS platforms, this always returns an error. Native window
/// creation for Windows and Linux is deferred to Session 13.
///
/// # Errors
///
/// Always returns [`WindowError::WebviewCreation`] on this platform.
#[cfg(not(target_os = "macos"))]
pub fn create_native_window(
    _title: &str,
    _width: u32,
    _height: u32,
    _x: Option<i32>,
    _y: Option<i32>,
) -> Result<NativeWindow, WindowError> {
    Err(WindowError::WebviewCreation(
        "Native window creation is not yet implemented for this platform. \
         macOS is supported; Windows and Linux support is planned for Session 13."
            .into(),
    ))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_native_window_returns_error_on_non_macos() {
        // On non-macOS platforms, create_native_window must return an error
        // with a clear message directing users to Session 13.
        #[cfg(not(target_os = "macos"))]
        {
            let result = create_native_window("Test", 800, 600, None, None);
            match result {
                Err(WindowError::WebviewCreation(msg)) => {
                    assert!(
                        msg.contains("not yet implemented"),
                        "error should mention platform support: {msg}"
                    );
                    assert!(
                        msg.contains("Session 13"),
                        "error should reference Session 13: {msg}"
                    );
                }
                other => panic!("expected WebviewCreation error, got: {other:?}"),
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn native_window_implements_has_window_handle() {
        // Verify the NativeWindow struct implements HasWindowHandle.
        // This is a compile-time check — if it compiles, the trait is implemented.
        fn assert_has_window_handle<T: raw_window_handle::HasWindowHandle>() {}
        assert_has_window_handle::<NativeWindow>();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn native_window_implements_has_display_handle() {
        fn assert_has_display_handle<T: raw_window_handle::HasDisplayHandle>() {}
        assert_has_display_handle::<NativeWindow>();
    }
}
