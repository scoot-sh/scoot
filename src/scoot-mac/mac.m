/* The Mac's side of scoot: events in, orders out. No rule of scoot's stands here; those are in
   scoot-tiler, where Linux tests them.

   Programs answer an Accessibility call when they like, so each has a queue of its own and one
   that hangs holds up no other. A window's newest place is kept with it: what was not yet begun
   when a newer one comes is never done. The main thread only waits for news. */
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <Carbon/Carbon.h>
#import <QuartzCore/QuartzCore.h>
#include <dlfcn.h>
#include <os/lock.h>
#include <sys/file.h>
#include <unistd.h>
#include "mac.h"

#if !__has_feature(objc_arc)
#error "build this with -fobjc-arc"
#endif

/* How long one call may take a program before it is given up. */
static const float PATIENCE = 0.5f;

@interface SmacWindow : NSObject
@property(assign) AXUIElementRef element;
@property(copy) NSString *title;
@property(assign) uint64_t number;
/* aside: it is there, but hidden, in the Dock or in full screen, and so not tiled. */
@property(assign) BOOL waits, busy, resize, gone, aside;
@property(assign) CGRect want;
@property(assign) uint64_t order, done;
@end
@implementation SmacWindow
- (void)dealloc { if (_element) CFRelease(_element); }
@end

@interface SmacApp : NSObject
@property(assign) pid_t pid;
@property(assign) AXUIElementRef element;
@property(assign) AXObserverRef observer;
@property(strong) dispatch_queue_t queue;
@property(strong) NSMutableArray<SmacWindow *> *windows;
/* ready: it told us that it will tell of its windows. */
@property(assign) BOOL gone, ready;
@end
@implementation SmacApp
- (void)dealloc {
    if (_observer) CFRelease(_observer);
    if (_element) CFRelease(_element);
}
@end

static os_unfair_lock lock = OS_UNFAIR_LOCK_INIT;
static NSMutableArray<NSValue *> *news;
static NSMutableDictionary<NSNumber *, SmacApp *> *apps;
static NSMutableDictionary<NSNumber *, SmacWindow *> *windows;
static NSMutableDictionary<NSNumber *, SmacApp *> *owners;
/* The programs to tile; empty for every one that macOS lets us. */
static NSMutableSet<NSString *> *chosen;
static NSMutableArray<NSString *> *lines;
static uint64_t last_window;
/* Counts the orders for the keyboard: one that comes late to its turn must not take it from a newer one. */
static uint64_t keyboard_turn;
static BOOL woken;
static dispatch_group_t work;

static void tell(struct smac_event e) {
    BOOL wake;
    os_unfair_lock_lock(&lock);
    [news addObject:[NSValue valueWithBytes:&e objCType:@encode(struct smac_event)]];
    wake = !woken;
    woken = YES;
    os_unfair_lock_unlock(&lock);
    if (wake) {
        NSEvent *nudge = [NSEvent otherEventWithType:NSEventTypeApplicationDefined location:NSZeroPoint modifierFlags:0 timestamp:0 windowNumber:0 context:nil subtype:0 data1:0 data2:0];
        [NSApp postEvent:nudge atStart:NO];
    }
}

static void tell_kind(int32_t kind, uint64_t window) { tell((struct smac_event){.kind = kind, .window = window}); }

/* ---- reading ---- */

static BOOL frame_of(AXUIElementRef element, CGRect *out) {
    CFTypeRef at = NULL, size = NULL;
    BOOL ok = AXUIElementCopyAttributeValue(element, kAXPositionAttribute, &at) == kAXErrorSuccess
        && AXUIElementCopyAttributeValue(element, kAXSizeAttribute, &size) == kAXErrorSuccess
        && CFGetTypeID(at) == AXValueGetTypeID() && CFGetTypeID(size) == AXValueGetTypeID()
        && AXValueGetValue(at, kAXValueTypeCGPoint, &out->origin) && AXValueGetValue(size, kAXValueTypeCGSize, &out->size);
    if (at) CFRelease(at);
    if (size) CFRelease(size);
    return ok;
}

static NSString *title_of(AXUIElementRef element) {
    CFTypeRef title = NULL;
    if (AXUIElementCopyAttributeValue(element, kAXTitleAttribute, &title) != kAXErrorSuccess || !title) return nil;
    NSString *text = CFGetTypeID(title) == CFStringGetTypeID() ? [(__bridge NSString *)title copy] : nil;
    CFRelease(title);
    return text;
}

