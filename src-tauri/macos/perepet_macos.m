#import <Cocoa/Cocoa.h>
#import <CoreGraphics/CoreGraphics.h>
#include <fcntl.h>
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/file.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

typedef struct {
    int64_t window_id;
    int32_t left;
    int32_t top;
    int32_t right;
    int32_t bottom;
} MacWindowRect;

// Rust callbacks implemented in src-tauri/src/native_engine/macos_pet.rs
extern void perepet_on_mac_ready(void);
extern void perepet_on_mac_tick(void);
extern void perepet_on_mac_update_event(void);
extern void perepet_on_mac_show_pets(void);
extern void perepet_on_mac_mouse_down(int32_t win_id, double lx, double ly, double sx, double sy);
extern void perepet_on_mac_mouse_drag(int32_t win_id, double sx, double sy);
extern void perepet_on_mac_mouse_up(int32_t win_id, double lx, double ly, double sx, double sy);
extern void perepet_on_mac_mouse_move(int32_t win_id, double lx, double ly);
extern void perepet_on_mac_mouse_exit(int32_t win_id);
extern void perepet_on_mac_right_click(int32_t win_id, double lx, double ly);
extern void perepet_on_mac_escape(int32_t win_id);
extern void perepet_on_mac_resign_key(int32_t win_id);
extern void perepet_on_mac_backing_changed(int32_t win_id, double scale);
extern void perepet_on_mac_aim_move(double sx, double sy);
extern void perepet_on_mac_aim_down(double sx, double sy);
extern void perepet_on_mac_aim_up(double sx, double sy);
extern void perepet_on_mac_aim_cancel(void);
extern void perepet_on_mac_menu_needs_update(void);
extern void perepet_on_mac_tray_command(int32_t cmd_id);

static CGFloat primary_screen_height(void) {
    NSArray<NSScreen *> *screens = [NSScreen screens];
    if (screens.count > 0) {
        return screens[0].frame.size.height;
    }
    return 900.0;
}

static NSRect topdown_to_cocoa(double x, double y, double w, double h) {
    CGFloat ph = primary_screen_height();
    return NSMakeRect(x, ph - (y + h), w, h);
}

static void cocoa_point_to_topdown(NSPoint pt, double *out_x, double *out_y) {
    CGFloat ph = primary_screen_height();
    if (out_x) *out_x = pt.x;
    if (out_y) *out_y = ph - pt.y;
}

static void screen_cursor_topdown(double *out_x, double *out_y) {
    NSPoint loc = [NSEvent mouseLocation];
    cocoa_point_to_topdown(loc, out_x, out_y);
}

// ============================================================================
// Transparent Borderless Floating Panel + Pixel-Accurate Hit-Testing View
// ============================================================================

@interface PerepetView : NSView
@property (nonatomic, assign) int32_t winId;
@property (nonatomic, assign) BOOL clickThrough;
@property (nonatomic, strong) NSMutableData *pixelData;
@property (nonatomic, assign) int32_t pixW;
@property (nonatomic, assign) int32_t pixH;
@property (nonatomic, strong) NSTrackingArea *trackingAreaRef;
@end

@implementation PerepetView

- (BOOL)isOpaque {
    return NO;
}

- (BOOL)acceptsFirstResponder {
    return YES;
}

- (BOOL)acceptsFirstMouse:(NSEvent *)event {
    (void)event;
    return YES;
}

- (void)updateTrackingAreas {
    [super updateTrackingAreas];
    if (self.trackingAreaRef != nil) {
        [self removeTrackingArea:self.trackingAreaRef];
        self.trackingAreaRef = nil;
    }
    if (!self.clickThrough) {
        NSTrackingAreaOptions opts = NSTrackingMouseMoved |
                                     NSTrackingMouseEnteredAndExited |
                                     NSTrackingActiveAlways |
                                     NSTrackingInVisibleRect;
        self.trackingAreaRef = [[NSTrackingArea alloc] initWithRect:self.bounds
                                                            options:opts
                                                              owner:self
                                                           userInfo:nil];
        [self addTrackingArea:self.trackingAreaRef];
    }
}

- (NSView *)hitTest:(NSPoint)point {
    if (self.clickThrough || self.pixelData == nil || self.pixW <= 0 || self.pixH <= 0) {
        return nil;
    }
    NSPoint localPt = [self convertPoint:point fromView:self.superview];
    if (!NSPointInRect(localPt, self.bounds)) {
        return nil;
    }
    CGFloat bw = self.bounds.size.width;
    CGFloat bh = self.bounds.size.height;
    if (bw <= 0.0 || bh <= 0.0) {
        return nil;
    }
    int px = (int)floor((localPt.x / bw) * (CGFloat)self.pixW);
    int py = (int)floor(((bh - localPt.y) / bh) * (CGFloat)self.pixH);
    if (px < 0 || py < 0 || px >= self.pixW || py >= self.pixH) {
        return nil;
    }
    const uint8_t *bytes = (const uint8_t *)self.pixelData.bytes;
    size_t idx = ((size_t)py * (size_t)self.pixW + (size_t)px) * 4 + 3;
    if (idx < self.pixelData.length && bytes[idx] > 0) {
        return self;
    }
    return nil;
}

