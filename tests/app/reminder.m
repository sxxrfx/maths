// Stands in for macOS's notification centre, so that handing a reminder over can be checked
// without a question on the user's screen. Every call is written to the file $REMINDER_LOG.
#import <Foundation/Foundation.h>
#import <UserNotifications/UserNotifications.h>
#import <objc/runtime.h>

static NSMutableArray *waiting;

static void say(NSString *line) {
    FILE *log = fopen(getenv("REMINDER_LOG"), "a");
    fprintf(log, "%s\n", line.UTF8String);
    fclose(log);
}

static void put(NSString *name, id block) {
    Method method = class_getInstanceMethod(UNUserNotificationCenter.class, NSSelectorFromString(name));
    // Without the stand-in the real one would ask the user.
    if (!method) _exit(3);
    method_setImplementation(method, imp_implementationWithBlock(block));
}

__attribute__((constructor)) static void stand_in(void) {
    if (!getenv("REMINDER_LOG")) _exit(3);
    waiting = [NSMutableArray new];
    put(@"requestAuthorizationWithOptions:completionHandler:", ^(id center, NSUInteger options, void (^done)(BOOL, NSError *)) {
        BOOL yes = !getenv("REMINDER_REFUSED");
        say([NSString stringWithFormat:@"asked for permission, answered %@", yes ? @"yes" : @"no"]);
        done(yes, nil);
    });
    put(@"removeAllPendingNotificationRequests", ^(id center) {
        say(@"forgot the earlier reminders");
        [waiting removeAllObjects];
    });
    put(@"addNotificationRequest:withCompletionHandler:", ^(id center, UNNotificationRequest *request, void (^done)(NSError *)) {
        UNCalendarNotificationTrigger *when = (id)request.trigger;
        say([NSString stringWithFormat:@"%@: weekday %ld at %02ld:%02ld, every week %@, says \"%@: %@\"", request.identifier,
            (long)when.dateComponents.weekday, (long)when.dateComponents.hour, (long)when.dateComponents.minute,
            when.repeats ? @"yes" : @"no", request.content.title, request.content.body]);
        [waiting addObject:request];
        if (done) done(nil);
    });
    put(@"getPendingNotificationRequestsWithCompletionHandler:", ^(id center, void (^done)(NSArray *)) {
        done([waiting copy]);
    });
}
