/* TEMPORARY, not for main: what Apple's private calls do on this Mac to a window of another program. */
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#include <dlfcn.h>
static void *sym(const char *n) { void *p = dlsym(RTLD_DEFAULT, n); printf("%-44s %s\n", n, p ? "there" : "MISSING"); return p; }
static CGRect at(uint32_t wid) {
    NSArray *a = CFBridgingRelease(CGWindowListCopyWindowInfo(kCGWindowListOptionIncludingWindow, wid));
    CGRect r = CGRectZero; if (a.count) CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)a[0][(__bridge id)kCGWindowBounds], &r);
    if (a.count) printf("   alpha %g layer %d ", [a[0][(__bridge id)kCGWindowAlpha] doubleValue], [a[0][(__bridge id)kCGWindowLayer] intValue]);
    printf("   at %g %g %g %g\n", r.origin.x, r.origin.y, r.size.width, r.size.height); return r;
}
int main(int c, char **v) { @autoreleasepool {
    pid_t pid = atoi(v[1]); setbuf(stdout, NULL);
    dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_LAZY);
    AXError (*get)(AXUIElementRef, uint32_t *) = sym("_AXUIElementGetWindow");
    int (*main_c)(void) = sym("SLSMainConnectionID");
    CGError (*move)(int, uint32_t, CGPoint *) = sym("SLSMoveWindow");
    CGError (*alpha)(int, uint32_t, float) = sym("SLSSetWindowAlpha");
    CGError (*order)(int, uint32_t, int, uint32_t) = sym("SLSOrderWindow");
    CGError (*level)(int, uint32_t, int) = sym("SLSSetWindowLevel");
    CFArrayRef (*spaces)(int, int, CFArrayRef) = sym("SLSCopySpacesForWindows");
    CFArrayRef (*managed)(int) = sym("SLSCopyManagedDisplaySpaces");
    CGError (*corner)(int, uint32_t, void *) = sym("SLSSetWindowTransform"); (void)corner;
    sym("SLSRegisterNotifyProc"); sym("SLSRequestNotificationsForWindows"); sym("SLSNewWindow"); sym("_SLPSSetFrontProcessWithOptions"); sym("SLPSPostEventRecordTo");
    size_t (*len)(void) = sym("SLSEventRecordLength"); (void)len;
    sym("SLSMoveWindowsToManagedSpace"); sym("SLSManagedDisplaySetCurrentSpace"); sym("SLSWindowIteratorGetCornerRadii"); sym("SLSHWCaptureWindowList");
    AXUIElementRef app = AXUIElementCreateApplication(pid); CFTypeRef list = NULL;
    AXUIElementCopyAttributeValue(app, kAXWindowsAttribute, &list); if (!list || !CFArrayGetCount(list)) { puts("no window"); return 1; }
    uint32_t wid = 0; if (get) printf("GetWindow: %d", get((AXUIElementRef)CFArrayGetValueAtIndex(list, 0), &wid)); printf(" -> %u\n", wid);
    at(wid); int cid = main_c ? main_c() : 0; printf("connection %d\n", cid);
    if (!wid || !cid) return 1;
    CGPoint p = {321, 222}; if (move) printf("SLSMoveWindow %d\n", move(cid, wid, &p)); usleep(200000); at(wid);
    if (alpha) printf("SLSSetWindowAlpha %d\n", alpha(cid, wid, 0.5f)); usleep(200000); at(wid);
    if (level) printf("SLSSetWindowLevel %d\n", level(cid, wid, 5)); usleep(200000); at(wid);
    if (order) printf("SLSOrderWindow out %d\n", order(cid, wid, 0, 0)); usleep(200000); at(wid);
    if (spaces) NSLog(@"spaces of it %@", CFBridgingRelease(spaces(cid, 7, (__bridge CFArrayRef)@[ @(wid) ])));
    if (managed) NSLog(@"managed %@", CFBridgingRelease(managed(cid)));
    void *mr = dlopen("/System/Library/PrivateFrameworks/MediaRemote.framework/MediaRemote", RTLD_LAZY); printf("MediaRemote %s\n", mr ? "there" : "missing");
} return 0; }