- (void)drawRect:(NSRect)dirtyRect {
    (void)dirtyRect;
    NSGraphicsContext *nsCtx = [NSGraphicsContext currentContext];
    if (!nsCtx) return;
    CGContextRef ctx = nsCtx.CGContext;
    CGContextClearRect(ctx, self.bounds);

    if (self.pixelData == nil || self.pixW <= 0 || self.pixH <= 0) {
        return;
    }
    size_t expected = (size_t)self.pixW * (size_t)self.pixH * 4;
    if (self.pixelData.length < expected) {
        return;
    }

    CGColorSpaceRef cs = CGColorSpaceCreateDeviceRGB();
    CGDataProviderRef provider = CGDataProviderCreateWithData(
        NULL, self.pixelData.bytes, expected, NULL);
    CGBitmapInfo info = (CGBitmapInfo)(kCGBitmapByteOrder32Little | kCGImageAlphaPremultipliedFirst);
    CGImageRef img = CGImageCreate(
        (size_t)self.pixW,
        (size_t)self.pixH,
        8,
        32,
        (size_t)self.pixW * 4,
        cs,
        info,
        provider,
        NULL,
        false,
        kCGRenderingIntentDefault);

    if (img != NULL) {
        CGContextSetInterpolationQuality(ctx, kCGInterpolationNone);
        CGContextDrawImage(ctx, self.bounds, img);
        CGImageRelease(img);
    }
    CGDataProviderRelease(provider);
    CGColorSpaceRelease(cs);
}

- (void)localPointFromEvent:(NSEvent *)event outX:(double *)lx outY:(double *)ly {
    NSPoint p = [self convertPoint:event.locationInWindow fromView:nil];
    *lx = p.x;
    *ly = self.bounds.size.height - p.y;
}

- (void)mouseDown:(NSEvent *)event {
    if (self.clickThrough) return;
    double lx = 0, ly = 0, sx = 0, sy = 0;
    [self localPointFromEvent:event outX:&lx outY:&ly];
    screen_cursor_topdown(&sx, &sy);
    perepet_on_mac_mouse_down(self.winId, lx, ly, sx, sy);
}

- (void)mouseDragged:(NSEvent *)event {
    (void)event;
    if (self.clickThrough) return;
    double sx = 0, sy = 0;
    screen_cursor_topdown(&sx, &sy);
    perepet_on_mac_mouse_drag(self.winId, sx, sy);
}

- (void)mouseUp:(NSEvent *)event {
    if (self.clickThrough) return;
    double lx = 0, ly = 0, sx = 0, sy = 0;
    [self localPointFromEvent:event outX:&lx outY:&ly];
    screen_cursor_topdown(&sx, &sy);
    perepet_on_mac_mouse_up(self.winId, lx, ly, sx, sy);
}

- (void)mouseMoved:(NSEvent *)event {
    if (self.clickThrough) return;
    double lx = 0, ly = 0;
    [self localPointFromEvent:event outX:&lx outY:&ly];
    perepet_on_mac_mouse_move(self.winId, lx, ly);
}

- (void)mouseExited:(NSEvent *)event {
    (void)event;
    if (self.clickThrough) return;
    perepet_on_mac_mouse_exit(self.winId);
}

- (void)rightMouseDown:(NSEvent *)event {
    (void)event;
    // Consume cleanly so rightMouseUp fires reliably without default system context menu.
}

- (void)rightMouseUp:(NSEvent *)event {
    if (self.clickThrough) return;
    double lx = 0, ly = 0;
    [self localPointFromEvent:event outX:&lx outY:&ly];
    perepet_on_mac_right_click(self.winId, lx, ly);
}

- (void)keyDown:(NSEvent *)event {
    if (event.keyCode == 53) { // Escape
        perepet_on_mac_escape(self.winId);
    }
}

@end

@interface PerepetPanel : NSPanel <NSWindowDelegate>
@property (nonatomic, assign) int32_t winId;
@property (nonatomic, assign) BOOL allowKey;
@end

@implementation PerepetPanel

- (BOOL)canBecomeKeyWindow {
    return self.allowKey;
}

- (BOOL)canBecomeMainWindow {
    return NO;
}

- (void)windowDidResignKey:(NSNotification *)notification {
    (void)notification;
    perepet_on_mac_resign_key(self.winId);
}

- (void)windowDidChangeBackingProperties:(NSNotification *)notification {
    (void)notification;
    perepet_on_mac_backing_changed(self.winId, self.backingScaleFactor);
}

@end

// ============================================================================
// Interactive Virtual-Screen Aim & Throw Capture Overlay
// ============================================================================

@interface PerepetAimView : NSView
@property (nonatomic, strong) NSTrackingArea *trackingAreaRef;
@end

@implementation PerepetAimView

