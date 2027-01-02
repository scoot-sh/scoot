/* For live.py. `hands panes NAME COUNT [SMALLEST]` is a program with that many windows. `hands seen`
   says what the window server shows, and where, front to back: not what the programs say. */
#import <AppKit/AppKit.h>

static int panes(NSString *name, int count, int smallest) {
    [NSApplication sharedApplication];
    NSApp.activationPolicy = NSApplicationActivationPolicyRegular;
    static NSMutableArray *kept;
    kept = [NSMutableArray new];
    for (int i = 0; i < count; i++) {
        NSWindow *w = [[NSWindow alloc] initWithContentRect:NSMakeRect(100 + 40 * i, 200 + 30 * i, 420, 300) styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskResizable | NSWindowStyleMaskMiniaturizable backing:NSBackingStoreBuffered defer:NO];
        w.releasedWhenClosed = NO;
        w.title = [NSString stringWithFormat:@"%@%d", name, i + 1];
        if (smallest) w.contentMinSize = NSMakeSize(smallest, 100);
        NSTextField *t = [NSTextField labelWithString:w.title];
        t.font = [NSFont systemFontOfSize:48];
        t.frame = NSMakeRect(20, 20, 300, 60);
        [w.contentView addSubview:t];
        [w makeKeyAndOrderFront:nil];
        [kept addObject:w];
    }
    dispatch_source_t in = dispatch_source_create(DISPATCH_SOURCE_TYPE_READ, 0, 0, dispatch_get_main_queue());
    dispatch_source_set_event_handler(in, ^{
        char c[64];
        ssize_t n = read(0, c, sizeof c);
        if (n <= 0) exit(0);
        /* c: closes its last window. m and u: its first goes to the Dock and comes back. */
        if (c[0] == 'c') { [kept.lastObject close]; [kept removeLastObject]; }
        if (c[0] == 'm') [kept[0] miniaturize:nil];
        if (c[0] == 'u') [kept[0] deminiaturize:nil];
        /* h and s: all of them hidden, and shown. */
        if (c[0] == 'h') [NSApp hide:nil];
        if (c[0] == 's') [NSApp unhideWithoutActivation];
    });
    dispatch_resume(in);
    [NSApp activateIgnoringOtherApps:YES];
    [NSApp run];
    return 0;
}

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc > 3 && !strcmp(argv[1], "panes")) return panes(@(argv[2]), atoi(argv[3]), argc > 4 ? atoi(argv[4]) : 0);
        NSArray *all = CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID));
        for (NSDictionary *w in all) {
            NSDictionary *b = w[(__bridge id)kCGWindowBounds];
            printf("%d\t%d\t%s\t%d %d %d %d\n", [w[(__bridge id)kCGWindowOwnerPID] intValue], [w[(__bridge id)kCGWindowLayer] intValue], [w[(__bridge id)kCGWindowName] UTF8String] ?: "", [b[@"X"] intValue], [b[@"Y"] intValue], [b[@"Width"] intValue], [b[@"Height"] intValue]);
        }
        NSScreen *s = NSScreen.screens[0];
        printf("screen\t%g %g\t%g %g %g %g\tfront %d\n", s.frame.size.width, s.frame.size.height, s.visibleFrame.origin.x, s.frame.size.height - NSMaxY(s.visibleFrame), s.visibleFrame.size.width, s.visibleFrame.size.height, NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier);
    }
    return 0;
}
