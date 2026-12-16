#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
#import <Vision/Vision.h>

#include <mach-o/loader.h>
#include <stdint.h>
#include <string.h>
#include <unistd.h>

extern Boolean IsSecureEventInputEnabled(void);

// Rust links with -nodefaultlibs, so clang_rt.osx is not on the link line.
// @available and ONNX Runtime's prebuilt Core ML objects call this helper.
int32_t __isPlatformVersionAtLeast(uint32_t platform, uint32_t major, uint32_t minor,
                                   uint32_t subminor) {
  if (platform != PLATFORM_MACOS) {
    return 1;
  }
  NSOperatingSystemVersion current = [[NSProcessInfo processInfo] operatingSystemVersion];
  if ((uint32_t)current.majorVersion != major) {
    return (uint32_t)current.majorVersion > major;
  }
  if ((uint32_t)current.minorVersion != minor) {
    return (uint32_t)current.minorVersion > minor;
  }
  return (uint32_t)current.patchVersion >= subminor;
}

typedef void (*OneKitKeyFn)(const char *text, uint16_t keycode, uint64_t flags, int32_t pid);

static CFMachPortRef onekit_tap;

static void copy_utf8(char *dst, size_t cap, NSString *value) {
  if (dst == NULL || cap == 0) {
    return;
  }
  const char *utf8 = value.UTF8String;
  if (utf8 == NULL) {
    dst[0] = 0;
    return;
  }
  size_t length = strlen(utf8);
  if (length >= cap) {
    length = cap - 1;
  }
  memcpy(dst, utf8, length);
  dst[length] = 0;
}

static int write_error(char *err, size_t err_cap, NSString *message) {
  copy_utf8(err, err_cap, message);
  return 1;
}

static NSUInteger text_revision(void) {
  if (@available(macOS 13.0, *)) {
    return VNRecognizeTextRequestRevision3;
  }
  return VNRecognizeTextRequestRevision2;
}

static CGEventRef key_tap(CGEventTapProxy proxy, CGEventType type, CGEventRef event, void *user) {
  (void)proxy;
  if (type == kCGEventTapDisabledByTimeout || type == kCGEventTapDisabledByUserInput) {
    if (onekit_tap != NULL) {
      CGEventTapEnable(onekit_tap, true);
    }
    return event;
  }
  if (type != kCGEventKeyDown || user == NULL) {
    return event;
  }
  UniChar units[8] = {0};
  UniCharCount count = 0;
  CGEventKeyboardGetUnicodeString(event, 8, &count, units);
  NSString *text = [[NSString alloc] initWithCharacters:units length:(NSUInteger)count];
  CGKeyCode code = (CGKeyCode)CGEventGetIntegerValueField(event, kCGKeyboardEventKeycode);
  CGEventFlags flags = CGEventGetFlags(event);
  int32_t pid = (int32_t)CGEventGetIntegerValueField(event, kCGEventSourceUnixProcessID);
  ((OneKitKeyFn)user)(text.UTF8String, (uint16_t)code, (uint64_t)flags, pid);
  return event;
}

void onekit_run_key_tap(OneKitKeyFn callback) {
  CGEventMask mask = CGEventMaskBit(kCGEventKeyDown);
  onekit_tap = CGEventTapCreate(
      kCGSessionEventTap,
      kCGHeadInsertEventTap,
      kCGEventTapOptionDefault,
      mask,
      key_tap,
      callback);
  if (onekit_tap == NULL) {
    return;
  }
  CFRunLoopSourceRef source = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, onekit_tap, 0);
  CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopCommonModes);
  CGEventTapEnable(onekit_tap, true);
  CFRunLoopRun();
  CFRelease(source);
}