- (BOOL)acceptsFirstResponder {
    return YES;
}

- (BOOL)acceptsFirstMouse:(NSEvent *)event {
    (void)event;
    return YES;
}

- (void)updateTrackingAreas {
    [super updateTrackingAreas];
    if (self.trackingAreaRef != nil) {
        [self removeTrackingArea:self.trackingAreaRef];
        self.trackingAreaRef = nil;
    }
    NSTrackingAreaOptions opts = NSTrackingMouseMoved |
                                 NSTrackingActiveAlways |
                                 NSTrackingInVisibleRect;
    self.trackingAreaRef = [[NSTrackingArea alloc] initWithRect:self.bounds
                                                        options:opts
                                                          owner:self
                                                       userInfo:nil];
    [self addTrackingArea:self.trackingAreaRef];
}

- (void)resetCursorRects {
    [self addCursorRect:self.bounds cursor:[NSCursor crosshairCursor]];
}

- (void)mouseMoved:(NSEvent *)event {
    (void)event;
    double sx = 0, sy = 0;
    screen_cursor_topdown(&sx, &sy);
    perepet_on_mac_aim_move(sx, sy);
}

- (void)mouseDown:(NSEvent *)event {
    (void)event;
    double sx = 0, sy = 0;
    screen_cursor_topdown(&sx, &sy);
    perepet_on_mac_aim_down(sx, sy);
}

- (void)mouseDragged:(NSEvent *)event {
    (void)event;
    double sx = 0, sy = 0;
    screen_cursor_topdown(&sx, &sy);
    perepet_on_mac_aim_move(sx, sy);
}

- (void)mouseUp:(NSEvent *)event {
    (void)event;
    double sx = 0, sy = 0;
    screen_cursor_topdown(&sx, &sy);
    perepet_on_mac_aim_up(sx, sy);
}

- (void)rightMouseDown:(NSEvent *)event {
    (void)event;
}

- (void)rightMouseUp:(NSEvent *)event {
    (void)event;
    perepet_on_mac_aim_cancel();
}

- (void)keyDown:(NSEvent *)event {
    if (event.keyCode == 53) {
        perepet_on_mac_aim_cancel();
    }
}

@end

@interface PerepetAimPanel : NSPanel <NSWindowDelegate>
@end

@implementation PerepetAimPanel

- (BOOL)canBecomeKeyWindow {
    return YES;
}

- (BOOL)canBecomeMainWindow {
    return NO;
}

- (void)windowDidResignKey:(NSNotification *)notification {
    (void)notification;
    perepet_on_mac_aim_cancel();
}

@end

// ============================================================================
// Global App Delegate, Timer & Menu Bar Status Item
// ============================================================================

static NSMutableDictionary<NSNumber *, PerepetPanel *> *g_windows = nil;
static int32_t g_next_win_id = 1;
static NSTimer *g_tick_timer = nil;
static PerepetAimPanel *g_aim_panel = nil;
static NSStatusItem *g_status_item = nil;
static NSMenu *g_status_menu = nil;
static int g_lock_fd = -1;

// Dynamic Menu Bar items refreshed before opening
static NSMenuItem *g_mi_toggle_vis = nil;
static NSMutableArray<NSMenuItem *> *g_mi_counts = nil;
static NSMenuItem *g_mi_size_xs = nil;
static NSMenuItem *g_mi_size_s = nil;
static NSMenuItem *g_mi_size_m = nil;
static NSMenuItem *g_mi_size_l = nil;
static NSMenuItem *g_mi_autostart = nil;
static NSMenuItem *g_mi_sfx = nil;
static NSMenuItem *g_mi_typing = nil;
static NSMenuItem *g_mi_focus_root = nil;
static NSMenuItem *g_mi_focus_status = nil;
static NSMenuItem *g_mi_update = nil;
static NSSound *g_active_sound = nil;

@interface PerepetAppDelegate : NSObject <NSApplicationDelegate, NSMenuDelegate>
@end

@implementation PerepetAppDelegate

- (void)applicationDidFinishLaunching:(NSNotification *)notification {
    (void)notification;
    g_windows = [NSMutableDictionary dictionary];

    [[NSDistributedNotificationCenter defaultCenter]
        addObserver:self
           selector:@selector(onShowPetsNotification:)
               name:@"com.koorstudio.perepet.show"
             object:nil];

    perepet_on_mac_ready();
}

- (void)onShowPetsNotification:(NSNotification *)note {
    (void)note;
    dispatch_async(dispatch_get_main_queue(), ^{
        perepet_on_mac_show_pets();
    });
}

- (void)onTickTimer:(NSTimer *)timer {
    (void)timer;
    perepet_on_mac_tick();
}

- (void)menuNeedsUpdate:(NSMenu *)menu {
    (void)menu;
    perepet_on_mac_menu_needs_update();
}

- (void)onMenuCommand:(NSMenuItem *)sender {
    perepet_on_mac_tray_command((int32_t)sender.tag);
}

@end

