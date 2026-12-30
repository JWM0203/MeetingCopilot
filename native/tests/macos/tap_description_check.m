#import "../../macos/TapDescription.h"

int main(void) {
    @autoreleasepool {
        if (MCMakeDeviceTap(@"") != nil) return 1;
        CATapDescription *description = MCMakeDeviceTap(@"synthetic-output-uid");
        if (!description) return 2;
        if (![description.deviceUID isEqualToString:@"synthetic-output-uid"] ||
            ![description.stream isEqualToNumber:@0] ||
            !description.isExclusive || description.isMixdown ||
            description.isMono || description.processes.count != 0) return 3;
        NSLog(@"Selected-device descriptor passed without opening an audio device.");
    }
    return 0;
}
