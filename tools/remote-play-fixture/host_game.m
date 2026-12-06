#import <AppKit/AppKit.h>
#import <GameController/GameController.h>
#import <GameController/GCSyntheticDeviceKeys.h>
#import <IOKit/hid/IOHIDManager.h>
#import <MetalKit/MetalKit.h>
#import <dlfcn.h>

@interface Game : NSObject <MTKViewDelegate>
@property(strong) id<MTLCommandQueue> queue;
@end

@implementation Game
- (void)mtkView:(MTKView *)view drawableSizeWillChange:(CGSize)size {
}

- (void)drawInMTKView:(MTKView *)view {
  id<CAMetalDrawable> drawable = view.currentDrawable;
  MTLRenderPassDescriptor *pass = view.currentRenderPassDescriptor;
  if (!drawable || !pass)
    return;
  id<MTLCommandBuffer> buffer = [self.queue commandBuffer];
  [[buffer renderCommandEncoderWithDescriptor:pass] endEncoding];
  [buffer presentDrawable:drawable];
  [buffer commit];
}
@end

static void button_changed(void *context, IOReturn result, void *sender,
                           IOHIDValueRef value) {
  IOHIDElementRef element = IOHIDValueGetElement(value);
  if (result != kIOReturnSuccess ||
      IOHIDElementGetUsagePage(element) != kHIDPage_Button)
    return;

  IOHIDDeviceRef device = IOHIDElementGetDevice(element);
  NSLog(@"%@ [%p] button=%u state=%ld",
        IOHIDDeviceGetProperty(device, CFSTR(kIOHIDProductKey)), device,
        IOHIDElementGetUsage(element), (long)IOHIDValueGetIntegerValue(value));
}

static void controller_connected(void *context, IOReturn result, void *sender,
                                 IOHIDDeviceRef device) {
  NSLog(@"controller %@ [%p], match=%x",
        IOHIDDeviceGetProperty(device, CFSTR(kIOHIDProductKey)), device,
        result);
}

static void observe_controller(GCController *controller) {
  GCExtendedGamepad *pad = controller.extendedGamepad;
  if (!pad)
    return;
  NSString *source =
      [NSString stringWithFormat:@"%@ [%p]", controller.vendorName, controller];
  NSLog(@"GameController connected %@", source);
  NSDictionary<NSString *, GCControllerButtonInput *> *buttons =
      @{@"A" : pad.buttonA, @"B" : pad.buttonB, @"X" : pad.buttonX};
  [buttons enumerateKeysAndObjectsUsingBlock:^(
               NSString *name, GCControllerButtonInput *button, BOOL *stop) {
    button.pressedChangedHandler =
        ^(GCControllerButtonInput *input, float value, BOOL pressed) {
          NSLog(@"GameController %@ button=%@ state=%d", source, name, pressed);
        };
  }];
}

int main(void) {
  @autoreleasepool {
    NSApplication *app = NSApplication.sharedApplication;
    [app setActivationPolicy:NSApplicationActivationPolicyRegular];
    NSWindow *window =
        [[NSWindow alloc] initWithContentRect:NSMakeRect(50, 50, 640, 360)
                                    styleMask:NSWindowStyleMaskTitled
                                      backing:NSBackingStoreBuffered
                                        defer:NO];
    MTKView *view =
        [[MTKView alloc] initWithFrame:window.contentView.bounds
                                device:MTLCreateSystemDefaultDevice()];
    __attribute__((objc_precise_lifetime)) Game *game = [Game new];
    game.queue = [view.device newCommandQueue];
    view.delegate = game;
    view.clearColor = MTLClearColorMake(.1, .45, .23, 1);
    window.contentView = view;
    window.title = @"RPF controller test";
    [window makeKeyAndOrderFront:nil];
    [app activateIgnoringOtherApps:YES];
    NSLog(@"Steam overlay loaded=%d",
          dlsym(RTLD_DEFAULT, "IsOverlayEnabled") != NULL);

    [NSNotificationCenter.defaultCenter
        addObserverForName:GCControllerDidConnectNotification
                    object:nil
                     queue:NSOperationQueue.mainQueue
                usingBlock:^(NSNotification *note) {
                  observe_controller(note.object);
                }];
    for (GCController *controller in GCController.controllers)
      observe_controller(controller);

    // GameController handles its own devices. Exclude Apple's synthetic HID
    // duplicates before IOKit constructs them; construction can block before
    // the matching callback has an opportunity to inspect the device.
    IOHIDManagerRef manager = IOHIDManagerCreate(NULL, 0);
    IOHIDManagerSetDeviceMatching(
        manager, (__bridge CFDictionaryRef) @{
          @kIOProviderClassKey : @kIOHIDDeviceKey,
          @kIOHIDGCSyntheticDeviceKey : @NO,
          @kIOHIDDeviceUsagePageKey : @(kHIDPage_GenericDesktop),
          @kIOHIDDeviceUsageKey : @(kHIDUsage_GD_GamePad)
        });
    IOHIDManagerRegisterDeviceMatchingCallback(manager, controller_connected,
                                               NULL);
    IOHIDManagerRegisterInputValueCallback(manager, button_changed, NULL);
    IOHIDManagerScheduleWithRunLoop(manager, CFRunLoopGetMain(),
                                    kCFRunLoopCommonModes);
    IOReturn opened = IOHIDManagerOpen(manager, 0);
    NSLog(@"gamepad open=%x", opened);
    if (opened == kIOReturnSuccess)
      [app run];
    CFRelease(manager);
    return opened == kIOReturnSuccess ? 0 : 1;
  }
}