static PerepetAppDelegate *g_delegate = nil;

// ============================================================================
// C FFI Functions Called by Rust
// ============================================================================

bool perepet_mac_acquire_single_instance(bool retry_for_update) {
    const char *home = getenv("HOME");
    if (!home) return true;

    NSString *dir = [NSString stringWithFormat:@"%s/Library/Application Support/Perepet", home];
    [[NSFileManager defaultManager] createDirectoryAtPath:dir
                              withIntermediateDirectories:YES
                                               attributes:nil
                                                    error:nil];
    NSString *lockPath = [dir stringByAppendingPathComponent:@".lock"];

    int attempts = retry_for_update ? 40 : 1;
    for (int i = 0; i < attempts; i++) {
        int fd = open(lockPath.UTF8String, O_CREAT | O_RDWR, 0644);
        if (fd >= 0) {
            if (flock(fd, LOCK_EX | LOCK_NB) == 0) {
                g_lock_fd = fd;
                return true;
            }
            close(fd);
        }
        if (i + 1 < attempts) {
            usleep(50000);
        }
    }

    // Signal the already-running instance to show pets cleanly
    [[NSDistributedNotificationCenter defaultCenter]
        postNotificationName:@"com.koorstudio.perepet.show"
                      object:nil
                    userInfo:nil
          deliverImmediately:YES];
    return false;
}

void perepet_mac_release_single_instance(void) {
    if (g_lock_fd >= 0) {
        flock(g_lock_fd, LOCK_UN);
        close(g_lock_fd);
        g_lock_fd = -1;
    }
}

void perepet_mac_init_and_run(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
        g_delegate = [[PerepetAppDelegate alloc] init];
        [NSApp setDelegate:g_delegate];
        [NSApp run];
    }
}

void perepet_mac_quit(void) {
    dispatch_async(dispatch_get_main_queue(), ^{
        perepet_mac_release_single_instance();
        [NSApp terminate:nil];
    });
}

void perepet_mac_dispatch_update_event(void) {
    dispatch_async(dispatch_get_main_queue(), ^{
        perepet_on_mac_update_event();
    });
}

void perepet_mac_set_timer_ms(uint32_t interval_ms) {
    if (g_tick_timer != nil) {
        [g_tick_timer invalidate];
        g_tick_timer = nil;
    }
    if (interval_ms == 0 || g_delegate == nil) {
        return;
    }
    NSTimeInterval secs = (NSTimeInterval)interval_ms / 1000.0;
    g_tick_timer = [NSTimer timerWithTimeInterval:secs
                                           target:g_delegate
                                         selector:@selector(onTickTimer:)
                                         userInfo:nil
                                          repeats:YES];
    [[NSRunLoop mainRunLoop] addTimer:g_tick_timer forMode:NSRunLoopCommonModes];
}

int32_t perepet_mac_create_window(
    int32_t kind,
    double x,
    double y,
    double w,
    double h,
    bool click_through
) {
    int32_t winId = g_next_win_id++;
    NSRect rect = topdown_to_cocoa(x, y, w, h);
    NSWindowStyleMask mask = NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel;
    PerepetPanel *panel = [[PerepetPanel alloc] initWithContentRect:rect
                                                          styleMask:mask
                                                            backing:NSBackingStoreBuffered
                                                              defer:NO];
    panel.winId = winId;
    panel.allowKey = NO;
    panel.delegate = panel;
    panel.opaque = NO;
    panel.backgroundColor = [NSColor clearColor];
    panel.hasShadow = NO;
    panel.hidesOnDeactivate = NO;
    panel.releasedWhenClosed = NO;
    panel.acceptsMouseMovedEvents = !click_through;
    panel.ignoresMouseEvents = click_through ? YES : NO;

    if (kind == 2) {
        panel.level = NSScreenSaverWindowLevel;
    } else if (kind == 1) {
        panel.level = NSFloatingWindowLevel + 1;
    } else {
        panel.level = NSFloatingWindowLevel;
    }
    panel.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces |
                               NSWindowCollectionBehaviorFullScreenAuxiliary |
                               NSWindowCollectionBehaviorStationary;

    PerepetView *view = [[PerepetView alloc] initWithFrame:NSMakeRect(0, 0, w, h)];
    view.winId = winId;
    view.clickThrough = click_through ? YES : NO;
    panel.contentView = view;

    g_windows[@(winId)] = panel;
    return winId;
}

void perepet_mac_destroy_window(int32_t win_id) {
    PerepetPanel *panel = g_windows[@(win_id)];
    if (panel != nil) {
        panel.delegate = nil;
        [panel orderOut:nil];
        [panel close];
        [g_windows removeObjectForKey:@(win_id)];
    }
}