static void post_key(CGKeyCode code, CGEventFlags flags) {
  CGEventRef down = CGEventCreateKeyboardEvent(NULL, code, true);
  CGEventRef up = CGEventCreateKeyboardEvent(NULL, code, false);
  if (down == NULL || up == NULL) {
    if (down != NULL) {
      CFRelease(down);
    }
    if (up != NULL) {
      CFRelease(up);
    }
    return;
  }
  CGEventSetFlags(down, flags);
  CGEventSetFlags(up, flags);
  int32_t pid = (int32_t)getpid();
  CGEventSetIntegerValueField(down, kCGEventSourceUnixProcessID, pid);
  CGEventSetIntegerValueField(up, kCGEventSourceUnixProcessID, pid);
  CGEventPost(kCGAnnotatedSessionEventTap, down);
  CGEventPost(kCGAnnotatedSessionEventTap, up);
  CFRelease(down);
  CFRelease(up);
}

void onekit_replace_typed(int backs, int lefts) {
  usleep(40 * 1000);
  for (int index = 0; index < backs; index++) {
    post_key((CGKeyCode)51, 0);
  }
  post_key((CGKeyCode)9, kCGEventFlagMaskCommand);
  for (int index = 0; index < lefts; index++) {
    post_key((CGKeyCode)123, 0);
  }
}

int onekit_accessibility(int prompt) {
  @autoreleasepool {
    if (!prompt) {
      return AXIsProcessTrusted() ? 1 : 0;
    }
    NSDictionary *options = @{(__bridge NSString *)kAXTrustedCheckOptionPrompt : @YES};
    return AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)options) ? 1 : 0;
  }
}

int onekit_screen_granted(void) { return CGPreflightScreenCaptureAccess() ? 1 : 0; }

void onekit_screen_request(void) { CGRequestScreenCaptureAccess(); }

void onekit_open_privacy(const char *anchor) {
  @autoreleasepool {
    NSString *pane = anchor == NULL ? @"" : [NSString stringWithUTF8String:anchor];
    NSString *url = nil;
    if (@available(macOS 13.0, *)) {
      url = [NSString stringWithFormat:@"x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?%@", pane];
    } else {
      url = [NSString stringWithFormat:@"x-apple.systempreferences:com.apple.preference.security?%@", pane];
    }
    NSURL *target = [NSURL URLWithString:url];
    if (target != nil) {
      [[NSWorkspace sharedWorkspace] openURL:target];
    }
  }
}

int onekit_secure_input(void) { return IsSecureEventInputEnabled() ? 1 : 0; }

int onekit_frontmost_is_onekit(void) {
  @autoreleasepool {
    NSString *bundle = [[NSWorkspace sharedWorkspace] frontmostApplication].bundleIdentifier;
    return [bundle isEqualToString:@"com.alimed.onekit"] ? 1 : 0;
  }
}

int onekit_frontmost_pid(void) {
  @autoreleasepool {
    return (int)[[NSWorkspace sharedWorkspace] frontmostApplication].processIdentifier;
  }
}

int onekit_paste_into_pid(int pid) {
  if (pid <= 0) {
    return 0;
  }
  @autoreleasepool {
    NSRunningApplication *app = [NSRunningApplication runningApplicationWithProcessIdentifier:pid];
    if (app == nil || [app.bundleIdentifier isEqualToString:@"com.alimed.onekit"]) {
      return 0;
    }
    BOOL activated = [app activateWithOptions:NSApplicationActivateIgnoringOtherApps];
    if (!activated) {
      return 0;
    }
  }
  usleep(80 * 1000);
  post_key((CGKeyCode)9, kCGEventFlagMaskCommand);
  return 1;
}

int onekit_pasteboard(char *types_out, size_t types_cap, char *source_out, size_t source_cap, uint64_t *change) {
  @autoreleasepool {
    NSPasteboard *board = [NSPasteboard generalPasteboard];
    if (change != NULL) {
      *change = (uint64_t)board.changeCount;
    }
    NSMutableArray<NSString *> *lines = [NSMutableArray array];
    for (NSPasteboardType type in board.types) {
      if (type.length > 0) {
        [lines addObject:type];
      }
    }
    NSString *source = [board stringForType:@"org.nspasteboard.source"];
    copy_utf8(source_out, source_cap, source ?: @"");
    copy_utf8(types_out, types_cap, [lines componentsJoinedByString:@"\n"]);
    return 0;
  }
}

