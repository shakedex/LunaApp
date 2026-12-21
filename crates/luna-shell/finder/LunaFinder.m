// Luna's Finder extension: "Create Luna report" in Finder's own right-click
// menu on folders and drives. Choosing it opens Luna with them, as one "open
// documents" event, which shim/luna_shell.m takes in the running Luna or the
// one it starts. `cargo xtask package` builds this into
// Luna.app/Contents/PlugIns/LunaFinder.appex.
#import <Cocoa/Cocoa.h>
#import <FinderSync/FinderSync.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#import <os/log.h>

static os_log_t Log(void) {
    static os_log_t log;
    static dispatch_once_t once;
    dispatch_once(&once, ^{ log = os_log_create("co.shaked.luna", "finder"); });
    return log;
}

// Luna.app, from Luna.app/Contents/PlugIns/LunaFinder.appex.
static NSURL *LunaApp(void) {
    NSURL *url = NSBundle.mainBundle.bundleURL;
    for (int i = 0; i < 3; i++) url = url.URLByDeletingLastPathComponent;
    return url;
}

// The items if every one is a folder or a drive, else nil. A package, such as
// an app, isn't a folder.
static NSArray<NSURL *> *Folders(NSArray<NSURL *> *items) {
    if (items.count == 0) return nil;
    for (NSURL *url in items) {
        UTType *type = nil;
        [url getResourceValue:&type forKey:NSURLContentTypeKey error:nil];
        if (![type conformsToType:UTTypeFolder]) return nil;
    }
    return items;
}

@interface LunaFinderSync : FIFinderSync
@end

@implementation LunaFinderSync

- (instancetype)init {
    if ((self = [super init]) == nil) return nil;
    [self watchVolumes:nil];
    NSNotificationCenter *center = NSWorkspace.sharedWorkspace.notificationCenter;
    for (NSNotificationName name in @[
             NSWorkspaceDidMountNotification, NSWorkspaceDidUnmountNotification,
             NSWorkspaceDidRenameVolumeNotification
         ]) {
        [center addObserver:self selector:@selector(watchVolumes:) name:name object:nil];
    }
    return self;
}

- (void)dealloc {
    [NSWorkspace.sharedWorkspace.notificationCenter removeObserver:self];
}

// Finder asks for a menu only on items in the watched folders, and watching a
// folder stops at the edge of its volume: watch the startup disk and every
// drive, again as drives come and go.
- (void)watchVolumes:(NSNotification *)note {
    NSMutableSet<NSURL *> *watched =
        [NSMutableSet setWithObject:[NSURL fileURLWithPath:@"/" isDirectory:YES]];
    NSArray<NSURL *> *volumes = [NSFileManager.defaultManager
        mountedVolumeURLsIncludingResourceValuesForKeys:nil
                                                options:NSVolumeEnumerationSkipHiddenVolumes];
    if (volumes != nil) [watched addObjectsFromArray:volumes];
    FIFinderSyncController.defaultController.directoryURLs = watched;
    os_log(Log(), "watching %lu volumes", (unsigned long)watched.count);
}

// What was right-clicked: the selection, or an item in the sidebar.
- (NSArray<NSURL *> *)foldersFor:(FIMenuKind)kind {
    FIFinderSyncController *finder = FIFinderSyncController.defaultController;
    if (kind == FIMenuKindContextualMenuForSidebar) {
        NSURL *target = finder.targetedURL;
        return target != nil ? Folders(@[ target ]) : nil;
    }
    return Folders(finder.selectedItemURLs);
}

- (NSMenu *)menuForMenuKind:(FIMenuKind)kind {
    if (kind != FIMenuKindContextualMenuForItems && kind != FIMenuKindContextualMenuForSidebar)
        return nil;
    if ([self foldersFor:kind] == nil) return nil;
    NSString *label = [NSBundle.mainBundle objectForInfoDictionaryKey:@"LunaMenuLabel"];
    NSMenu *menu = [[NSMenu alloc] initWithTitle:@""];
    NSMenuItem *item = [menu addItemWithTitle:label
                                       action:@selector(createReport:)
                                keyEquivalent:@""];
    // Finder sends the action from its own copy of the menu, which keeps the
    // tag: it carries what was right-clicked.
    item.tag = kind;
    NSImage *icon = [NSWorkspace.sharedWorkspace iconForFile:LunaApp().path];
    icon.size = NSMakeSize(16, 16);
    item.image = icon;
    return menu;
}

// Opens Luna, or brings it forward, with the "open documents" event Finder
// itself sends. The extension only names the folders: its sandbox never opens
// them, so it needs no access to the disk or the drive.
- (IBAction)createReport:(NSMenuItem *)sender {
    NSArray<NSURL *> *folders = [self foldersFor:(FIMenuKind)sender.tag];
    if (folders == nil) {
        os_log_error(Log(), "no folders to open");
        return;
    }
    NSURL *luna = LunaApp();
    NSAppleEventDescriptor *list = [NSAppleEventDescriptor listDescriptor];
    for (NSURL *url in folders)
        [list insertDescriptor:[NSAppleEventDescriptor descriptorWithFileURL:url] atIndex:0];
    NSAppleEventDescriptor *event = [NSAppleEventDescriptor
        appleEventWithEventClass:kCoreEventClass
                         eventID:kAEOpenDocuments
                targetDescriptor:[NSAppleEventDescriptor
                                     descriptorWithBundleIdentifier:[NSBundle bundleWithURL:luna]
                                                                        .bundleIdentifier]
                        returnID:kAutoGenerateReturnID
                   transactionID:kAnyTransactionID];
    [event setParamDescriptor:list forKeyword:keyDirectObject];
    NSWorkspaceOpenConfiguration *config = [NSWorkspaceOpenConfiguration configuration];
    config.appleEvent = event;
    [NSWorkspace.sharedWorkspace
        openApplicationAtURL:luna
               configuration:config
           completionHandler:^(NSRunningApplication *app, NSError *error) {
               if (error != nil) os_log_error(Log(), "couldn't open Luna: %{public}@", error);
           }];
}

@end