void perepet_mac_update_pixels(
    int32_t win_id,
    const uint8_t *bgra_pixels,
    int32_t pix_w,
    int32_t pix_h,
    double x,
    double y,
    double logical_w,
    double logical_h,
    bool bring_front
) {
    PerepetPanel *panel = g_windows[@(win_id)];
    if (!panel || !bgra_pixels || pix_w <= 0 || pix_h <= 0) return;

    PerepetView *view = (PerepetView *)panel.contentView;
    size_t len = (size_t)pix_w * (size_t)pix_h * 4;
    if (view.pixelData == nil || view.pixelData.length != len) {
        view.pixelData = [NSMutableData dataWithLength:len];
    }
    memcpy(view.pixelData.mutableBytes, bgra_pixels, len);
    view.pixW = pix_w;
    view.pixH = pix_h;

    NSRect frame = topdown_to_cocoa(x, y, logical_w, logical_h);
    [panel setFrame:frame display:NO];
    view.frame = NSMakeRect(0, 0, logical_w, logical_h);
    [view setNeedsDisplay:YES];
    if (bring_front) {
        [panel orderFrontRegardless];
    }
}

void perepet_mac_move_window(
    int32_t win_id,
    double x,
    double y,
    double logical_w,
    double logical_h,
    bool bring_front
) {
    PerepetPanel *panel = g_windows[@(win_id)];
    if (!panel) return;
    NSRect frame = topdown_to_cocoa(x, y, logical_w, logical_h);
    [panel setFrame:frame display:NO];
    if (bring_front) {
        [panel orderFrontRegardless];
    }
}

void perepet_mac_set_visible(int32_t win_id, bool visible) {
    PerepetPanel *panel = g_windows[@(win_id)];
    if (!panel) return;
    if (visible) {
        [panel orderFrontRegardless];
    } else {
        [panel orderOut:nil];
    }
}

void perepet_mac_set_key_focus(int32_t win_id, bool focused) {
    PerepetPanel *panel = g_windows[@(win_id)];
    if (!panel) return;
    panel.allowKey = focused ? YES : NO;
    if (focused) {
        [panel makeKeyAndOrderFront:nil];
        [panel makeFirstResponder:panel.contentView];
        [NSApp activateIgnoringOtherApps:YES];
    }
}

void perepet_mac_set_cursor_hand(bool hand) {
    if (hand) {
        [[NSCursor pointingHandCursor] set];
    } else {
        [[NSCursor arrowCursor] set];
    }
}

double perepet_mac_get_backing_scale(int32_t win_id) {
    PerepetPanel *panel = g_windows[@(win_id)];
    if (panel != nil) {
        double s = panel.backingScaleFactor;
        if (s >= 1.0 && s <= 4.0) return s;
    }
    NSScreen *mainScreen = [NSScreen mainScreen];
    if (mainScreen != nil) {
        double s = mainScreen.backingScaleFactor;
        if (s >= 1.0 && s <= 4.0) return s;
    }
    return 2.0;
}

void perepet_mac_get_work_area_for_point(
    double x,
    double y,
    int32_t *out_l,
    int32_t *out_t,
    int32_t *out_r,
    int32_t *out_b
) {
    NSArray<NSScreen *> *screens = [NSScreen screens];
    CGFloat ph = primary_screen_height();
    NSPoint cocoaPt = NSMakePoint(x, ph - y);
    NSScreen *best = screens.count > 0 ? screens[0] : [NSScreen mainScreen];

    for (NSScreen *scr in screens) {
        if (NSPointInRect(cocoaPt, scr.frame)) {
            best = scr;
            break;
        }
    }

    if (best != nil) {
        NSRect vf = best.visibleFrame;
        *out_l = (int32_t)llround(vf.origin.x);
        *out_r = (int32_t)llround(vf.origin.x + vf.size.width);
        *out_t = (int32_t)llround(ph - (vf.origin.y + vf.size.height));
        *out_b = (int32_t)llround(ph - vf.origin.y);
    } else {
        *out_l = 0;
        *out_t = 25;
        *out_r = 1440;
        *out_b = 830;
    }
}

void perepet_mac_get_roam_work_area(
    double x,
    double y,
    int32_t *out_l,
    int32_t *out_t,
    int32_t *out_r,
    int32_t *out_b
) {
    int32_t bl = 0, bt = 25, br = 1440, bb = 830;
    perepet_mac_get_work_area_for_point(x, y, &bl, &bt, &br, &bb);

    double ph = primary_screen_height();
    NSArray<NSScreen *> *screens = [NSScreen screens];
    int32_t ml = bl, mt = bt, mr = br;
    bool changed = true;
    while (changed) {
        changed = false;
        for (NSScreen *scr in screens) {
            NSRect vf = scr.visibleFrame;
            int32_t sl = (int32_t)llround(vf.origin.x);
            int32_t sr = (int32_t)llround(vf.origin.x + vf.size.width);
            int32_t st = (int32_t)llround(ph - (vf.origin.y + vf.size.height));
            int32_t sb = (int32_t)llround(ph - vf.origin.y);
            if (abs(sb - bb) <= 64 && sl <= mr + 16 && sr >= ml - 16) {
                int32_t nl = (sl < ml) ? sl : ml;
                int32_t nr = (sr > mr) ? sr : mr;
                int32_t nt = (st > mt) ? st : mt;
                if (nl != ml || nr != mr || nt != mt) {
                    ml = nl;
                    mr = nr;
                    mt = nt;
                    changed = true;
                }
            }
        }
    }
    *out_l = ml;
    *out_t = mt;
    *out_r = mr;
    *out_b = bb;
}

