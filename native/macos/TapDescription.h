#import <Foundation/Foundation.h>
#import <CoreAudio/CATapDescription.h>

// Construct the selected-output description without importing a Swift-only
// convenience initializer from libswiftCoreAudio.
FOUNDATION_EXPORT CATapDescription * _Nullable MCMakeDeviceTap(NSString * _Nonnull deviceUID);
