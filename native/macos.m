#import <AppKit/AppKit.h>
#import <objc/runtime.h>

static NSStatusItem *item;
static __weak NSWindow *mainWindow;
static void (*dispatchAction)(int);
static NSTimer *wake;
static BOOL background;

static void showMist(int command) {
    [wake invalidate];
    wake=nil;
    background=NO;
    [NSApp activateIgnoringOtherApps:YES];
    [mainWindow deminiaturize:nil];
    [mainWindow makeKeyAndOrderFront:nil];
    dispatchAction(command);
}

@interface MistActions : NSObject
@end
@implementation MistActions
- (void)performCommand:(NSMenuItem *)sender { showMist((int)sender.tag); }
- (void)click:(id)sender {
    if (NSApp.currentEvent.type == NSEventTypeRightMouseUp ||
        (NSApp.currentEvent.modifierFlags & NSEventModifierFlagControl)) {
        [self openMenu];
    } else showMist(1);
}
- (NSMenu *)menu {
    NSMenu *menu=[[NSMenu alloc] initWithTitle:@"雾笺"];
    NSInteger i=0;
    for (NSString *name in @[@"显示雾笺",@"快速新建",@"桌面胶囊",@"时间轴",@"设置",@"退出雾笺"]) {
        if (i==5) [menu addItem:NSMenuItem.separatorItem];
        NSMenuItem *option=[menu addItemWithTitle:name action:@selector(performCommand:) keyEquivalent:@""];
        option.target=self;
        option.tag=++i;
    }
    return menu;
}
- (void)openMenu {
    item.menu=[self menu];
    [item.button performClick:nil];
    item.menu=nil;
}
@end
static MistActions *actions;
static NSMenu *dockMenu(id obj,SEL cmd,NSApplication *app) {return [actions menu];}
static BOOL reopen(id obj,SEL cmd,NSApplication *app,BOOL visible) {
    if (background || !visible) showMist(1);
    return YES;
}
int mist_reopen(void) {
    NSString *bundle=NSBundle.mainBundle.bundleIdentifier;
    if (![bundle isEqualToString:@"app.mistnote.desktop"]) return 0;
    for (NSRunningApplication *app in [NSRunningApplication runningApplicationsWithBundleIdentifier:bundle]) {
        if (app.processIdentifier != NSProcessInfo.processInfo.processIdentifier)
            return [app activateWithOptions:NSApplicationActivateAllWindows];
    }
    return 0;
}
int mist_install(void *handle,void (*callback)(int)) {
    mainWindow=((__bridge NSView *)handle).window;
    if (!mainWindow || !NSApp.delegate) return 0;
    dispatchAction=callback;
    item=[NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
    if (!item.button) return 0;
    actions=[MistActions new];
    if (@available(macOS 11.0, *)) {
        item.button.image=[NSImage imageWithSystemSymbolName:@"checkmark.circle" accessibilityDescription:@"雾笺"];
    }
    if (!item.button.image) item.button.title=@"✓";
    item.button.toolTip=@"雾笺 · Mist";
    item.button.target=actions;
    item.button.action=@selector(click:);
    [item.button sendActionOn:NSEventMaskLeftMouseUp|NSEventMaskRightMouseUp];
    Class delegate=object_getClass(NSApp.delegate);
    class_replaceMethod(delegate,@selector(applicationDockMenu:),(IMP)dockMenu,"@@:@");
    class_replaceMethod(delegate,@selector(applicationShouldHandleReopen:hasVisibleWindows:),(IMP)reopen,"B@:@B");
    return 1;
}
void mist_hide(long long due) {
    background=YES;
    [mainWindow orderOut:nil];
    [wake invalidate];
    if (due) {
        wake=[NSTimer timerWithTimeInterval:1 repeats:YES block:^(NSTimer *timer){
            if (NSDate.date.timeIntervalSince1970 >= due) showMist(1);
        }];
        [NSRunLoop.mainRunLoop addTimer:wake forMode:NSRunLoopCommonModes];
    }
}
void mist_remove(void) {
    [wake invalidate];
    [NSStatusBar.systemStatusBar removeStatusItem:item];
    item=nil;
    actions=nil;
}