double perepet_mac_seconds_since_key_event(void) {
    return (double)CGEventSourceSecondsSinceLastEventType(
        kCGEventSourceStateCombinedSessionState,
        kCGEventKeyDown
    );
}

void perepet_mac_get_cursor(double *out_x, double *out_y) {
    screen_cursor_topdown(out_x, out_y);
}

int32_t perepet_mac_enum_windows(
    int32_t exclude_pid,
    MacWindowRect *out_buf,
    int32_t max_count
) {
    if (!out_buf || max_count <= 0) return 0;

    CFArrayRef list = CGWindowListCopyWindowInfo(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
        kCGNullWindowID);
    if (!list) return 0;

    int32_t count = 0;
    CFIndex total = CFArrayGetCount(list);
    for (CFIndex i = 0; i < total && count < max_count; i++) {
        NSDictionary *info = (__bridge NSDictionary *)CFArrayGetValueAtIndex(list, i);
        if (!info) continue;

        NSNumber *layerNum = info[(__bridge NSString *)kCGWindowLayer];
        if (!layerNum || layerNum.intValue != 0) continue;

        NSNumber *pidNum = info[(__bridge NSString *)kCGWindowOwnerPID];
        if (!pidNum || pidNum.intValue == exclude_pid) continue;

        NSNumber *alphaNum = info[(__bridge NSString *)kCGWindowAlpha];
        if (alphaNum && alphaNum.doubleValue < 0.05) continue;

        NSDictionary *boundsDict = info[(__bridge NSString *)kCGWindowBounds];
        if (!boundsDict) continue;
        CGRect bounds = CGRectZero;
        if (!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)boundsDict, &bounds)) {
            continue;
        }
        if (bounds.size.width < 160.0 || bounds.size.height < 80.0) continue;

        NSNumber *winNum = info[(__bridge NSString *)kCGWindowNumber];
        out_buf[count].window_id = winNum ? winNum.longLongValue : 0;
        out_buf[count].left = (int32_t)llround(bounds.origin.x);
        out_buf[count].top = (int32_t)llround(bounds.origin.y);
        out_buf[count].right = (int32_t)llround(bounds.origin.x + bounds.size.width);
        out_buf[count].bottom = (int32_t)llround(bounds.origin.y + bounds.size.height);
        count++;
    }

    CFRelease(list);
    return count;
}

void perepet_mac_aim_start(void) {
    if (g_aim_panel != nil) {
        g_aim_panel.delegate = nil;
        [g_aim_panel orderOut:nil];
        [g_aim_panel close];
        g_aim_panel = nil;
    }

    // Cover union of all connected displays seamlessly
    NSRect unionRect = NSZeroRect;
    for (NSScreen *scr in [NSScreen screens]) {
        unionRect = NSUnionRect(unionRect, scr.frame);
    }
    if (NSIsEmptyRect(unionRect)) {
        unionRect = NSMakeRect(0, 0, 1440, 900);
    }

    PerepetAimPanel *panel = [[PerepetAimPanel alloc]
        initWithContentRect:unionRect
                  styleMask:NSWindowStyleMaskBorderless
                    backing:NSBackingStoreBuffered
                      defer:NO];
    panel.delegate = panel;
    panel.opaque = NO;
    panel.backgroundColor = [NSColor colorWithCalibratedWhite:0.0 alpha:0.01];
    panel.hasShadow = NO;
    panel.hidesOnDeactivate = NO;
    panel.releasedWhenClosed = NO;
    panel.acceptsMouseMovedEvents = YES;
    panel.ignoresMouseEvents = NO;
    panel.level = NSScreenSaverWindowLevel - 1;
    panel.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces |
                               NSWindowCollectionBehaviorFullScreenAuxiliary;

    PerepetAimView *view = [[PerepetAimView alloc]
        initWithFrame:NSMakeRect(0, 0, unionRect.size.width, unionRect.size.height)];
    panel.contentView = view;
    g_aim_panel = panel;

    [panel makeKeyAndOrderFront:nil];
    [panel makeFirstResponder:view];
    [NSApp activateIgnoringOtherApps:YES];
    [panel invalidateCursorRectsForView:view];
    [[NSCursor crosshairCursor] set];
}

void perepet_mac_aim_stop(void) {
    if (g_aim_panel != nil) {
        g_aim_panel.delegate = nil;
        [g_aim_panel orderOut:nil];
        [g_aim_panel close];
        g_aim_panel = nil;
    }
    [[NSCursor arrowCursor] set];
}

static NSMenuItem *make_item(NSString *title, NSInteger tag) {
    NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:title
                                                  action:@selector(onMenuCommand:)
                                           keyEquivalent:@""];
    item.target = g_delegate;
    item.tag = tag;
    return item;
}

