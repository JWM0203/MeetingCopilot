#import "TapDescription.h"

CATapDescription *MCMakeDeviceTap(NSString *deviceUID) {
    if (deviceUID.length == 0) return nil;
    CATapDescription *description = [[CATapDescription alloc] init];
    // The device-specific convenience initializer was incorrectly annotated in
    // older SDKs; construct the equivalent description using established
    // Objective-C properties instead. Fail closed rather than capture another
    // output if these properties are unavailable.
    if (!description ||
        ![description respondsToSelector:@selector(setProcesses:)] ||
        ![description respondsToSelector:@selector(setExclusive:)] ||
        ![description respondsToSelector:@selector(setMixdown:)] ||
        ![description respondsToSelector:@selector(setMono:)] ||
        ![description respondsToSelector:@selector(setDeviceUID:)] ||
        ![description respondsToSelector:@selector(setStream:)]) return nil;
    description.processes = @[];
    description.exclusive = YES;
    description.mixdown = NO;
    description.mono = NO;
    description.deviceUID = deviceUID;
    description.stream = @0;
    if (![description.deviceUID isEqualToString:deviceUID] ||
        ![description.stream isEqualToNumber:@0] ||
        !description.isExclusive || description.isMixdown ||
        description.isMono || description.processes.count != 0) return nil;
    return description;
}
