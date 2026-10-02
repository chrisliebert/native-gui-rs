#!/usr/bin/env python3
"""
Migrates src/backend/macos_cocoa.rs from cocoa/objc to objc2.
"""

import re
import sys

def main():
    with open("src/backend/macos_cocoa.rs.bak", "r") as f:
        content = f.read()

    # 1. Remove #![allow(deprecated)] and the old comments
    old_allow = """#![allow(deprecated)] // The `cocoa` crate marks its AppKit bindings deprecated in favour of `objc2-app-kit`; migrating is a separate decision.
                      // Note: `objc` 0.2's `msg_send!` expansion also triggers the `unexpected_cfgs`
                      // lint (it checks `cfg(feature = "cargo-clippy")`); the warning is attributed
                      // to the macro definition, so it cannot be allowed from this module."""
    if old_allow in content:
        content = content.replace(old_allow, "// Modernized to objc2, objc2-foundation, and objc2-app-kit (B-630).")
    else:
        content = re.sub(r'#\!\[allow\(deprecated\)\].*?\n\n', '// Modernized to objc2, objc2-foundation, and objc2-app-kit (B-630).\n\n', content, flags=re.DOTALL)

    # 2. Replace imports
    old_imports = """use cocoa::appkit::{
    NSApp, NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSBezelStyle,
    NSButton, NSControl, NSEventModifierFlags, NSMenu, NSMenuItem, NSPasteboard, NSTextField,
    NSView, NSWindow, NSWindowStyleMask,
};
use cocoa::base::{id, nil, BOOL, NO, YES};
use cocoa::foundation::{NSDate, NSPoint, NSRange, NSRect, NSSize, NSString};
use objc::declare::ClassDecl as Decl;
use objc::runtime::{Class, Object, Sel};
use objc::{class, msg_send, sel, sel_impl, Encode, Encoding};"""

    # Check actual imports in backup
    actual_imports = """use cocoa::appkit::{
    NSApp, NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSBezelStyle,
    NSButton, NSControl, NSEventModifierFlags, NSMenu, NSMenuItem, NSPasteboard, NSTextField,
    NSView, NSWindow, NSWindowStyleMask,
};
use cocoa::base::{id, nil, BOOL, NO, YES};
use cocoa::foundation::{NSDate, NSPoint, NSRange, NSRect, NSSize, NSString};
use objc::declare::ClassDecl;
use objc::runtime::{Class, Object, Sel};
use objc::{class, msg_send, sel, sel_impl, Encode, Encoding};"""

    new_imports = """use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
use objc2::{class, msg_send, sel, ClassType, MainThreadMarker, MainThreadOnly};
use objc2_foundation::{
    NSInteger, NSUInteger, NSPoint, NSRange, NSRect, NSSize,
};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSBezelStyle,
    NSButtonType, NSEventModifierFlags, NSWindowStyleMask,
};

#[allow(non_camel_case_types)]
type id = *mut AnyObject;
const nil: id = core::ptr::null_mut();
type BOOL = Bool;
const YES: Bool = Bool::YES;
const NO: Bool = Bool::NO;
type Class = AnyClass;
type Object = AnyObject;

#[allow(non_snake_case)]
unsafe fn NSApp() -> id {
    msg_send![class!(NSApplication), sharedApplication]
}

struct ClassDecl {
    builder: ClassBuilder,
}

impl ClassDecl {
    fn new(name: &str, superclass: &'static AnyClass) -> Option<Self> {
        let c_name = std::ffi::CString::new(name).ok()?;
        let builder = ClassBuilder::new(&c_name, superclass)?;
        Some(Self { builder })
    }

    fn add_ivar<T: objc2::encode::Encode>(&mut self, name: &str) {
        let c_name = std::ffi::CString::new(name).expect("valid ivar name");
        self.builder.add_ivar::<T>(&c_name);
    }

    unsafe fn add_method<T, F>(&mut self, sel: Sel, func: F)
    where
        T: objc2::Message + ?Sized,
        F: objc2::runtime::MethodImplementation<Callee = T>,
    {
        self.builder.add_method(sel, func);
    }

    fn register(self) -> &'static AnyClass {
        self.builder.register()
    }
}

trait IvarExt {
    unsafe fn get_ivar<T: Copy>(&self, name: &str) -> &T;
    unsafe fn set_ivar<T: Copy>(&self, name: &str, value: T);
}

impl IvarExt for AnyObject {
    unsafe fn get_ivar<T: Copy>(&self, name: &str) -> &T {
        let c_name = std::ffi::CString::new(name).expect("valid ivar name");
        let cls: *mut AnyClass = msg_send![self as *const _ as *mut _, class];
        let ivar = class_getInstanceVariable(cls, c_name.as_ptr());
        assert!(!ivar.is_null(), "ivar {} not found", name);
        let offset = ivar_getOffset(ivar);
        let ptr = (self as *const _ as *const u8).offset(offset) as *const T;
        &*ptr
    }

    unsafe fn set_ivar<T: Copy>(&self, name: &str, value: T) {
        let c_name = std::ffi::CString::new(name).expect("valid ivar name");
        let cls: *mut AnyClass = msg_send![self as *const _ as *mut _, class];
        let ivar = class_getInstanceVariable(cls, c_name.as_ptr());
        assert!(!ivar.is_null(), "ivar {} not found", name);
        let offset = ivar_getOffset(ivar);
        let ptr = (self as *const _ as *mut u8).offset(offset) as *mut T;
        *ptr = value;
    }
}

extern "C" {
    fn class_getInstanceVariable(cls: *mut AnyClass, name: *const std::os::raw::c_char) -> *mut std::ffi::c_void;
    fn ivar_getOffset(ivar: *mut std::ffi::c_void) -> isize;
}

fn class_get(name: &str) -> Option<&'static AnyClass> {
    let c_name = std::ffi::CString::new(name).ok()?;
    AnyClass::get(&c_name)
}"""

    content = content.replace(actual_imports, new_imports)

    # 3. Replace Class::get with class_get
    content = content.replace('Class::get(', 'class_get(')

    # 4. Replace make_nsstring implementation
    old_make_nsstring = """unsafe fn make_nsstring(value: &str) -> id {
    NSString::alloc(nil).init_str(value)
}"""
    new_make_nsstring = """unsafe fn make_nsstring(value: &str) -> id {
    let s = objc2_foundation::NSString::from_str(value);
    Retained::into_raw(s) as id
}"""
    content = content.replace(old_make_nsstring, new_make_nsstring)

    # 5. Replace NS*:: trait calls
    replacements = [
        # NSAlert
        ("NSAlert::runModal(view)", "msg_send![view, runModal]"),
        # NSApplication
        ("NSApplication::activateIgnoringOtherApps_(NSApp(), YES)", "msg_send![NSApp(), activateIgnoringOtherApps: true]"),
        ("NSApplication::activateIgnoringOtherApps_(NSApp(), NO)", "msg_send![NSApp(), activateIgnoringOtherApps: false]"),
        ("NSApplication::sendEvent_(NSApp(), event)", "msg_send![NSApp(), sendEvent: event]"),
        ("NSApplication::setMainMenu_(NSApp(), menu)", "msg_send![NSApp(), setMainMenu: menu]"),
        # NSButton
        ("NSButton::alloc(nil)", "msg_send![class!(NSButton), alloc]"),
        ("NSButton::initWithFrame_(button, rect)", "msg_send![button, initWithFrame: rect]"),
        ("NSButton::initWithFrame_(view, rect)", "msg_send![view, initWithFrame: rect]"),
        ("NSButton::setAction_(view, sel!(nrgHandleAction:))", "msg_send![view, setAction: sel!(nrgHandleAction:)]"),
        ("NSButton::setAction_(view, sel!(ngrsHandleAction:))", "msg_send![view, setAction: sel!(ngrsHandleAction:)]"),
        ("NSButton::setBezelStyle_(button, NSBezelStyle::NSRoundedBezelStyle)", "msg_send![button, setBezelStyle: NSBezelStyle::Rounded]"),
        ("NSButton::setTarget_(view, target)", "msg_send![view, setTarget: target]"),
        ("NSButton::setTitle_(button, title)", "msg_send![button, setTitle: title]"),
        # NSControl
        ("NSControl::setEnabled_(view, enabled)", "msg_send![view, setEnabled: enabled]"),
        # NSDate
        ("NSDate::distantPast(nil)", "msg_send![class!(NSDate), distantPast]"),
        # NSMenu
        ("NSMenu::new(nil)", "msg_send![class!(NSMenu), new]"),
        ("NSMenu::addItem_(menu, item)", "msg_send![menu, addItem: item]"),
        ("NSMenu::setAutoenablesItems(menu, NO)", "msg_send![menu, setAutoenablesItems: false]"),
        ("NSMenu::setAutoenablesItems(menu, YES)", "msg_send![menu, setAutoenablesItems: true]"),
        # NSMenuItem
        ("NSMenuItem::new(nil)", "msg_send![class!(NSMenuItem), new]"),
        ("NSMenuItem::alloc(nil)", "msg_send![class!(NSMenuItem), alloc]"),
        ("NSMenuItem::setEnabled_(item, enabled)", "msg_send![item, setEnabled: enabled]"),
        ("NSMenuItem::setKeyEquivalentModifierMask_(item, mask)", "msg_send![item, setKeyEquivalentModifierMask: mask]"),
        ("NSMenuItem::setSubmenu_(item, submenu)", "msg_send![item, setSubmenu: submenu]"),
        ("NSMenuItem::setTarget_(item, target)", "msg_send![item, setTarget: target]"),
        # NSPasteboard
        ("NSPasteboard::generalPasteboard(nil)", "msg_send![class!(NSPasteboard), generalPasteboard]"),
        ("NSPasteboard::clearContents(pasteboard)", "msg_send![pasteboard, clearContents]"),
        ("NSPasteboard::stringForType(pasteboard, typ)", "msg_send![pasteboard, stringForType: typ]"),
        ("NSPasteboard::setString_forType(pasteboard, value, typ)", "msg_send![pasteboard, setString: value, forType: typ]"),
        # NSTextField
        ("NSTextField::alloc(nil)", "msg_send![class!(NSTextField), alloc]"),
        ("NSTextField::initWithFrame_(tf, rect)", "msg_send![tf, initWithFrame: rect]"),
        ("NSTextField::initWithFrame_(view, rect)", "msg_send![view, initWithFrame: rect]"),
        ("NSTextField::setEditable_(tf, editable)", "msg_send![tf, setEditable: editable]"),
        ("NSTextField::setStringValue_(tf, val)", "msg_send![tf, setStringValue: val]"),
        # NSView
        ("NSView::alloc(nil)", "msg_send![class!(NSView), alloc]"),
        ("NSView::initWithFrame_(view, rect)", "msg_send![view, initWithFrame: rect]"),
        ("NSView::addSubview_(parent, child)", "msg_send![parent, addSubview: child]"),
        ("NSView::addSubview_(entry.view, child_entry.view)", "msg_send![entry.view, addSubview: child_entry.view]"),
        ("NSView::removeFromSuperview(child_entry.view)", "msg_send![child_entry.view, removeFromSuperview]"),
        ("NSView::removeFromSuperview(entry.view)", "msg_send![entry.view, removeFromSuperview]"),
        ("NSView::removeFromSuperview(view)", "msg_send![view, removeFromSuperview]"),
        ("NSView::frame(view)", "msg_send![view, frame]"),
        ("NSView::setFrameOrigin(view, pt)", "msg_send![view, setFrameOrigin: pt]"),
        ("NSView::setFrameSize(view, sz)", "msg_send![view, setFrameSize: sz]"),
        # NSWindow
        ("NSWindow::alloc(nil)", "msg_send![class!(NSWindow), alloc]"),
        ("NSWindow::contentView(entry.view)", "msg_send![entry.view, contentView]"),
        ("NSWindow::contentView(view)", "msg_send![view, contentView]"),
        ("NSWindow::makeKeyAndOrderFront_(view, nil)", "msg_send![view, makeKeyAndOrderFront: nil]"),
        ("NSWindow::orderOut_(view, nil)", "msg_send![view, orderOut: nil]"),
        ("NSWindow::close(view)", "msg_send![view, close]"),
        ("NSWindow::setContentSize_(view, size)", "msg_send![view, setContentSize: size]"),
        ("NSWindow::setDelegate_(view, delegate)", "msg_send![view, setDelegate: delegate]"),
        ("NSWindow::setFrameOrigin_(view, NSPoint::new(frame.x as f64, frame.y as f64))", "msg_send![view, setFrameOrigin: NSPoint::new(frame.x as f64, frame.y as f64)]"),
        ("NSWindow::setReleasedWhenClosed_(window, NO)", "msg_send![window, setReleasedWhenClosed: false]"),
        ("NSWindow::setTitle_(window, title)", "msg_send![window, setTitle: title]"),
        ("NSWindow::setTitle_(view, title)", "msg_send![view, setTitle: title]"),
        # Enums
        ("NSApplicationActivationPolicy::NSApplicationActivationPolicyRegular", "NSApplicationActivationPolicy::Regular"),
        ("NSBackingStoreType::NSBackingStoreBuffered", "NSBackingStoreType::Buffered"),
        ("NSWindowStyleMask::NSTitledWindowMask", "NSWindowStyleMask::Titled"),
        ("NSWindowStyleMask::NSClosableWindowMask", "NSWindowStyleMask::Closable"),
        ("NSWindowStyleMask::NSMiniaturizableWindowMask", "NSWindowStyleMask::Miniaturizable"),
        ("NSWindowStyleMask::NSResizableWindowMask", "NSWindowStyleMask::Resizable"),
        ("NSBezelStyle::NSRoundedBezelStyle", "NSBezelStyle::Rounded"),
        ("NSEventModifierFlags::NSCommandKeyMask", "NSEventModifierFlags::Command"),
        ("NSEventModifierFlags::NSShiftKeyMask", "NSEventModifierFlags::Shift"),
        ("NSEventModifierFlags::NSAlternateKeyMask", "NSEventModifierFlags::Option"),
    ]

    for old, new in replacements:
        content = content.replace(old, new)

    # 6. Replace NSWindow::initWithContentRect_styleMask_backing_defer_
    old_win_init = """let window = NSWindow::initWithContentRect_styleMask_backing_defer_(
                NSWindow::alloc(nil),
                rect,
                style,
                NSBackingStoreType::Buffered,
                NO,
            );"""
    new_win_init = """let uninit: id = msg_send![class!(NSWindow), alloc];
            let window: id = msg_send![
                uninit,
                initWithContentRect: rect,
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: false,
            ];"""
    content = content.replace(old_win_init, new_win_init)

    # 7. Replace NSMenuItem::initWithTitle_action_keyEquivalent_
    old_menu_init = """let item = NSMenuItem::initWithTitle_action_keyEquivalent_(
            NSMenuItem::alloc(nil),
            title_ns,
            sel!(nrgHandleAction:),
            key_ns,
        );"""
    new_menu_init = """let uninit: id = msg_send![class!(NSMenuItem), alloc];
        let item: id = msg_send![
            uninit,
            initWithTitle: title_ns,
            action: sel!(nrgHandleAction:),
            keyEquivalent: key_ns,
        ];"""
    content = content.replace(old_menu_init, new_menu_init)

    # 8. Function signatures in class declarations:
    content = re.sub(
        r'extern "C" fn\(&Object, Sel',
        r'unsafe extern "C-unwind" fn(id, Sel',
        content
    )
    content = re.sub(
        r'extern "C" fn\(&mut Object, Sel',
        r'unsafe extern "C-unwind" fn(id, Sel',
        content
    )

    # And function definitions:
    content = re.sub(
        r'extern "C" fn ([a-zA-Z0-9_]+)\(this: &Object, _cmd: Sel',
        r'unsafe extern "C-unwind" fn \1(this: id, _cmd: Sel',
        content
    )
    content = re.sub(
        r'extern "C" fn ([a-zA-Z0-9_]+)\(_this: &Object, _cmd: Sel',
        r'unsafe extern "C-unwind" fn \1(_this: id, _cmd: Sel',
        content
    )

    # And multiline definitions:
    content = re.sub(
        r'extern "C" fn ([a-zA-Z0-9_]+)\(\s*this: &Object,',
        r'unsafe extern "C-unwind" fn \1(\n    this: id,',
        content
    )
    content = re.sub(
        r'extern "C" fn ([a-zA-Z0-9_]+)\(\s*_this: &Object,',
        r'unsafe extern "C-unwind" fn \1(\n    _this: id,',
        content
    )

    # In function bodies where `this.get_ivar` was used, `this` is now `id` (*mut AnyObject).
    content = re.sub(r'(?<!\*)this\.get_ivar', r'(*this).get_ivar', content)

    # 9. Clean up wrapper types CanvasDirtyRect, BridgePoint, CompletionRange, SelectedItemOut
    content = content.replace(
        """unsafe impl Encode for CanvasDirtyRect {
    fn encode() -> Encoding {
        // NSRect is CGRect on 64-bit macOS: origin and size of doubles.
        unsafe { Encoding::from_str("{CGRect={CGPoint=dd}{CGSize=dd}}") }
    }
}""",
        """unsafe impl objc2::encode::Encode for CanvasDirtyRect {
    const ENCODING: objc2::encode::Encoding = NSRect::ENCODING;
}""",
    )

    content = content.replace(
        """unsafe impl Encode for BridgePoint {
    fn encode() -> Encoding {
        // NSPoint is CGPoint on 64-bit macOS: two doubles.
        unsafe { Encoding::from_str("{CGPoint=dd}") }
    }
}""",
        """unsafe impl objc2::encode::Encode for BridgePoint {
    const ENCODING: objc2::encode::Encoding = NSPoint::ENCODING;
}""",
    )

    content = content.replace(
        """unsafe impl Encode for CompletionRange {
    fn encode() -> Encoding {
        // NSRange is `{_NSRange=QQ}` (two NSUInteger fields).
        unsafe { Encoding::from_str("{_NSRange=QQ}") }
    }
}""",
        """unsafe impl objc2::encode::Encode for CompletionRange {
    const ENCODING: objc2::encode::Encoding = NSRange::ENCODING;
}""",
    )

    content = content.replace(
        """unsafe impl Encode for SelectedItemOut {
    fn encode() -> Encoding {
        // Pointer to NSInteger.
        unsafe { Encoding::from_str("^q") }
    }
}""",
        """unsafe impl objc2::encode::Encode for SelectedItemOut {
    const ENCODING: objc2::encode::Encoding = <*mut i64>::ENCODING;
}""",
    )

    with open("src/backend/macos_cocoa.rs", "w") as f:
        f.write(content)

    print("Migration pass complete.")

if __name__ == "__main__":
    main()