static BOOL is_true(AXUIElementRef element, CFStringRef name) {
    CFTypeRef value = NULL;
    BOOL yes = AXUIElementCopyAttributeValue(element, name, &value) == kAXErrorSuccess && value && CFGetTypeID(value) == CFBooleanGetTypeID() && CFBooleanGetValue(value);
    if (value) CFRelease(value);
    return yes;
}

enum plain { PLAIN, NOT_PLAIN, GONE, UNKNOWN };

/* Plain is one that is to be tiled: it can be moved and sized, and is there to see.
   A call that took too long says nothing of the window. */
static enum plain plainness(AXUIElementRef element) {
    CFTypeRef kind = NULL;
    Boolean moves = false, sizes = false;
    AXError e = AXUIElementCopyAttributeValue(element, kAXSubroleAttribute, &kind);
    BOOL standard = kind && CFEqual(kind, kAXStandardWindowSubrole);
    if (kind) CFRelease(kind);
    if (e == kAXErrorInvalidUIElement) return GONE;
    if (e == kAXErrorCannotComplete || e == kAXErrorAPIDisabled) return UNKNOWN;
    if (!standard) return NOT_PLAIN;
    if (AXUIElementIsAttributeSettable(element, kAXPositionAttribute, &moves) != kAXErrorSuccess || AXUIElementIsAttributeSettable(element, kAXSizeAttribute, &sizes) != kAXErrorSuccess) return UNKNOWN;
    return moves && sizes && !is_true(element, kAXMinimizedAttribute) && !is_true(element, CFSTR("AXFullScreen")) ? PLAIN : NOT_PLAIN;
}

static BOOL tell_frame(int32_t kind, SmacWindow *w, int32_t flag) {
    CGRect r;
    uint64_t done;
    os_unfair_lock_lock(&lock);
    BOOL stale = w.waits || w.gone;
    done = w.done;
    os_unfair_lock_unlock(&lock);
    if ((stale && kind == SMAC_FRAMED) || !frame_of(w.element, &r)) return NO;
    tell((struct smac_event){.kind = kind, .window = w.number, .number = done, .x = (int32_t)lround(r.origin.x), .y = (int32_t)lround(r.origin.y), .w = (int32_t)lround(r.size.width), .h = (int32_t)lround(r.size.height), .flag = flag});
    return YES;
}

/* ---- the windows of one program; all of this on its queue ---- */

/* Two elements of one window are equal, so no private call is needed to tell windows apart. */
static SmacWindow *known(SmacApp *app, AXUIElementRef element) {
    for (SmacWindow *w in app.windows) if (CFEqual(w.element, element)) return w;
    return nil;
}

static void forget(SmacApp *app, SmacWindow *w) {
    os_unfair_lock_lock(&lock);
    w.gone = YES;
    [windows removeObjectForKey:@(w.number)];
    [owners removeObjectForKey:@(w.number)];
    os_unfair_lock_unlock(&lock);
    [app.windows removeObject:w];
    tell_kind(SMAC_CLOSED, w.number);
}

/* Not to be tiled for now. It keeps its number, and can still be moved back to where it is seen. */
static void set_aside(SmacWindow *w) {
    if (w.aside) return;
    w.aside = YES;
    tell((struct smac_event){.kind = SMAC_CLOSED, .window = w.number, .flag = 1});
}

static uint64_t focused_in(SmacApp *app) {
    CFTypeRef element = NULL;
    uint64_t number = 0;
    if (AXUIElementCopyAttributeValue(app.element, kAXFocusedWindowAttribute, &element) == kAXErrorSuccess && element) {
        SmacWindow *w = known(app, element);
        if (w && !w.aside) number = w.number;
        CFRelease(element);
    }
    return number;
}

