// Test-only GDExtension, loaded exclusively by a disposable copy of the demo.
// Attach a presented handler to the drawables acquired by this process.
#import <QuartzCore/CAMetalLayer.h>
#import <objc/runtime.h>
#import "gdextension_interface.h"

static Method acquire;
static IMP original;
static FILE *output;

static id<CAMetalDrawable> observed(CAMetalLayer *layer, SEL selector) {
    double start = CACurrentMediaTime();
    id<CAMetalDrawable> drawable = ((id (*)(id, SEL))original)(layer, selector);
    double acquired = CACurrentMediaTime();
    [drawable addPresentedHandler:^(id<MTLDrawable> item) {
        fprintf(output, "%.9f %.9f %.9f\n", start, acquired, item.presentedTime);
    }];
    return drawable;
}

static void begin(void *context, GDExtensionInitializationLevel level) {
    if (level != GDEXTENSION_INITIALIZATION_SCENE) return;
    const char *path = getenv("RV_METAL_TIMES");
    if (!path) return;
    output = fopen(path, "wx");
    if (!output) return;
    fprintf(output, "%.9f %.9f\n", CACurrentMediaTime(), NSDate.date.timeIntervalSince1970);
    acquire = class_getInstanceMethod(CAMetalLayer.class, @selector(nextDrawable));
    if (acquire) original = method_setImplementation(acquire, (IMP)observed);
}

static void end(void *context, GDExtensionInitializationLevel level) {
    if (level == GDEXTENSION_INITIALIZATION_SCENE && original) {
        method_setImplementation(acquire, original);
        // Keep the stream available for any last asynchronous callbacks.
        fflush(output);
    }
}

GDExtensionBool presentation_init(GDExtensionInterfaceGetProcAddress api,
                                   GDExtensionClassLibraryPtr library,
                                   GDExtensionInitialization *init) {
    init->minimum_initialization_level = GDEXTENSION_INITIALIZATION_SCENE;
    init->initialize = begin;
    init->deinitialize = end;
    init->userdata = NULL;
    return 1;
}
