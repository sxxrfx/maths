//! What macOS does for the app: the reminder, and opening it at login. Both are off until asked for.
//!
//! macOS keeps the reminder and shows it whether or not the app is open. What it says changes
//! as sections are finished, so whoever changes the data, the app or a command, starts this
//! program once more to hand the new words over. It takes no window and ends when macOS has them.

use std::{
    fs::File,
    io::{Read, Seek, Write},
    os::unix::{fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};

use block2::{DynBlock, RcBlock};
use dispatch2::DispatchQueue;
use maths::{
    launch, plan,
    record::Record,
    store::{Result, Store, refuse},
    today::Today,
};
use objc2::{
    ClassType, class, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool, ProtocolObject},
};
use objc2_app_kit::{NSColor, NSWorkspace};
use objc2_foundation::{
    NSArray, NSBundle, NSDateComponents, NSError, NSObject, NSObjectProtocol, NSString,
    NSUserDefaults,
};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNCalendarNotificationTrigger, UNMutableNotificationContent,
    UNNotificationRequest, UNNotificationResponse, UNNotificationSound, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};

use crate::{APP, app, apple};

/// Night, as the user set it. The app itself can say so only once it has started.
pub fn dark() -> bool {
    let set = NSUserDefaults::standardUserDefaults()
        .stringForKey(&NSString::from_str("AppleInterfaceStyle"));
    set.is_some_and(|set| set.to_string() == "Dark")
}

/// Whether the user asked macOS for less motion.
pub fn still() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

pub fn colour(hex: u32) -> Retained<NSColor> {
    let part = |shift: u32| f64::from(hex >> shift & 0xff) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(part(16), part(8), part(0), 1.0)
}

// ---- The reminder ------------------------------------------------------------

/// The word that makes this program hand the reminder over.
pub const REMIND: &str = "remind";
pub const REFUSED: &str =
    "macOS does not let Maths remind you. Allow it in System Settings, under Notifications.";
pub const REMIND_AT: &str = "08:30";

/// Only a real app has an identity that macOS will remind or open for.
fn bundled() -> bool {
    apple::load(apple::FOUNDATION);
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
    pub fn plan(record: &Record, today: &Today) -> Option<Self> {
        let (hour, minute) = record.setting("remind")?.split_once(':')?;
        let lead = today.next.as_ref()?;
        let study = plan::pace(record);
        let weekdays = (0..7)
            .filter(|&day| study[day] > 0)
            .map(|day| (day as isize + 1) % 7 + 1)
            .collect();
        Some(Self {
            hour: hour.parse().ok()?,
            minute: minute.parse().ok()?,
            weekdays,
            title: today.subjects[lead.subject].name.clone(),
            text: lead.line(),
        })
    }

    /// All of it in one text, to compare with what macOS was told before.
    pub fn words(&self) -> String {
        let Self {
            hour,
            minute,
            weekdays,
            title,
            text,
        } = self;
        format!("{hour}:{minute:02} {weekdays:?} {title}: {text}")
    }
}

/// What macOS was last told; nothing at first.
fn told(home: &Path) -> PathBuf {
    home.join("reminder")
}

/// Starts this program once more to hand the reminder over, if macOS was told another.
pub fn ask_again(home: &Path, words: &str) -> Option<Child> {
    if std::fs::read_to_string(told(home)).unwrap_or_default() == words {
        return None;
    }
    let here = std::env::current_exe().ok()?.canonicalize().ok()?;
    let mut again = Command::new(here);
    again
        .arg0(APP)
        .arg(REMIND)
        .env("MATHS_HOME", home)
        .process_group(0);
    again
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    again.spawn().ok()
}

/// After a command changed the data while the app was closed.
pub fn data_changed(home: &PathBuf) {
    let Ok(store) = Store::open(home) else { return };
    if store.record.setting("remind").is_some() || told(home).exists() {
        let reminder = Reminder::plan(&store.record, &Today::load(&store));
        ask_again(
            home,
            &reminder.map_or_else(String::new, |reminder| reminder.words()),
        );
    }
}

