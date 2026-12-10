//! Public AppKit in-window blur. No transparent WKWebView/private API is used.
use super::{security::*, ToolbarPresentation};
use objc2::{define_class, msg_send, rc::Retained, sel, DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSAccessibility, NSBezelStyle, NSButton, NSCellImagePosition, NSColor, NSFont, NSImage,
    NSImageNameMenuOnStateTemplate, NSImageNameStopProgressTemplate, NSTextAlignment, NSTextField,
    NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState,
    NSVisualEffectView, NSWindowOrderingMode,
};
use objc2_foundation::{
    ns_string, MainThreadMarker, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
};
use std::cell::RefCell;
use tauri::{AppHandle, Manager};

define_class!(
    // NSObject has no subclassing requirements. AppKit invokes these on its main thread.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = AppHandle]
    struct ImportActions;
    unsafe impl NSObjectProtocol for ImportActions {}
    impl ImportActions {
        #[unsafe(method(accept:))]
        fn accept(&self, _sender: &NSButton) { self.forward("accept"); }
        #[unsafe(method(cancel:))]
        fn cancel(&self, _sender: &NSButton) { self.forward("cancel"); }
    }
);

impl ImportActions {
    fn forward(&self, command: &str) {
        if let Some(controls) = self.ivars().get_webview(WINDOW) {
            // Only fixed native actions, evaluated in the trusted app view, never the website.
            let script = format!("window.dispatchEvent(new CustomEvent('ousia-import-action',{{detail:'{command}'}}))");
            if let Err(error) = controls.eval(script) {
                eprintln!("[article import] native action failed: {error}");
            }
        }
    }
}

struct Toolbar {
    view: Retained<NSVisualEffectView>,
    cancel: Retained<NSButton>,
    accept: Retained<NSButton>,
    error: Retained<NSTextField>,
    _actions: Retained<ImportActions>, // NSControl's target is not retained.
}

thread_local! { static TOOLBAR: RefCell<Option<Toolbar>> = const { RefCell::new(None) }; }

