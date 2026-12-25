//! What macOS does for the app: the reminder, and opening it at login. Both are off until asked for.

use block2::{DynBlock, RcBlock};
use dispatch2::DispatchQueue;
use maths::{
    plan,
    store::{Result, Store, refuse},
    today::Today,
};
use objc2::{
    ClassType, class, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool, ProtocolObject},
};
use objc2_foundation::{NSBundle, NSDateComponents, NSError, NSObject, NSObjectProtocol, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNCalendarNotificationTrigger, UNMutableNotificationContent,
    UNNotificationRequest, UNNotificationResponse, UNNotificationSound, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};

use crate::{app, apple};

pub const REMIND_AT: &str = "08:30";

/// Only a real app has an identity that macOS will remind or open for.
fn bundled() -> bool {
    NSBundle::mainBundle().bundleIdentifier().is_some()
}

/// One notification on every study day. The order only moves when something is recorded, so
/// what it says stays true until then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reminder {
    hour: isize,
    minute: isize,
    /// 1 is Sunday, as macOS counts.
    weekdays: Vec<isize>,
    title: String,
    text: String,
}

impl Reminder {
    pub fn plan(store: &Store) -> Result<Option<Self>> {
        let Some(time) = store.setting("remind")? else {
            return Ok(None);
        };
        let clock = time
            .split_once(':')
            .and_then(|(hour, minute)| Some((hour.parse().ok()?, minute.parse().ok()?)));
        let today = Today::load(store)?;
        let (Some((hour, minute)), Some(lead)) = (clock, &today.next) else {
            return Ok(None);
        };
        let study = plan::pace(store)?;
        let weekdays = (0..7)
            .filter(|&day| study[day] > 0)
            .map(|day| (day as isize + 1) % 7 + 1)
            .collect();
        Ok(Some(Self {
            hour,
            minute,
            weekdays,
            title: today.subjects[lead.subject].name.clone(),
            text: format!("{} {}", lead.label, lead.title).trim().to_owned(),
        }))
    }
}

define_class!(
    /// Clicking a reminder opens the panel.
    #[unsafe(super(NSObject))]
    struct Clicks;

    unsafe impl NSObjectProtocol for Clicks {}

    unsafe impl UNUserNotificationCenterDelegate for Clicks {
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn clicked(
            &self,
            _: &UNUserNotificationCenter,
            _: &UNNotificationResponse,
            done: &DynBlock<dyn Fn()>,
        ) {
            DispatchQueue::main().exec_async(app::show);
            done.call(());
        }
    }
);

thread_local! {
    // SAFETY: NSObject's own way to make one.
    static CLICKS: Retained<Clicks> = unsafe { msg_send![Clicks::class(), new] };
}

/// Replaces what macOS was asked before. Asks for permission the first time there is something to say.
pub fn remind(reminder: Option<&Reminder>) {
    if !bundled() {
        return;
    }
    apple::load(apple::NOTIFICATIONS);
    let center = UNUserNotificationCenter::currentNotificationCenter();
    CLICKS.with(|clicks| center.setDelegate(Some(ProtocolObject::from_ref(&**clicks))));
    center.removeAllPendingNotificationRequests();
    let Some(reminder) = reminder else { return };
    // Whether they agree is theirs to change later in System Settings, so the answer is not needed.
    let asked = RcBlock::new(|_: Bool, _: *mut NSError| {});
    center.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
        &asked,
    );
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&reminder.title));
    content.setBody(&NSString::from_str(&reminder.text));
    content.setSound(Some(&UNNotificationSound::defaultSound()));
    for &weekday in &reminder.weekdays {
        let when = NSDateComponents::new();
        when.setWeekday(weekday);
        when.setHour(reminder.hour);
        when.setMinute(reminder.minute);
        let trigger =
            UNCalendarNotificationTrigger::triggerWithDateMatchingComponents_repeats(&when, true);
        let name = NSString::from_str(&format!("study-{weekday}"));
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &name,
            &content,
            Some(&trigger),
        );
        center.addNotificationRequest_withCompletionHandler(&request, None);
    }
}

/// `SMAppService.mainApp`, which macOS uses for opening an app at login.
fn service() -> Option<Retained<AnyObject>> {
    if !bundled() {
        return None;
    }
    apple::load(apple::SERVICES);
    // SAFETY: the class and its method exist since macOS 13, the oldest the app allows.
    unsafe { msg_send![class!(SMAppService), mainAppService] }
}

/// Whether the app opens at login; `None` when it cannot, as in a build folder.
pub fn login() -> Option<bool> {
    const ENABLED: isize = 1;
    // SAFETY: `status` takes nothing and returns an integer.
    let status: isize = unsafe { msg_send![&*service()?, status] };
    Some(status == ENABLED)
}

pub fn toggle_login() -> Result<()> {
    let (Some(service), Some(on)) = (service(), login()) else {
        return refuse("Only the finished app can open at login.");
    };
    // SAFETY: both take a place for an error and return whether they worked.
    let done: std::result::Result<(), Retained<NSError>> = unsafe {
        if on {
            msg_send![&*service, unregisterAndReturnError: _]
        } else {
            msg_send![&*service, registerAndReturnError: _]
        }
    };
    done.or_else(|error| refuse(error.localizedDescription().to_string()))
}

/// Whether macOS opened the app because the user logged in.
pub fn opened_at_login() -> bool {
    const PROPERTY: u32 = u32::from_be_bytes(*b"prdt");
    const LOGIN: u32 = u32::from_be_bytes(*b"lgit");
    // SAFETY: plain getters, each of which may return nothing.
    unsafe {
        let manager: Retained<AnyObject> =
            msg_send![class!(NSAppleEventManager), sharedAppleEventManager];
        let event: Option<Retained<AnyObject>> = msg_send![&*manager, currentAppleEvent];
        let Some(event) = event else { return false };
        let reason: Option<Retained<AnyObject>> =
            msg_send![&*event, paramDescriptorForKeyword: PROPERTY];
        let Some(reason) = reason else { return false };
        let code: u32 = msg_send![&*reason, enumCodeValue];
        code == LOGIN
    }
}