int onekit_ocr_languages(char *out, size_t out_cap, char *err, size_t err_cap) {
  @autoreleasepool {
    NSError *error = nil;
    NSArray<NSString *> *tags = [VNRecognizeTextRequest
        supportedRecognitionLanguagesForTextRecognitionLevel:VNRequestTextRecognitionLevelAccurate
                                                     revision:text_revision()
                                                        error:&error];
    if (tags.count == 0) {
      tags = @[ @"en-US", @"en-GB", @"fr-FR", @"de-DE", @"es-ES", @"pt-BR", @"it-IT", @"zh-Hans", @"zh-Hant", @"ja-JP", @"ko-KR" ];
    }
    NSMutableString *body = [NSMutableString string];
    NSLocale *locale = [NSLocale currentLocale];
    for (NSString *tag in tags) {
      NSString *name = [locale displayNameForKey:NSLocaleIdentifier value:tag] ?: tag;
      [body appendFormat:@"%@\t%@\n", tag, name];
    }
    if (body.length >= out_cap) {
      return write_error(err, err_cap, @"The language list did not fit.");
    }
    copy_utf8(out, out_cap, body);
    (void)error;
    return 0;
  }
}

int onekit_ocr_png(const uint8_t *bytes, size_t len, const char *language, char *out, size_t out_cap, char *err, size_t err_cap) {
  @autoreleasepool {
    if (bytes == NULL || len == 0) {
      return write_error(err, err_cap, @"That image is empty.");
    }
    NSData *data = [NSData dataWithBytes:bytes length:len];
    VNRecognizeTextRequest *request = [[VNRecognizeTextRequest alloc] init];
    request.recognitionLevel = VNRequestTextRecognitionLevelAccurate;
    request.usesLanguageCorrection = YES;
    request.revision = text_revision();
    if (language != NULL && language[0] != 0) {
      request.recognitionLanguages = @[ [NSString stringWithUTF8String:language] ];
    }
    VNImageRequestHandler *handler = [[VNImageRequestHandler alloc] initWithData:data options:@{}];
    NSError *error = nil;
    BOOL ok = [handler performRequests:@[ request ] error:&error];
    if (!ok) {
      NSString *message = error.localizedDescription ?: @"Apple Vision could not read that image.";
      return write_error(err, err_cap, message);
    }
    NSArray<VNRecognizedTextObservation *> *results = request.results ?: @[];
    NSArray<VNRecognizedTextObservation *> *sorted =
        [results sortedArrayUsingComparator:^NSComparisonResult(VNRecognizedTextObservation *left, VNRecognizedTextObservation *right) {
          CGFloat left_y = CGRectGetMaxY(left.boundingBox);
          CGFloat right_y = CGRectGetMaxY(right.boundingBox);
          if (fabs(left_y - right_y) > 0.012) {
            return left_y < right_y ? NSOrderedDescending : NSOrderedAscending;
          }
          CGFloat left_x = CGRectGetMinX(left.boundingBox);
          CGFloat right_x = CGRectGetMinX(right.boundingBox);
          if (left_x < right_x) {
            return NSOrderedAscending;
          }
          if (left_x > right_x) {
            return NSOrderedDescending;
          }
          return NSOrderedSame;
        }];
    NSMutableString *text = [NSMutableString string];
    for (VNRecognizedTextObservation *observation in sorted) {
      VNRecognizedText *best = [[observation topCandidates:1] firstObject];
      if (best.string.length == 0) {
        continue;
      }
      if (text.length > 0) {
        [text appendString:@"\n"];
      }
      [text appendString:best.string];
    }
    const char *utf8 = text.UTF8String ?: "";
    if (strlen(utf8) >= out_cap) {
      return write_error(err, err_cap, @"The recognized text is too long.");
    }
    copy_utf8(out, out_cap, text);
    return 0;
  }
}
