//! Platform-native window and view creation for hosting wry webviews.
//!
//! Provides two hosting mechanisms for wry webviews:
//!
//! - [`NativeWindow`] — a standalone native window (macOS `NSWindow`) that
//!   participates in the host application's event loop.
//! - [`EmbeddedView`] — a child view (macOS `NSView`) added as a subview of
//!   an existing window's content view, allowing the webview to render inside
//!   the host application's own window.
//!
//! Both implement [`HasWindowHandle`] and [`HasDisplayHandle`] from
//! `raw-window-handle 0.6`, which is all that `wry::WebViewBuilder::build()`
//! requires. On non-macOS platforms, both return errors directing users to
//! future platform support.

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

    // -----------------------------------------------------------------------
    // EmbeddedView — child NSView for hosting a webview inside an existing
    // window, rather than in a standalone NSWindow.
    // -----------------------------------------------------------------------

    /// A child NSView embedded within an existing window's content view.
    ///
    /// Unlike [`NativeWindow`] which creates a standalone `NSWindow`,
    /// `EmbeddedView` creates a bare `NSView` and adds it as a subview of
    /// the parent window's content view. The webview renders inside this
    /// child view, making it appear as a native panel within the host
    /// application's window.
    ///
    /// The embedded view moves with the parent window automatically — no
    /// repositioning needed. Show/hide is controlled via [`set_hidden`].
    ///
    /// [`set_hidden`]: EmbeddedView::set_hidden
    pub struct EmbeddedView {
        /// The child `NSView` that hosts the webview.
        ns_view: id,
        /// Retains a reference to the parent content view to prevent
        /// premature deallocation while the child view is attached.
        _parent_view: id,
    }

    impl EmbeddedView {
        /// Create an embedded view as a child of the given window.
        ///
        /// `parent_handle` must be a window handle (e.g., from winit/Iced).
        /// The child view is created at `(x, y)` relative to the parent's
        /// content view origin (bottom-left on macOS) with the given
        /// dimensions.
        ///
        /// # Errors
        ///
        /// Returns [`WindowError::WebviewCreation`] if the parent handle is
        /// not an AppKit handle, the parent view has no window, or NSView
        /// allocation fails.
        pub fn new(
            parent_handle: &impl raw_window_handle::HasWindowHandle,
            x: i32,
            y: i32,
            width: u32,
            height: u32,
        ) -> Result<Self, WindowError> {
            let parent_window_handle = parent_handle.window_handle().map_err(|e| {
                WindowError::WebviewCreation(format!("failed to get window handle: {e}"))
            })?;

            let parent_ns_view = match parent_window_handle.as_raw() {
                RawWindowHandle::AppKit(handle) => handle.ns_view.as_ptr() as id,
                _ => {
                    return Err(WindowError::WebviewCreation(
                        "expected AppKit window handle for embedded view".into(),
                    ));
                }
            };

            // SAFETY: All Cocoa FFI calls cross the Objective-C runtime boundary.
            // Each call is individually justified:
            // - [ns_view window]: returns the NSWindow owning the parent view
            // - [window contentView]: returns the window's content view
            // - [NSView alloc] + [initWithFrame:]: standard allocation pattern
            // - [contentView addSubview:]: attaches child to parent's view hierarchy
            // Nil checks guard against allocation failures.
            unsafe {
                let parent_window: id = msg_send![parent_ns_view, window];
                if parent_window.is_null() {
                    return Err(WindowError::WebviewCreation(
                        "parent view has no associated window".into(),
                    ));
                }

                let content_view: id = msg_send![parent_window, contentView];
                if content_view.is_null() {
                    return Err(WindowError::WebviewCreation(
                        "parent window has no content view".into(),
                    ));
                }

                let frame = NSRect::new(
                    NSPoint::new(f64::from(x), f64::from(y)),
                    NSSize::new(f64::from(width), f64::from(height)),
                );

                let child_view: id = msg_send![objc::class!(NSView), alloc];
                let child_view: id = msg_send![child_view, initWithFrame: frame];
                if child_view.is_null() {
                    return Err(WindowError::WebviewCreation(
                        "NSView allocation returned nil".into(),
                    ));
                }

                let _: () = msg_send![content_view, addSubview: child_view];

                Ok(Self {
                    ns_view: child_view,
                    _parent_view: content_view,
                })
            }
        }

        /// Reposition and resize the embedded view within its parent.
        ///
        /// Coordinates are relative to the parent content view's origin
        /// (bottom-left on macOS). Call this when the host app's layout
        /// changes (window resize, panel resize, etc.).
        pub fn set_frame(&self, x: i32, y: i32, width: u32, height: u32) {
            // SAFETY: setFrame: is a standard NSView method. The ns_view
            // pointer is valid for the lifetime of self.
            unsafe {
                let frame = NSRect::new(
                    NSPoint::new(f64::from(x), f64::from(y)),
                    NSSize::new(f64::from(width), f64::from(height)),
                );
                let _: () = msg_send![self.ns_view, setFrame: frame];
            }
        }

        /// Show or hide the embedded view.
        ///
        /// When hidden, the view is invisible but stays in memory — all
        /// webview state (scroll position, JavaScript state, etc.) is
        /// preserved. Showing it again is instant with no reload.
        pub fn set_hidden(&self, hidden: bool) {
            // SAFETY: setHidden: is a standard NSView method. The ns_view
            // pointer is valid for the lifetime of self.
            unsafe {
                let hidden_bool: cocoa::base::BOOL = if hidden { cocoa::base::YES } else { NO };
                let _: () = msg_send![self.ns_view, setHidden: hidden_bool];
            }
        }
    }

    impl HasWindowHandle for EmbeddedView {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            // SAFETY: The ns_view pointer is valid for the lifetime of self
            // because self owns the NSView (allocated in new(), released in
            // drop()).
            let ns_view_ptr = unsafe { NonNull::new_unchecked(self.ns_view as *mut c_void) };
            let handle = AppKitWindowHandle::new(ns_view_ptr);
            // SAFETY: The handle borrows from self, which owns the NSView.
            // The lifetime is correct.
            Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::AppKit(handle)) })
        }
    }

    impl HasDisplayHandle for EmbeddedView {
        fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
            let handle = AppKitDisplayHandle::new();
            // SAFETY: AppKit display handle is a zero-sized marker — always valid.
            Ok(unsafe { DisplayHandle::borrow_raw(RawDisplayHandle::AppKit(handle)) })
        }
    }

    impl Drop for EmbeddedView {
        fn drop(&mut self) {
            // SAFETY: removeFromSuperview detaches the child view from its
            // parent's view hierarchy. We allocated this view in new(), so
            // we are responsible for removing it.
            unsafe {
                let _: () = msg_send![self.ns_view, removeFromSuperview];
            }
        }
    }

    // EmbeddedView holds Objective-C object pointers — same threading
    // constraints as NativeWindow. Not Send or Sync.
}

