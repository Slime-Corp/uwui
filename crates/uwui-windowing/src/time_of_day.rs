//! The time of day as the system gives it, read anew each time: UTC from the system's clock, and the zone where
//! the person is now, its name and how far it is from UTC.
//!
//! - Linux and macOS: the C library, which reads the variable `TZ`, else the link `/etc/localtime`.
//! - Windows: the zone that the person chose in the system's settings.

use std::time::{Duration, SystemTime};

use uwui_types::time::TimeOfDay;

/// The time of day now, where the person is.
#[must_use]
pub fn time_of_day() -> TimeOfDay {
    // Before 1970 is a clock never set: the start of 1970 then.
    let utc = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or(Duration::ZERO);
    let (zone, offset) = platform::zone(utc);
    TimeOfDay::new(utc, zone, offset)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod platform {
    use std::time::Duration;

    /// The zone's name, and how far ahead of UTC it is at `utc`, in seconds.
    pub(super) fn zone(utc: Duration) -> (String, i32) {
        (name(), offset(utc))
    }

    fn offset(utc: Duration) -> i32 {
        let Ok(time) = libc::time_t::try_from(utc.as_secs()) else {
            return 0;
        };
        #[expect(unsafe_code, reason = "calls of the C library")]
        // SAFETY: `tm` holds numbers and a pointer that may be null, so zeros make one; both pointers are to live, aligned values of this thread's. What both calls read of the process, the
        // variable `TZ`, changes through `set_var` alone, whose caller answers for it. `tzset` reads a zone
        // changed since, which `localtime_r` does not do by itself.
        let local = unsafe {
            libc::tzset();
            let mut local: libc::tm = std::mem::zeroed();
            let read = libc::localtime_r(&raw const time, &raw mut local);
            (!read.is_null()).then_some(local)
        };
        local.map_or(0, |local| i32::try_from(local.tm_gmtoff).unwrap_or(0))
    }

    fn name() -> String {
        let link = || std::fs::read_link("/etc/localtime").ok();
        let set = std::env::var("TZ").ok().map(|zone| {
            // To the C library, the zone set and empty is UTC.
            if zone.is_empty() { "UTC".into() } else { zone }
        });
        let named = set.or_else(|| link()?.into_os_string().into_string().ok());
        super::zone_named(&named.unwrap_or_default()).to_owned()
    }
}

/// The zone that `named` names, a value of `TZ` or the path of its file; nothing for a rule written in full, as
/// `CET-1CEST`, or a path that names none.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn zone_named(named: &str) -> &str {
    let named = named.strip_prefix(':').unwrap_or(named);
    if let Some((_, zone)) = named.rsplit_once("zoneinfo/") {
        return zone;
    }
    // A rule has a comma wherever it has a slash, before the hour of a change.
    let is_zone = named.contains('/') && !named.starts_with('/') && !named.contains(',');
    if is_zone || named == "UTC" { named } else { "" }
}

#[cfg(windows)]
mod platform {
    use std::time::Duration;

    use windows_sys::Win32::System::Time::{
        DYNAMIC_TIME_ZONE_INFORMATION, GetDynamicTimeZoneInformation, TIME_ZONE_ID_INVALID,
    };

    /// What the call answers while the zone's summer time holds.
    const SUMMER: u32 = 2;
    /// What it answers while the zone's standard time holds, for one that has a summer time.
    const STANDARD: u32 = 1;

    /// The zone's name, and how far ahead of UTC it is now, in seconds.
    pub(super) fn zone(_: Duration) -> (String, i32) {
        let mut zone = DYNAMIC_TIME_ZONE_INFORMATION::default();
        #[expect(unsafe_code, reason = "a call to Windows' API")]
        // SAFETY: the pointer is to a live, aligned structure that the call writes.
        let season = unsafe { GetDynamicTimeZoneInformation(&raw mut zone) };
        if season == TIME_ZONE_ID_INVALID {
            return (String::new(), 0);
        }
        // In minutes, and how far UTC is ahead of the zone.
        let bias = zone.Bias
            + match season {
                SUMMER => zone.DaylightBias,
                STANDARD => zone.StandardBias,
                _ => 0,
            };
        let name = &zone.TimeZoneKeyName;
        let end = name.iter().position(|&unit| unit == 0);
        let name = String::from_utf16_lossy(&name[..end.unwrap_or(name.len())]);
        (name, bias.saturating_mul(-60))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_of_day_is_the_systems_in_a_zone_of_the_world() {
        let before = SystemTime::now();
        let time = time_of_day();
        let read = SystemTime::UNIX_EPOCH + time.utc;
        assert!(read >= before && read <= SystemTime::now());
        assert!(time.offset.abs() <= 14 * 3600, "{time:?}");
        assert_eq!(time.offset % 60, 0, "{time:?}");
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn the_zone_is_named_from_its_variable_or_its_files_path() {
        for (given, zone) in [
            ("/usr/share/zoneinfo/Europe/Paris", "Europe/Paris"),
            (
                "/var/db/timezone/zoneinfo/America/New_York",
                "America/New_York",
            ),
            (":Asia/Tokyo", "Asia/Tokyo"),
            ("UTC", "UTC"),
            ("Etc/GMT+5", "Etc/GMT+5"),
            ("CET-1CEST,M3.5.0,M10.5.0/3", ""),
            ("/etc/my-zone", ""),
            ("", ""),
        ] {
            assert_eq!(zone_named(given), zone, "{given}");
        }
    }

    /// In a program of its own, whose variable this may choose.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn the_offset_is_the_one_of_the_zone_that_the_program_is_in() {
        const ASKED: &str = "UWUI_TEST_OFFSET";
        if let Ok(offset) = std::env::var(ASKED) {
            let time = time_of_day();
            assert_eq!(time.offset.to_string(), offset);
            if std::env::var("TZ").is_ok_and(|zone| zone.is_empty()) {
                assert_eq!(time.zone, "UTC");
            }
            return;
        }
        let name = "time_of_day::tests::the_offset_is_the_one_of_the_zone_that_the_program_is_in";
        // Rules written in full, which need no file of the system's.
        let zones = [
            ("XYZ-5:30", "19800"),
            ("ABC+9:30", "-34200"),
            ("UTC0", "0"),
            ("", "0"),
        ];
        for (zone, offset) in zones {
            let status = std::process::Command::new(std::env::current_exe().expect("this test"))
                .args([name, "--exact"])
                .env("TZ", zone)
                .env(ASKED, offset)
                .status();
            assert!(status.expect("it runs").success(), "{zone}");
        }
    }
}