static void look(SmacApp *app) {
    if (app.gone || !app.ready) return;
    if (is_true(app.element, kAXHiddenAttribute)) {
        for (SmacWindow *w in app.windows) set_aside(w);
        return;
    }
    CFTypeRef list = NULL;
    if (AXUIElementCopyAttributeValue(app.element, kAXWindowsAttribute, &list) != kAXErrorSuccess || !list) return;
    CFTypeRef keyboard = NULL;
    AXUIElementCopyAttributeValue(app.element, kAXFocusedWindowAttribute, &keyboard);
    BOOL front = is_true(app.element, kAXFrontmostAttribute);
    for (SmacWindow *w in [app.windows copy]) {
        enum plain is = plainness(w.element);
        if (is == GONE) forget(app, w);
        else if (is == NOT_PLAIN) set_aside(w);
        else if (is == PLAIN && w.aside && tell_frame(SMAC_OPENED, w, front && keyboard && CFEqual(keyboard, w.element))) w.aside = NO;
    }
    for (id each in (__bridge NSArray *)list) {
        AXUIElementRef element = (__bridge AXUIElementRef)each;
        AXUIElementSetMessagingTimeout(element, PATIENCE);
        CGRect there;
        if (known(app, element) || plainness(element) != PLAIN || !frame_of(element, &there)) continue;
        SmacWindow *w = [SmacWindow new];
        w.element = (AXUIElementRef)CFRetain(element);
        w.title = title_of(element);
        os_unfair_lock_lock(&lock);
        w.number = ++last_window;
        windows[@(w.number)] = w;
        owners[@(w.number)] = app;
        os_unfair_lock_unlock(&lock);
        [app.windows addObject:w];
        for (id name in @[ (__bridge id)kAXUIElementDestroyedNotification, (__bridge id)kAXMovedNotification, (__bridge id)kAXResizedNotification, (__bridge id)kAXTitleChangedNotification ])
            AXObserverAddNotification(app.observer, element, (__bridge CFStringRef)name, (void *)(intptr_t)app.pid);
        /* Without a frame it is not told of now, but the next time we look. */
        if (!tell_frame(SMAC_OPENED, w, front && keyboard && CFEqual(keyboard, element))) w.aside = YES;
    }
    if (keyboard) CFRelease(keyboard);
    CFRelease(list);
}

/* Who has the keyboard, asked on the program's queue so that it comes after the windows it speaks of. */
static void tell_focus(SmacApp *app) {
    if (app.gone || !app.ready || !is_true(app.element, kAXFrontmostAttribute)) return;
    uint64_t number = focused_in(app);
    if (!number) {
        look(app);
        number = focused_in(app);
    }
    tell_kind(number ? SMAC_FOCUSED : SMAC_AWAY, number);
}

static void heard(AXObserverRef observer, AXUIElementRef element, CFStringRef name, void *pid) {
    (void)observer;
    SmacApp *app = apps[@((pid_t)(intptr_t)pid)];
    if (!app) return;
    id held = (__bridge id)element;
    BOOL moved = CFEqual(name, kAXMovedNotification) || CFEqual(name, kAXResizedNotification);
    BOOL focus = CFEqual(name, kAXFocusedWindowChangedNotification) || CFEqual(name, kAXMainWindowChangedNotification) || CFEqual(name, kAXApplicationActivatedNotification);
    BOOL title = CFEqual(name, kAXTitleChangedNotification);
    dispatch_async(app.queue, ^{
        if (title) {
            SmacWindow *w = known(app, (__bridge AXUIElementRef)held);
            NSString *now = w ? title_of(w.element) : nil;
            if (!now) return;
            os_unfair_lock_lock(&lock);
            w.title = now;
            os_unfair_lock_unlock(&lock);
            tell_kind(SMAC_TITLE, w.number);
            return;
        }
        if (moved) {
            SmacWindow *w = known(app, (__bridge AXUIElementRef)held);
            /* While an order is carried out its own end tells where the window is. */
            if (w && !w.busy) tell_frame(SMAC_FRAMED, w, 0);
            return;
        }
        if (focus) tell_focus(app);
        else look(app);
    });
}

static void detach(pid_t pid);
static void listen_to(SmacApp *app, int tries);

static void attach(NSRunningApplication *running, int tries) {
    NSString *bundle = running.bundleIdentifier;
    pid_t pid = running.processIdentifier;
    if (apps[@(pid)] || running.terminated || pid == getpid()) return;
    if (chosen.count ? !bundle || ![chosen containsObject:bundle] : running.activationPolicy != NSApplicationActivationPolicyRegular) return;
    AXObserverRef observer = NULL;
    if (AXObserverCreate(pid, heard, &observer) != kAXErrorSuccess) return;
    SmacApp *app = [SmacApp new];
    app.pid = pid;
    app.element = AXUIElementCreateApplication(pid);
    app.observer = observer;
    app.windows = [NSMutableArray new];
    app.queue = dispatch_queue_create("scoot.app", dispatch_queue_attr_make_with_qos_class(DISPATCH_QUEUE_SERIAL, QOS_CLASS_USER_INTERACTIVE, 0));
    AXUIElementSetMessagingTimeout(app.element, PATIENCE);
    apps[@(pid)] = app;
    CFRunLoopAddSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(observer), kCFRunLoopCommonModes);
    dispatch_async(app.queue, ^{ listen_to(app, tries); });
}