fn frame(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

impl Toolbar {
    fn layout(&self) {
        // All AppKit objects are retained and accessed only on the main thread.
        let Some(parent) = (unsafe { self.view.superview() }) else {
            return;
        };
        let size = parent.bounds().size;
        let height = if self.error.stringValue().is_empty() {
            super::layout::BAR_HEIGHT
        } else {
            super::layout::ERROR_BAR_HEIGHT
        };
        let height = height.min(size.height);
        let y = if parent.isFlipped() {
            size.height - height
        } else {
            0.
        };
        self.view.setFrame(frame(0., y, size.width, height));
        // Keep the bar above all native sibling webviews.
        parent.addSubview_positioned_relativeTo(&self.view, NSWindowOrderingMode::Above, None);
        let left = (size.width - 82.) / 2.;
        self.cancel.setFrame(frame(left, 18., 36., 36.));
        self.accept.setFrame(frame(left + 46., 18., 36., 36.));
        self.error
            .setFrame(frame(24., 60., (size.width - 48.).max(1.), 50.));
    }
}

pub fn install(app: &AppHandle) -> tauri::Result<()> {
    let handle = app.clone();
    app.get_webview(PAGE)
        .expect("website exists")
        .with_webview(move |webview| {
            let mtm = MainThreadMarker::new().expect("native webview callback is on main thread");
            // Tauri lends a live WKWebView (an NSView) for this main-thread closure.
            let page = unsafe { &*webview.inner().cast::<NSView>() };
            let parent = unsafe { page.superview() }.expect("website has a parent view");
            let actions = ImportActions::alloc(mtm).set_ivars(handle);
            let actions: Retained<ImportActions> = unsafe { msg_send![super(actions), init] };
            let view = NSVisualEffectView::new(mtm);
            view.setWantsLayer(true);
            view.setMaterial(NSVisualEffectMaterial::Titlebar);
            view.setBlendingMode(NSVisualEffectBlendingMode::WithinWindow);
            view.setState(NSVisualEffectState::FollowsWindowActiveState);
            // Selectors and retained target match the methods defined above.
            let (cancel, accept) = unsafe {
                (
                    NSButton::buttonWithTitle_target_action(
                        ns_string!(""),
                        Some(&actions),
                        Some(sel!(cancel:)),
                        mtm,
                    ),
                    NSButton::buttonWithTitle_target_action(
                        ns_string!(""),
                        Some(&actions),
                        Some(sel!(accept:)),
                        mtm,
                    ),
                )
            };
            // AppKit's immutable template-image constants also work on older supported macOS.
            let icons = unsafe {
                [
                    (&cancel, NSImageNameStopProgressTemplate),
                    (&accept, NSImageNameMenuOnStateTemplate),
                ]
            };
            for (button, name) in icons {
                button.setBezelStyle(NSBezelStyle::Push);
                button.setFont(Some(&NSFont::systemFontOfSize(14.)));
                let image = NSImage::imageNamed(name).expect("standard AppKit template image");
                button.setImage(Some(&image));
                button.setImagePosition(NSCellImagePosition::ImageOnly);
                button.setEnabled(false); // Enabled only after trusted localized state arrives.
                view.addSubview(button);
            }
            let error = NSTextField::wrappingLabelWithString(ns_string!(""), mtm);
            error.setFont(Some(&NSFont::systemFontOfSize(12.)));
            error.setTextColor(Some(&NSColor::systemRedColor()));
            error.setAlignment(NSTextAlignment::Center);
            error.setMaximumNumberOfLines(3);
            view.addSubview(&error);
            parent.addSubview(&view);
            let toolbar = Toolbar {
                view,
                cancel,
                accept,
                error,
                _actions: actions,
            };
            toolbar.layout();
            TOOLBAR.with(|slot| *slot.borrow_mut() = Some(toolbar));
        })
}

pub fn layout(app: &AppHandle) -> tauri::Result<()> {
    app.run_on_main_thread(move || {
        TOOLBAR.with(|slot| {
            if let Some(toolbar) = slot.borrow().as_ref() {
                toolbar.layout();
            }
        })
    })
}

pub fn update(app: &AppHandle, presentation: ToolbarPresentation) -> tauri::Result<()> {
    app.run_on_main_thread(move || {
        TOOLBAR.with(|slot| {
            if let Some(toolbar) = slot.borrow().as_ref() {
                for (button, label) in [
                    (&toolbar.cancel, &presentation.cancel),
                    (&toolbar.accept, &presentation.accept),
                ] {
                    let label = NSString::from_str(label);
                    // Keep the title empty: setting it makes AppKit switch out of image-only mode.
                    button.setAccessibilityLabel(Some(&label));
                    button.setToolTip(Some(&label));
                }
                toolbar.cancel.setEnabled(presentation.cancel_enabled);
                toolbar.accept.setEnabled(presentation.accept_enabled);
                toolbar
                    .error
                    .setStringValue(&NSString::from_str(&presentation.error));
                toolbar.layout();
            }
        })
    })
}

pub fn remove(app: &AppHandle) {
    let _ = app.run_on_main_thread(|| {
        TOOLBAR.with(|slot| {
            if let Some(toolbar) = slot.borrow_mut().take() {
                toolbar.view.removeFromSuperview();
            }
        })
    });
}

// Hidden synthetic probe only; not exposed through IPC or release builds.
#[cfg(debug_assertions)]
pub fn probe(app: &AppHandle, click: bool) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let (ready, button) = TOOLBAR.with(|slot| {
            let slot = slot.borrow();
            let toolbar = slot.as_ref().expect("native toolbar installed");
            assert!(!toolbar.view.isHidden());
            assert_eq!(
                toolbar.view.blendingMode(),
                NSVisualEffectBlendingMode::WithinWindow
            );
            assert_eq!(toolbar.view.material(), NSVisualEffectMaterial::Titlebar);
            let bar = toolbar.view.frame();
            let parent = unsafe { toolbar.view.superview() }.unwrap();
            assert_eq!(bar.size.width, parent.bounds().size.width);
            let view: &NSView = &toolbar.view;
            assert!(std::ptr::eq(
                parent.subviews().lastObject().unwrap().as_ref(),
                view
            ));
            let cancel = toolbar.cancel.frame();
            let accept = toolbar.accept.frame();
            assert!(
                (cancel.origin.x + accept.origin.x + accept.size.width - bar.size.width).abs() < 1.
            );
            assert_eq!(cancel.origin.y, accept.origin.y);
            for button in [&toolbar.cancel, &toolbar.accept] {
                assert_eq!(button.frame().size, NSSize::new(36., 36.));
                assert!(button.image().is_some());
                assert!(button.title().is_empty());
                assert_eq!(button.imagePosition(), NSCellImagePosition::ImageOnly);
            }
            let label = "Import";
            let ready = toolbar.accept.isEnabled()
                && toolbar
                    .accept
                    .accessibilityLabel()
                    .is_some_and(|name| name.to_string() == label);
            if ready {
                assert_eq!(toolbar.accept.toolTip().unwrap().to_string(), label);
                assert_eq!(
                    toolbar.accept.accessibilityLabel().unwrap().to_string(),
                    label
                );
            }
            (ready, toolbar.accept.clone())
        });
        if click && ready {
            // Do not hold a RefCell borrow while AppKit may pump action events.
            // Target/signature are installed here and retained by the toolbar.
            unsafe {
                button.performClick(None);
            }
        }
        let _ = tx.send(ready);
    })
    .unwrap();
    rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap()
}
