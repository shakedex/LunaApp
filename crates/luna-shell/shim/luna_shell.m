// macOS: hands Luna the folders macOS opens it with ("open documents"), from
// Luna's Finder extension (finder/LunaFinder.m), `open -a Luna <folders>` or
// the Dock. One call per event, with every folder in it, on the main thread.
#import <Cocoa/Cocoa.h>
#import <CoreServices/CoreServices.h>

typedef void (*luna_open_cb)(const char *const *paths, size_t count);

static luna_open_cb g_cb;

@interface LunaOpenHandler : NSObject
@end

@implementation LunaOpenHandler

- (void)openDocuments:(NSAppleEventDescriptor *)event
            withReply:(NSAppleEventDescriptor *)reply {
    NSAppleEventDescriptor *items = [event paramDescriptorForKeyword:keyDirectObject];
    NSMutableArray<NSString *> *paths = [NSMutableArray array];
    NSInteger n = items.numberOfItems;
    if (n == 0) {
        // A single item rather than a list.
        NSURL *url = items.fileURLValue;
        if (url.path) [paths addObject:url.path];
    }
    for (NSInteger i = 1; i <= n; i++) {
        NSURL *url = [items descriptorAtIndex:i].fileURLValue;
        if (url.path) [paths addObject:url.path];
    }
    if (g_cb == NULL || paths.count == 0) return;
    const char **c = calloc(paths.count, sizeof(char *));
    for (NSUInteger i = 0; i < paths.count; i++) c[i] = paths[i].fileSystemRepresentation;
    g_cb(c, paths.count);
    free(c);
}

- (void)install:(NSNotification *)note {
    [[NSAppleEventManager sharedAppleEventManager]
        setEventHandler:self
            andSelector:@selector(openDocuments:withReply:)
          forEventClass:kCoreEventClass
             andEventID:kAEOpenDocuments];
}

@end

static LunaOpenHandler *g_handler;

// Takes over "open documents" now and again as the app finishes launching,
// where AppKit installs its own handler: the folders a launch was started
// with arrive just after that.
void luna_shell_listen(luna_open_cb cb) {
    g_cb = cb;
    if (g_handler != nil) return;
    g_handler = [LunaOpenHandler new];
    [g_handler install:nil];
    [[NSNotificationCenter defaultCenter]
        addObserver:g_handler
           selector:@selector(install:)
               name:NSApplicationWillFinishLaunchingNotification
             object:nil];
}

// Tells LaunchServices about this copy of Luna, and so about the Finder
// extension inside it. 0 when it took it in.
int luna_shell_register_app(const char *path) {
    NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path
                                                isDirectory:YES
                                              relativeToURL:nil];
    return LSRegisterURL((__bridge CFURLRef)url, true);
}

// Has the Services menu drop a Quick Action removed just now.
void luna_shell_refresh_services(void) {
    NSUpdateDynamicServices();
}