/* On the program's queue. Until this is through, nothing is known of its windows. */
static void listen_to(SmacApp *app, int tries) {
    if (app.gone || app.ready) return;
    AXError e = kAXErrorSuccess;
    for (id name in @[ (__bridge id)kAXWindowCreatedNotification, (__bridge id)kAXFocusedWindowChangedNotification, (__bridge id)kAXMainWindowChangedNotification, (__bridge id)kAXApplicationActivatedNotification, (__bridge id)kAXApplicationHiddenNotification, (__bridge id)kAXApplicationShownNotification, (__bridge id)kAXWindowMiniaturizedNotification, (__bridge id)kAXWindowDeminiaturizedNotification ]) {
        AXError one = AXObserverAddNotification(app.observer, app.element, (__bridge CFStringRef)name, (void *)(intptr_t)app.pid);
        if (one == kAXErrorCannotComplete || one == kAXErrorAPIDisabled) {
            e = one;
            break;
        }
    }
    if (e == kAXErrorCannotComplete && tries > 0) {
        /* A program that has only just started does not answer yet. */
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 300 * NSEC_PER_MSEC), app.queue, ^{ listen_to(app, tries - 1); });
        return;
    }
    if (e != kAXErrorSuccess) {
        /* Not allowed, or not for now. It is tried again when the user goes to that program. */
        dispatch_async(dispatch_get_main_queue(), ^{
            if (apps[@(app.pid)] == app) detach(app.pid);
            if (NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier == app.pid) tell_kind(SMAC_AWAY, 0);
        });
        return;
    }
    app.ready = YES;
    look(app);
    tell_focus(app);
}

static void detach(pid_t pid) {
    SmacApp *app = apps[@(pid)];
    if (!app) return;
    [apps removeObjectForKey:@(pid)];
    CFRunLoopRemoveSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(app.observer), kCFRunLoopCommonModes);
    dispatch_async(app.queue, ^{
        app.gone = YES;
        for (SmacWindow *w in [app.windows copy]) forget(app, w);
    });
}

/* ---- orders ---- */

static void set_point(AXUIElementRef element, CGPoint p) {
    AXValueRef v = AXValueCreate(kAXValueTypeCGPoint, &p);
    AXUIElementSetAttributeValue(element, kAXPositionAttribute, v);
    CFRelease(v);
}

static void set_size(AXUIElementRef element, CGSize s) {
    AXValueRef v = AXValueCreate(kAXValueTypeCGSize, &s);
    AXUIElementSetAttributeValue(element, kAXSizeAttribute, v);
    CFRelease(v);
}

static void carry_out(SmacApp *app, SmacWindow *w) {
    for (;;) {
        CGRect want;
        BOOL resize;
        uint64_t order;
        os_unfair_lock_lock(&lock);
        if (!w.waits || w.gone) {
            w.busy = NO;
            os_unfair_lock_unlock(&lock);
            break;
        }
        want = w.want;
        resize = w.resize;
        order = w.order;
        w.waits = NO;
        w.resize = NO;
        os_unfair_lock_unlock(&lock);
        /* The place first: a window grows no further than its screen's edge. */
        set_point(w.element, want.origin);
        if (resize) {
            /* With this on, which screen readers and some tools set, programs slide to their new size. */
            BOOL slides = is_true(app.element, CFSTR("AXEnhancedUserInterface"));
            if (slides) AXUIElementSetAttributeValue(app.element, CFSTR("AXEnhancedUserInterface"), kCFBooleanFalse);
            set_size(w.element, want.size);
            if (slides) AXUIElementSetAttributeValue(app.element, CFSTR("AXEnhancedUserInterface"), kCFBooleanTrue);
            CGRect is;
            if (frame_of(w.element, &is) && (fabs(is.origin.x - want.origin.x) > 1 || fabs(is.origin.y - want.origin.y) > 1)) set_point(w.element, want.origin);
        }
        os_unfair_lock_lock(&lock);
        w.done = order;
        os_unfair_lock_unlock(&lock);
    }
    tell_frame(SMAC_FRAMED, w, 0);
}