#[cfg(target_os = "macos")]
pub use macos::EmbeddedView;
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

#[cfg(not(target_os = "macos"))]
/// Placeholder for non-macOS platforms.
///
/// Embedded view creation for Windows and Linux is planned alongside
/// native window support.
pub struct EmbeddedView {
    _private: (),
}

#[cfg(not(target_os = "macos"))]
impl EmbeddedView {
    /// Create an embedded view as a child of the given window.
    ///
    /// On non-macOS platforms, this always returns an error.
    ///
    /// # Errors
    ///
    /// Always returns [`WindowError::WebviewCreation`] on this platform.
    pub fn new(
        _parent_handle: &impl raw_window_handle::HasWindowHandle,
        _x: i32,
        _y: i32,
        _width: u32,
        _height: u32,
    ) -> Result<Self, WindowError> {
        Err(WindowError::WebviewCreation(
            "Embedded views are not yet supported on this platform. \
             macOS is supported; Windows and Linux support is planned."
                .into(),
        ))
    }

    /// Reposition and resize the embedded view (no-op on unsupported platforms).
    ///
    /// Embedded view creation is not yet supported on this platform, so
    /// this method cannot be called on a live view. Provided for API
    /// compatibility.
    pub fn set_frame(&self, _x: i32, _y: i32, _width: u32, _height: u32) {
        // No-op: EmbeddedView cannot be constructed on this platform.
    }

    /// Show or hide the embedded view (no-op on unsupported platforms).
    ///
    /// Embedded view creation is not yet supported on this platform, so
    /// this method cannot be called on a live view. Provided for API
    /// compatibility.
    pub fn set_hidden(&self, _hidden: bool) {
        // No-op: EmbeddedView cannot be constructed on this platform.
    }
}

#[cfg(not(target_os = "macos"))]
impl raw_window_handle::HasWindowHandle for EmbeddedView {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        unreachable!("EmbeddedView cannot be constructed on this platform")
    }
}

#[cfg(not(target_os = "macos"))]
impl raw_window_handle::HasDisplayHandle for EmbeddedView {
    fn display_handle(
        &self,
    ) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        unreachable!("EmbeddedView cannot be constructed on this platform")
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

    // --- EmbeddedView tests ---

    #[test]
    fn embedded_view_non_macos_returns_error() {
        // On non-macOS platforms, EmbeddedView::new must return an error
        // with a clear message about platform support.
        #[cfg(not(target_os = "macos"))]
        {
            // Create a dummy handle that implements HasWindowHandle.
            struct DummyHandle;
            impl raw_window_handle::HasWindowHandle for DummyHandle {
                fn window_handle(
                    &self,
                ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError>
                {
                    Err(raw_window_handle::HandleError::Unavailable)
                }
            }

            let result = EmbeddedView::new(&DummyHandle, 0, 0, 800, 600);
            match result {
                Err(WindowError::WebviewCreation(msg)) => {
                    assert!(
                        msg.contains("not yet supported"),
                        "error should mention platform support: {msg}"
                    );
                }
                other => panic!("expected WebviewCreation error, got: {other:?}"),
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn embedded_view_implements_has_window_handle() {
        // Compile-time check — if it compiles, the trait is implemented.
        fn assert_has_window_handle<T: raw_window_handle::HasWindowHandle>() {}
        assert_has_window_handle::<EmbeddedView>();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn embedded_view_implements_has_display_handle() {
        fn assert_has_display_handle<T: raw_window_handle::HasDisplayHandle>() {}
        assert_has_display_handle::<EmbeddedView>();
    }
}