/// Hands the reminder over to macOS and waits until it has it.
pub fn hand_over(home: &PathBuf) -> Result<()> {
    let mut file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(told(home))?;
    // One at a time, and each with the data as it is by then.
    file.lock()?;
    let store = Store::open(home)?;
    let reminder = Reminder::plan(&store.record, &Today::load(&store));
    let words = reminder.as_ref().map_or_else(String::new, Reminder::words);
    let mut before = String::new();
    file.read_to_string(&mut before)?;
    if before == words {
        return Ok(());
    }
    if bundled() && !launch::trying_out() {
        tell(reminder.as_ref())?;
    }
    file.set_len(0)?;
    file.rewind()?;
    file.write_all(words.as_bytes())?;
    Ok(())
}

define_class!(
    /// Clicking a reminder opens the panel, if the app is open already.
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

pub fn hear_clicks() {
    if bundled() && !launch::trying_out() {
        apple::load(apple::NOTIFICATIONS);
        let center = UNUserNotificationCenter::currentNotificationCenter();
        CLICKS.with(|clicks| center.setDelegate(Some(ProtocolObject::from_ref(&**clicks))));
    }
}

/// Replaces what macOS was told before. It asks the user the first time there is something to say.
fn tell(reminder: Option<&Reminder>) -> Result<()> {
    /// Long enough to read macOS's question. Later the next change asks for the answer.
    const ANSWER: Duration = Duration::from_secs(120);
    const DONE: Duration = Duration::from_secs(10);
    apple::load(apple::NOTIFICATIONS);
    let center = UNUserNotificationCenter::currentNotificationCenter();
    let (say, said) = mpsc::channel();
    if reminder.is_some() {
        let say = say.clone();
        let asked = RcBlock::new(move |yes: Bool, _: *mut NSError| _ = say.send(yes.as_bool()));
        center.requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
            &asked,
        );
        if said.recv_timeout(ANSWER) != Ok(true) {
            return refuse(REFUSED);
        }
    }
    center.removeAllPendingNotificationRequests();
    if let Some(reminder) = reminder {
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(&reminder.title));
        content.setBody(&NSString::from_str(&reminder.text));
        content.setSound(Some(&UNNotificationSound::defaultSound()));
        for &weekday in &reminder.weekdays {
            let when = NSDateComponents::new();
            when.setWeekday(weekday);
            when.setHour(reminder.hour);
            when.setMinute(reminder.minute);
            let trigger = UNCalendarNotificationTrigger::triggerWithDateMatchingComponents_repeats(
                &when, true,
            );
            let name = NSString::from_str(&format!("study-{weekday}"));
            let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
                &name,
                &content,
                Some(&trigger),
            );
            center.addNotificationRequest_withCompletionHandler(&request, None);
        }
    }
    // macOS answers in the order it was asked, so by then it has all of the above.
    let wanted = reminder.map_or(0, |reminder| reminder.weekdays.len());
    let listed = RcBlock::new(
        move |waiting: std::ptr::NonNull<NSArray<UNNotificationRequest>>| {
            // SAFETY: macOS passes a list that lives through the call.
            _ = say.send(unsafe { waiting.as_ref() }.len() == wanted);
        },
    );
    center.getPendingNotificationRequestsWithCompletionHandler(&listed);
    match said.recv_timeout(DONE) {
        Ok(true) => Ok(()),
        _ => refuse("macOS did not take the reminder."),
    }
}

// ---- Login -------------------------------------------------------------------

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

pub fn open_at_login(on: bool) -> Result<()> {
    let (Some(service), false) = (service(), launch::trying_out()) else {
        return refuse("Only the finished app can open at login.");
    };
    if login() == Some(on) {
        return Ok(());
    }
    // SAFETY: both take a place for an error and return whether they worked.
    let done: std::result::Result<(), Retained<NSError>> = unsafe {
        if on {
            msg_send![&*service, registerAndReturnError: _]
        } else {
            msg_send![&*service, unregisterAndReturnError: _]
        }
    };
    if let Err(error) = done {
        return refuse(error.localizedDescription().to_string());
    }
    if login() == Some(on) {
        return Ok(());
    }
    refuse("macOS waits for you: allow Maths in System Settings, under Login Items.")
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