void smac_place(uint64_t window, int32_t x, int32_t y, int32_t width, int32_t height, int32_t resize, uint64_t number) {
    os_unfair_lock_lock(&lock);
    SmacWindow *w = windows[@(window)];
    SmacApp *app = owners[@(window)];
    BOOL start = NO;
    if (w) {
        w.want = CGRectMake(x, y, width, height);
        /* A size that was asked for and not yet begun is still to be set. */
        w.resize = w.resize || resize;
        w.order = number;
        w.waits = YES;
        start = !w.busy;
        w.busy = YES;
    }
    os_unfair_lock_unlock(&lock);
    if (start) dispatch_group_async(work, app.queue, ^{ carry_out(app, w); });
}

/* Takes what is typed while no window is shown, as a launcher's field does: the program in front stays there. */
@interface SmacQuiet : NSPanel
@end
@implementation SmacQuiet
- (BOOL)canBecomeKeyWindow { return YES; }
- (void)keyDown:(NSEvent *)event { (void)event; }
@end
static SmacQuiet *quiet;

static uint64_t next_turn(void) {
    os_unfair_lock_lock(&lock);
    uint64_t turn = ++keyboard_turn;
    os_unfair_lock_unlock(&lock);
    return turn;
}

static BOOL is_turn(uint64_t turn) {
    os_unfair_lock_lock(&lock);
    BOOL yes = turn == keyboard_turn;
    os_unfair_lock_unlock(&lock);
    return yes;
}

void smac_focus_none(void) {
    @autoreleasepool {
        next_turn();
        if (!quiet) {
            quiet = [[SmacQuiet alloc] initWithContentRect:NSMakeRect(0, 0, 1, 1) styleMask:NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel backing:NSBackingStoreBuffered defer:NO];
            quiet.alphaValue = 0;
            quiet.ignoresMouseEvents = YES;
            quiet.releasedWhenClosed = NO;
            quiet.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces | NSWindowCollectionBehaviorIgnoresCycle;
        }
        [quiet makeKeyAndOrderFront:nil];
        tell_kind(SMAC_AWAY, 0);
    }
}

void smac_focus(uint64_t window) {
    @autoreleasepool {
        [quiet orderOut:nil];
        uint64_t turn = next_turn();
        os_unfair_lock_lock(&lock);
        SmacWindow *w = windows[@(window)];
        SmacApp *app = owners[@(window)];
        os_unfair_lock_unlock(&lock);
        if (!w) return;
        dispatch_group_async(work, app.queue, ^{
            if (!is_turn(turn)) return;
            AXUIElementSetAttributeValue(w.element, kAXMainAttribute, kCFBooleanTrue);
            AXUIElementPerformAction(w.element, kAXRaiseAction);
            if (!is_turn(turn)) return;
            if (AXUIElementSetAttributeValue(app.element, kAXFrontmostAttribute, kCFBooleanTrue) != kAXErrorSuccess)
                dispatch_async(dispatch_get_main_queue(), ^{ if (is_turn(turn)) [[NSRunningApplication runningApplicationWithProcessIdentifier:app.pid] activateWithOptions:0]; });
            /* No notification comes when it had it already. */
            tell_focus(app);
        });
    }
}

int32_t smac_settle(int32_t wait_ms) { return dispatch_group_wait(work, dispatch_time(DISPATCH_TIME_NOW, (int64_t)wait_ms * NSEC_PER_MSEC)) == 0; }

/* ---- the system ---- */

int32_t smac_allowed(const char *bundle, int32_t ask) {
    @autoreleasepool {
        NSMutableDictionary *how = [NSMutableDictionary dictionaryWithObject:@(ask != 0) forKey:(__bridge id)kAXTrustedCheckOptionPrompt];
        /* macOS 27.3 can allow one program at a time. Older ones have not got the word. */
        CFStringRef *one = dlsym(RTLD_DEFAULT, "kAXTrustedCheckOptionTargetBundleIdentifier");
        if (*bundle && one) how[(__bridge id)*one] = @(bundle);
        return AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)how);
    }
}

static OSStatus pressed(EventHandlerCallRef next, EventRef event, void *data) {
    (void)next, (void)data;
    EventHotKeyID key;
    if (GetEventParameter(event, kEventParamDirectObject, typeEventHotKeyID, NULL, sizeof key, NULL, &key) != noErr) return eventNotHandledErr;
    tell((struct smac_event){.kind = SMAC_KEY, .number = key.id});
    return noErr;
}

