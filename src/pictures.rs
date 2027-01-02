//! Covers and video pictures: where each is to be had, and the copies kept beside the record.
//! Nobody waits for one. What is missing is drawn, and fetched meanwhile for the next time.

use std::{
    collections::HashSet,
    fs, io,
    io::Write as _,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, SystemTime},
};

use crate::record::{Video, sum};

/// How long a picture that could not be had is left alone.
const LATER: Duration = Duration::from_secs(24 * 60 * 60);
/// The same when nobody answered at all, as without the net.
const SOON: Duration = Duration::from_secs(10 * 60);
/// Smaller than any real picture. Open Library sends such a dot where it has no cover.
const LEAST: usize = 600;

/// Where a video's picture is.
pub fn of_video(video: &Video) -> Option<String> {
    let own = video.image.clone();
    own.or_else(|| {
        Some(format!(
            "https://i.ytimg.com/vi/{}/hq720.jpg",
            youtube(&video.url)?
        ))
    })
}

/// The id of a video on YouTube.
fn youtube(link: &str) -> Option<&str> {
    let rest = link
        .split_once("youtube.com/watch?")
        .and_then(|(_, query)| query.split('&').find_map(|pair| pair.strip_prefix("v=")))
        .or_else(|| link.split_once("youtu.be/").map(|(_, rest)| rest))?;
    let own = |letter: char| letter.is_ascii_alphanumeric() || "-_".contains(letter);
    let id = rest.split(|letter| !own(letter)).next()?;
    (!id.is_empty()).then_some(id)
}

/// Where else a picture may be if it is not there: older videos have only a smaller one.
fn instead(link: &str) -> Option<String> {
    let small = link.strip_suffix("/hq720.jpg")?;
    Some(format!("{small}/mqdefault.jpg"))
}

/// The same cover large enough for the top of a page.
fn large(link: &str) -> String {
    match link.strip_suffix("-M.jpg") {
        Some(start) if link.contains("covers.openlibrary.org") => {
            format!("{start}-L.jpg?default=false")
        }
        _ => link.into(),
    }
}

/// The folder the copies are in.
pub fn folder(home: &Path) -> PathBuf {
    home.join("pictures")
}

/// Where the copy of a picture is, or will be.
pub fn file(home: &Path, link: &str) -> PathBuf {
    folder(home).join(format!("{:016x}", sum(link.as_bytes())))
}

fn failed(file: &Path) -> PathBuf {
    file.with_extension("none")
}

/// Those of these pictures that are not here and are worth asking for now, each once.
pub fn missing(home: &Path, links: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let wanted = |link: &String| {
        let file = file(home, link);
        let tried = fs::metadata(failed(&file)).and_then(|file| file.modified());
        let tried = tried.is_ok_and(|at| {
            let since = SystemTime::now().duration_since(at);
            since.is_ok_and(|since| since < LATER)
        });
        reachable(link) && !file.exists() && !tried
    };
    links
        .into_iter()
        .filter(|link| seen.insert(link.clone()) && wanted(link))
        .collect()
}

/// Whether this is an address that can be handed on.
fn reachable(link: &str) -> bool {
    let start = ["https://", "http://", "file:///"];
    start.iter().any(|start| link.starts_with(start))
        && !link.contains(|letter: char| letter.is_control() || "\"\\".contains(letter))
}

/// Fetches pictures and says how many came. It takes as long as the net does, so it is for a
/// thread of its own.
pub fn fetch(home: &Path, links: &[String]) -> io::Result<usize> {
    let folder = folder(home);
    fs::create_dir_all(&folder)?;
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700))?;
    let first: Vec<_> = links.iter().map(|link| (link, large(link))).collect();
    let left = take(home, &first)?;
    let second = left
        .iter()
        .filter_map(|(link, _)| Some((*link, instead(link)?)))
        .collect::<Vec<_>>();
    let silent: HashSet<_> = take(home, &second)?
        .into_iter()
        .chain(left)
        .filter_map(|(link, answered)| (!answered).then_some(link))
        .collect();
    let mut came = 0;
    for link in links {
        let file = file(home, link);
        if file.exists() {
            came += 1;
            _ = fs::remove_file(failed(&file));
        } else {
            let left_alone = fs::File::create(failed(&file))?;
            if silent.contains(link) {
                left_alone.set_modified(SystemTime::now() - (LATER - SOON))?;
            }
        }
    }
    Ok(came)
}

