#import <UIKit/UIKit.h>

// Rust library entry point (exported in src/lib.rs). winit's iOS backend invokes UIApplicationMain internally,
// so main() must call the Rust symbol directly on the main thread and never call UIApplicationMain first.
#ifdef __cplusplus
extern "C" {
#endif
void iron_frontier_ios_main(void);
#ifdef __cplusplus
}
#endif

int main(int argc, char **argv) {
    (void)argc;
    (void)argv;
    @autoreleasepool {
        iron_frontier_ios_main();
    }
    return 0;
}