/* Control and option: of the two that need no permission, a pair that programs leave free. */
int32_t smac_key(uint32_t code, int32_t shift, uint32_t number) {
    EventHotKeyRef ref;
    return RegisterEventHotKey(code, controlKey | optionKey | (shift ? shiftKey : 0), (EventHotKeyID){'scot', number}, GetApplicationEventTarget(), 0, &ref) == noErr;
}

int32_t smac_hand(void) { @autoreleasepool { return NSEvent.pressedMouseButtons != 0; } }

int32_t smac_screens(struct smac_screen *out, size_t room) {
    @autoreleasepool {
        NSArray<NSScreen *> *all = NSScreen.screens;
        if (!all.count) return 0;
        /* AppKit counts from the bottom of the main screen, Accessibility from its top. */
        CGFloat top = NSMaxY(all[0].frame);
        size_t n = 0;
        for (NSScreen *s in all) {
            if (n == room) break;
            NSRect f = s.frame, u = s.visibleFrame;
            out[n++] = (struct smac_screen){[s.deviceDescription[@"NSScreenNumber"] unsignedLongLongValue], (int32_t)f.origin.x, (int32_t)(top - NSMaxY(f)), (int32_t)f.size.width, (int32_t)f.size.height, (int32_t)u.origin.x, (int32_t)(top - NSMaxY(u)), (int32_t)u.size.width, (int32_t)u.size.height};
        }
        return (int32_t)n;
    }
}

void smac_choose(const char *bundle) { @autoreleasepool { [chosen addObject:@(bundle)]; } }

void smac_watch(void) { @autoreleasepool { for (NSRunningApplication *a in NSWorkspace.sharedWorkspace.runningApplications) attach(a, 20); } }

static void hear_signal(int number) {
    signal(number, SIG_IGN);
    static NSMutableArray *kept;
    if (!kept) kept = [NSMutableArray new];
    dispatch_source_t s = dispatch_source_create(DISPATCH_SOURCE_TYPE_SIGNAL, number, 0, dispatch_get_main_queue());
    dispatch_source_set_event_handler(s, ^{ tell_kind(SMAC_QUIT, 0); });
    dispatch_resume(s);
    [kept addObject:s];
}

/* Commands on standard input, one a line: for scripts and agents. */
static void hear_lines(void) {
    static dispatch_source_t s;
    static NSMutableData *have;
    have = [NSMutableData new];
    s = dispatch_source_create(DISPATCH_SOURCE_TYPE_READ, 0, 0, dispatch_get_main_queue());
    dispatch_source_set_event_handler(s, ^{
        char part[1024];
        ssize_t n = read(0, part, sizeof part);
        if (n <= 0 || have.length > 65536) { dispatch_source_cancel(s); return; }
        [have appendBytes:part length:(NSUInteger)n];
        for (;;) {
            const char *end = memchr(have.bytes, '\n', have.length);
            if (!end) break;
            NSUInteger length = (NSUInteger)(end - (const char *)have.bytes);
            NSString *line = [[NSString alloc] initWithBytes:have.bytes length:length encoding:NSUTF8StringEncoding];
            [have replaceBytesInRange:NSMakeRange(0, length + 1) withBytes:NULL length:0];
            if (!line) continue;
            [lines addObject:line];
            tell_kind(SMAC_LINE, 0);
        }
    });
    dispatch_resume(s);
}

int32_t smac_line(uint8_t *out, size_t room) {
    @autoreleasepool {
        if (!lines.count) return -1;
        NSData *text = [lines[0] dataUsingEncoding:NSUTF8StringEncoding];
        [lines removeObjectAtIndex:0];
        if (text.length > room) return 0;
        memcpy(out, text.bytes, text.length);
        return (int32_t)text.length;
    }
}

int32_t smac_title(uint64_t window, uint8_t *out, size_t room) {
    @autoreleasepool {
        os_unfair_lock_lock(&lock);
        NSData *text = [windows[@(window)].title dataUsingEncoding:NSUTF8StringEncoding];
        os_unfair_lock_unlock(&lock);
        if (!text || text.length > room) return 0;
        memcpy(out, text.bytes, text.length);
        return (int32_t)text.length;
    }
}