/// Asks for each picture at an address, keeps those that came, and gives back the others, each
/// with whether anybody answered.
fn take<'a>(home: &Path, links: &[(&'a String, String)]) -> io::Result<Vec<(&'a String, bool)>> {
    if links.is_empty() {
        return Ok(Vec::new());
    }
    let part = |link: &str| file(home, link).with_extension(format!("{}.part", std::process::id()));
    let mut curl = Command::new("/usr/bin/curl")
        .args(["--silent", "--fail", "--location", "--parallel"])
        .args(["--parallel-max", "6", "--connect-timeout", "10"])
        .args(["--max-time", "60", "--max-filesize", "4000000"])
        .args(["--proto", "=https,http,file", "--config", "-"])
        .args(["--write-out", "%{http_code} %{filename_effective}\n"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    if let Some(mut list) = curl.stdin.take() {
        for (link, address) in links {
            let to = part(link);
            writeln!(list, "url = \"{address}\"\noutput = \"{}\"", to.display())?;
        }
    }
    let answers = curl.wait_with_output()?.stdout;
    let answers = String::from_utf8_lossy(&answers);
    let mut left = Vec::new();
    for (link, _) in links {
        let part = part(link);
        let good = fs::read(&part).is_ok_and(|bytes| is_picture(&bytes));
        if good {
            fs::rename(&part, file(home, link))?;
        } else {
            _ = fs::remove_file(&part);
            let silent = format!("000 {}", part.display());
            let answered = link.starts_with("file:") || !answers.lines().any(|line| line == silent);
            left.push((*link, answered));
        }
    }
    Ok(left)
}

fn is_picture(bytes: &[u8]) -> bool {
    let starts: [&[u8]; 4] = [b"\xff\xd8\xff", b"\x89PNG", b"RIFF", b"GIF8"];
    bytes.len() >= LEAST && starts.iter().any(|start| bytes.starts_with(start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_video_has_the_picture_of_its_address() {
        let id = |link| youtube(link).map(ToOwned::to_owned);
        for link in [
            "https://www.youtube.com/watch?v=ab-C_1",
            "https://www.youtube.com/watch?t=3&v=ab-C_1&list=x",
            "https://youtu.be/ab-C_1?t=4",
        ] {
            assert_eq!(id(link).as_deref(), Some("ab-C_1"), "{link}");
        }
        assert_eq!(id("https://example.org/v"), None);
        assert_eq!(id("https://youtu.be/"), None);
    }

    #[test]
    fn a_cover_is_asked_for_in_its_large_size() {
        let small = "https://covers.openlibrary.org/b/id/7-M.jpg";
        assert!(large(small).starts_with("https://covers.openlibrary.org/b/id/7-L.jpg"));
        let other = "https://example.org/a-M.jpg";
        assert_eq!(large(other), other);
    }

    #[test]
    fn without_the_net_it_is_tried_again_soon() {
        let home = std::env::temp_dir().join(format!("maths-net-{}", std::process::id()));
        let away = "http://127.0.0.1:1/a.jpg".to_owned();
        let gone = format!("file://{}/nothing.png", home.display());
        let links = [away.clone(), gone.clone()];
        assert_eq!(fetch(&home, &links).unwrap(), 0);
        assert!(missing(&home, links).is_empty(), "both were just asked for");
        let age = |link: &str| {
            let at = fs::metadata(failed(&file(&home, link))).unwrap().modified();
            at.unwrap().elapsed().unwrap()
        };
        assert!(age(&away) > LATER - 2 * SOON, "soon");
        assert!(age(&gone) < SOON, "the day after");
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn an_address_that_could_say_more_than_one_thing_is_not_used() {
        assert!(reachable("https://example.org/c.jpg"));
        for link in ["ftp://a", "https://a\"\noutput=\"/b", "/a/b.jpg", ""] {
            assert!(!reachable(link), "{link}");
        }
    }
}