void perepet_mac_setup_status_bar(const uint8_t *rgba_icon, int32_t icon_w, int32_t icon_h) {
    if (g_status_item != nil) return;

    g_status_item = [[NSStatusBar systemStatusBar] statusItemWithLength:NSSquareStatusItemLength];
    if (rgba_icon && icon_w > 0 && icon_h > 0) {
        size_t len = (size_t)icon_w * (size_t)icon_h * 4;
        CFDataRef cfData = CFDataCreate(NULL, rgba_icon, (CFIndex)len);
        CGDataProviderRef provider = CGDataProviderCreateWithCFData(cfData);
        CGColorSpaceRef cs = CGColorSpaceCreateDeviceRGB();
        CGBitmapInfo info = (CGBitmapInfo)(kCGBitmapByteOrderDefault | kCGImageAlphaLast);
        CGImageRef cgImg = CGImageCreate(
            (size_t)icon_w,
            (size_t)icon_h,
            8,
            32,
            (size_t)icon_w * 4,
            cs,
            info,
            provider,
            NULL,
            false,
            kCGRenderingIntentDefault);
        if (cgImg != NULL) {
            NSImage *img = [[NSImage alloc] initWithCGImage:cgImg size:NSMakeSize(18, 18)];
            img.template = NO;
            g_status_item.button.image = img;
            CGImageRelease(cgImg);
        }
        CGColorSpaceRelease(cs);
        CGDataProviderRelease(provider);
        CFRelease(cfData);
    } else {
        g_status_item.button.title = @"P";
    }
    g_status_item.button.toolTip = @"Perepet";

    NSMenu *menu = [[NSMenu alloc] initWithTitle:@"Perepet"];
    menu.autoenablesItems = NO;
    menu.delegate = g_delegate;

    g_mi_toggle_vis = make_item(@"Hide Pets", 1001);
    [menu addItem:g_mi_toggle_vis];
    [menu addItem:make_item(@"Call All Pets Here", 1003)];
    [menu addItem:make_item(@"Reset Position", 1002)];

    // Throw Snack / Toy submenu
    NSMenuItem *toyRoot = [[NSMenuItem alloc] initWithTitle:@"Throw Snack / Toy" action:nil keyEquivalent:@""];
    NSMenu *toySub = [[NSMenu alloc] initWithTitle:@"Throw Snack / Toy"];
    [toySub addItem:make_item(@"Donut (Snack)", 1050)];
    [toySub addItem:make_item(@"Cookie (Snack)", 1051)];
    [toySub addItem:make_item(@"Apple (Snack)", 1052)];
    [toySub addItem:[NSMenuItem separatorItem]];
    [toySub addItem:make_item(@"Beach Ball (Toy)", 1053)];
    [toySub addItem:make_item(@"Yarn Ball (Toy)", 1054)];
    [toySub addItem:make_item(@"Star (Toy)", 1055)];
    toyRoot.submenu = toySub;
    [menu addItem:toyRoot];

    [menu addItem:[NSMenuItem separatorItem]];

    // Pet Count submenu (1..10)
    NSMenuItem *countRoot = [[NSMenuItem alloc] initWithTitle:@"Pet Count" action:nil keyEquivalent:@""];
    NSMenu *countSub = [[NSMenu alloc] initWithTitle:@"Pet Count"];
    g_mi_counts = [NSMutableArray arrayWithCapacity:10];
    for (int c = 1; c <= 10; c++) {
        NSString *title = (c == 1) ? @"1 Pet" : [NSString stringWithFormat:@"%d Pets", c];
        NSMenuItem *item = make_item(title, 1100 + c);
        [g_mi_counts addObject:item];
        [countSub addItem:item];
    }
    countRoot.submenu = countSub;
    [menu addItem:countRoot];

    // Pet Size submenu
    NSMenuItem *sizeRoot = [[NSMenuItem alloc] initWithTitle:@"Pet Size" action:nil keyEquivalent:@""];
    NSMenu *sizeSub = [[NSMenu alloc] initWithTitle:@"Pet Size"];
    g_mi_size_xs = make_item(@"Extra Small (XS)", 1020);
    g_mi_size_s = make_item(@"Small (S)", 1021);
    g_mi_size_m = make_item(@"Medium (M)", 1022);
    g_mi_size_l = make_item(@"Large (L)", 1023);
    [sizeSub addItem:g_mi_size_xs];
    [sizeSub addItem:g_mi_size_s];
    [sizeSub addItem:g_mi_size_m];
    [sizeSub addItem:g_mi_size_l];
    sizeRoot.submenu = sizeSub;
    [menu addItem:sizeRoot];

    [menu addItem:[NSMenuItem separatorItem]];

    // Focus Timer (Pomodoro) submenu
    g_mi_focus_root = [[NSMenuItem alloc] initWithTitle:@"Focus Timer" action:nil keyEquivalent:@""];
    NSMenu *focusSub = [[NSMenu alloc] initWithTitle:@"Focus Timer"];
    g_mi_focus_status = make_item(@"Start 25m Focus", 1061);
    [focusSub addItem:g_mi_focus_status];
    [focusSub addItem:make_item(@"Start 15m Quick Focus", 1062)];
    [focusSub addItem:make_item(@"Start 50m Deep Focus", 1063)];
    [focusSub addItem:[NSMenuItem separatorItem]];
    [focusSub addItem:make_item(@"Stop Focus Timer", 1060)];
    g_mi_focus_root.submenu = focusSub;
    [menu addItem:g_mi_focus_root];

    g_mi_sfx = make_item(@"Cozy 8-Bit Sound", 1035);
    [menu addItem:g_mi_sfx];

    g_mi_typing = make_item(@"Typing Buddy Reaction", 1036);
    [menu addItem:g_mi_typing];

    g_mi_autostart = make_item(@"Run at Login", 1030);
    [menu addItem:g_mi_autostart];

    g_mi_update = make_item(@"Check for Updates", 1040);
    [menu addItem:g_mi_update];

    [menu addItem:[NSMenuItem separatorItem]];
    [menu addItem:make_item(@"Quit Perepet", 1099)];

    g_status_menu = menu;
    g_status_item.menu = menu;
}