int32_t smac_bundle(uint64_t window, uint8_t *out, size_t room) {
    @autoreleasepool {
        os_unfair_lock_lock(&lock);
        SmacApp *app = owners[@(window)];
        os_unfair_lock_unlock(&lock);
        NSData *text = [[NSRunningApplication runningApplicationWithProcessIdentifier:app ? app.pid : -1].bundleIdentifier dataUsingEncoding:NSUTF8StringEncoding];
        if (!text || text.length > room) return 0;
        memcpy(out, text.bytes, text.length);
        return (int32_t)text.length;
    }
}

/* To quit by the Dock, by a script or by logging out: as by Control-C, so that no window stays hidden.
   AppKit's own answer would end the program on the spot. */
@interface SmacQuit : NSObject
@end
@implementation SmacQuit
- (void)quit:(NSAppleEventDescriptor *)event reply:(NSAppleEventDescriptor *)reply {
    (void)event, (void)reply;
    tell_kind(SMAC_QUIT, 0);
}
@end

int32_t smac_start(void) {
    /* Two at once would fight over the windows. */
    int only = open([NSSearchPathForDirectoriesInDomains(NSCachesDirectory, NSUserDomainMask, YES).firstObject stringByAppendingPathComponent:@"sh.scoot.mac.lock"].fileSystemRepresentation, O_CREAT | O_RDWR | O_CLOEXEC, 0600);
    if (only >= 0 && flock(only, LOCK_EX | LOCK_NB) != 0) return 0;
    news = [NSMutableArray new];
    apps = [NSMutableDictionary new];
    windows = [NSMutableDictionary new];
    owners = [NSMutableDictionary new];
    chosen = [NSMutableSet new];
    lines = [NSMutableArray new];
    work = dispatch_group_create();
    [NSApplication sharedApplication];
    NSApp.activationPolicy = NSApplicationActivationPolicyAccessory;
    [NSApp finishLaunching];
    static SmacQuit *quit;
    quit = [SmacQuit new];
    [NSAppleEventManager.sharedAppleEventManager setEventHandler:quit andSelector:@selector(quit:reply:) forEventClass:kCoreEventClass andEventID:kAEQuitApplication];
    NSNotificationCenter *center = NSWorkspace.sharedWorkspace.notificationCenter;
    NSOperationQueue *main = NSOperationQueue.mainQueue;
    [center addObserverForName:NSWorkspaceDidLaunchApplicationNotification object:nil queue:main usingBlock:^(NSNotification *n) { attach(n.userInfo[NSWorkspaceApplicationKey], 20); }];
    [center addObserverForName:NSWorkspaceDidTerminateApplicationNotification object:nil queue:main usingBlock:^(NSNotification *n) { detach([n.userInfo[NSWorkspaceApplicationKey] processIdentifier]); }];
    [center addObserverForName:NSWorkspaceDidActivateApplicationNotification object:nil queue:main usingBlock:^(NSNotification *n) {
        NSRunningApplication *front = n.userInfo[NSWorkspaceApplicationKey];
        attach(front, 2);
        SmacApp *app = apps[@(front.processIdentifier)];
        if (app) dispatch_async(app.queue, ^{
            if (app.ready) tell_focus(app);
            else tell_kind(SMAC_AWAY, 0);
        });
        else tell_kind(SMAC_AWAY, 0);
    }];
    for (NSNotificationName name in @[ NSWorkspaceActiveSpaceDidChangeNotification, NSWorkspaceDidWakeNotification ])
        [center addObserverForName:name object:nil queue:main usingBlock:^(NSNotification *n) {
            (void)n;
            for (SmacApp *app in apps.allValues) dispatch_async(app.queue, ^{ look(app); tell_focus(app); });
            tell_kind(SMAC_SCREENS, 0);
        }];
    [NSNotificationCenter.defaultCenter addObserverForName:NSApplicationDidChangeScreenParametersNotification object:nil queue:main usingBlock:^(NSNotification *n) {
        (void)n;
        tell_kind(SMAC_SCREENS, 0);
        /* Screens are right only about a second after the last of several such notes. */
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 1200 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{ tell_kind(SMAC_SCREENS, 0); });
    }];
    EventTypeSpec key = {kEventClassKeyboard, kEventHotKeyPressed};
    InstallEventHandler(GetApplicationEventTarget(), pressed, 1, &key, NULL, NULL);
    hear_signal(SIGINT);
    hear_signal(SIGTERM);
    hear_signal(SIGHUP);
    /* In the background of a terminal, reading what is typed there would stop us. */
    signal(SIGTTIN, SIG_IGN);
    hear_lines();
    return 1;
}

int32_t smac_next(struct smac_event *out, int32_t wait_ms) {
    @autoreleasepool {
        NSDate *until = wait_ms < 0 ? NSDate.distantFuture : [NSDate dateWithTimeIntervalSinceNow:wait_ms / 1000.0];
        for (;;) {
            os_unfair_lock_lock(&lock);
            NSValue *first = news.firstObject;
            if (first) [news removeObjectAtIndex:0];
            else woken = NO;
            os_unfair_lock_unlock(&lock);
            if (first) {
                [first getValue:out size:sizeof *out];
                return 1;
            }
            NSEvent *event = [NSApp nextEventMatchingMask:NSEventMaskAny untilDate:until inMode:NSDefaultRunLoopMode dequeue:YES];
            if (!event) return 0;
            [NSApp sendEvent:event];
        }
    }
}

/* ---- what scoot draws: windows of its own, which the mouse goes through ---- */

static NSWindow *overlay(NSWindowLevel level) {
    NSPanel *w = [[NSPanel alloc] initWithContentRect:NSMakeRect(0, 0, 10, 10) styleMask:NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel backing:NSBackingStoreBuffered defer:NO];
    w.opaque = NO;
    w.backgroundColor = NSColor.clearColor;
    w.hasShadow = NO;
    w.ignoresMouseEvents = YES;
    w.hidesOnDeactivate = NO;
    w.level = level;
    w.animationBehavior = NSWindowAnimationBehaviorNone;
    w.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces | NSWindowCollectionBehaviorStationary | NSWindowCollectionBehaviorIgnoresCycle;
    w.contentView.wantsLayer = YES;
    return w;
}

static NSRect flipped(int32_t x, int32_t y, int32_t w, int32_t h) { return NSMakeRect(x, NSMaxY(NSScreen.screens.firstObject.frame) - y - h, w, h); }

/* Afterglow's gold and charcoal. */
static NSColor *gold(void) { return [NSColor colorWithSRGBRed:0xf2 / 255.0 green:0xb3 / 255.0 blue:0x5c / 255.0 alpha:1]; }
static NSColor *charcoal(void) { return [NSColor colorWithSRGBRed:0x15 / 255.0 green:0x13 / 255.0 blue:0x1a / 255.0 alpha:0.94]; }

void smac_border(int32_t shown, int32_t x, int32_t y, int32_t w, int32_t h) {
    @autoreleasepool {
        static NSWindow *ring;
        if (!shown) { [ring orderOut:nil]; return; }
        const int32_t out = 4;
        if (!ring) {
            ring = overlay(NSFloatingWindowLevel);
            CALayer *l = ring.contentView.layer;
            l.borderWidth = 2;
            l.borderColor = gold().CGColor;
            l.cornerRadius = 18;
            l.cornerCurve = kCACornerCurveContinuous;
        }
        [ring setFrame:flipped(x - out, y - out, w + 2 * out, h + 2 * out) display:YES];
        [ring orderFrontRegardless];
    }
}

void smac_bar(int32_t shown, int32_t x, int32_t y, int32_t w, int32_t h, const char *left, const char *right) {
    @autoreleasepool {
        static NSWindow *bar;
        static NSTextField *ends[2];
        if (!shown) { [bar orderOut:nil]; return; }
        if (!bar) {
            bar = overlay(NSFloatingWindowLevel);
            bar.contentView.layer.backgroundColor = charcoal().CGColor;
            bar.contentView.layer.cornerRadius = 10;
            for (int i = 0; i < 2; i++) {
                ends[i] = [NSTextField labelWithString:@""];
                ends[i].font = [NSFont systemFontOfSize:12 weight:NSFontWeightMedium];
                ends[i].textColor = i ? [NSColor colorWithWhite:0.9 alpha:1] : gold();
                ends[i].alignment = i ? NSTextAlignmentRight : NSTextAlignmentLeft;
                ends[i].lineBreakMode = NSLineBreakByTruncatingTail;
                [bar.contentView addSubview:ends[i]];
            }
        }
        [bar setFrame:flipped(x, y, w, h) display:NO];
        for (int i = 0; i < 2; i++) {
            ends[i].stringValue = [NSString stringWithUTF8String:i ? right : left] ?: @"";
            ends[i].frame = NSMakeRect(i ? w / 2 : 12, (h - 16) / 2, w / 2 - 12, 16);
        }
        [bar orderFrontRegardless];
    }
}