void perepet_mac_update_status_menu(
    bool pets_visible,
    uint8_t pet_count,
    uint8_t pet_size_idx,
    bool autostart_enabled,
    bool sfx_enabled,
    bool typing_enabled,
    const char *focus_root_utf8,
    const char *focus_label_utf8,
    const char *update_label_utf8,
    bool update_disabled,
    const char *tooltip_utf8
) {
    if (g_mi_toggle_vis) {
        g_mi_toggle_vis.title = pets_visible ? @"Hide Pets" : @"Show Pets";
    }
    if (g_mi_counts) {
        for (NSUInteger i = 0; i < g_mi_counts.count; i++) {
            g_mi_counts[i].state = ((uint8_t)(i + 1) == pet_count)
                ? NSControlStateValueOn
                : NSControlStateValueOff;
        }
    }

    if (g_mi_size_xs) g_mi_size_xs.state = (pet_size_idx == 0) ? NSControlStateValueOn : NSControlStateValueOff;
    if (g_mi_size_s) g_mi_size_s.state = (pet_size_idx == 1) ? NSControlStateValueOn : NSControlStateValueOff;
    if (g_mi_size_m) g_mi_size_m.state = (pet_size_idx == 2) ? NSControlStateValueOn : NSControlStateValueOff;
    if (g_mi_size_l) g_mi_size_l.state = (pet_size_idx == 3) ? NSControlStateValueOn : NSControlStateValueOff;

    if (g_mi_autostart) {
        g_mi_autostart.state = autostart_enabled ? NSControlStateValueOn : NSControlStateValueOff;
    }
    if (g_mi_sfx) {
        g_mi_sfx.state = sfx_enabled ? NSControlStateValueOn : NSControlStateValueOff;
    }
    if (g_mi_typing) {
        g_mi_typing.state = typing_enabled ? NSControlStateValueOn : NSControlStateValueOff;
    }
    if (g_mi_focus_root && focus_root_utf8) {
        g_mi_focus_root.title = [NSString stringWithUTF8String:focus_root_utf8];
    }
    if (g_mi_focus_status && focus_label_utf8) {
        g_mi_focus_status.title = [NSString stringWithUTF8String:focus_label_utf8];
    }
    if (g_mi_update && update_label_utf8) {
        g_mi_update.title = [NSString stringWithUTF8String:update_label_utf8];
        g_mi_update.enabled = update_disabled ? NO : YES;
    }
    if (g_status_item && tooltip_utf8) {
        g_status_item.button.toolTip = [NSString stringWithUTF8String:tooltip_utf8];
    }
}

void perepet_mac_play_wav(const uint8_t *bytes, int32_t len) {
    if (!bytes || len <= 44) return;
    NSData *data = [NSData dataWithBytes:bytes length:(NSUInteger)len];
    NSSound *sound = [[NSSound alloc] initWithData:data];
    if (sound != nil) {
        g_active_sound = sound;
        [sound play];
    }
}

int32_t perepet_mac_local_hour(void) {
    time_t now = time(NULL);
    struct tm local_tm;
    if (localtime_r(&now, &local_tm) != NULL) {
        return local_tm.tm_hour;
    }
    return 12;
}

void perepet_mac_local_ymd(int32_t *out_y, int32_t *out_m, int32_t *out_d) {
    time_t now = time(NULL);
    struct tm local_tm;
    if (localtime_r(&now, &local_tm) != NULL) {
        *out_y = local_tm.tm_year + 1900;
        *out_m = local_tm.tm_mon + 1;
        *out_d = local_tm.tm_mday;
    } else {
        *out_y = 2026;
        *out_m = 1;
        *out_d = 1;
    }
}
