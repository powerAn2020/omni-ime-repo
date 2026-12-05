//! Offline Gregorian & Chinese Lunar calendar calculations (1900–2100).

/// Bit-packed lunar year data for years 1900..=2100.
/// - Bits 0..=3: leap month (1..=12, or 0 if none)
/// - Bits 4..=15: 30-day (1) vs 29-day (0) flags for months 1..=12 (bit 15 = month 1)
/// - Bit 16: 30-day (1) vs 29-day (0) flag for the leap month
#[rustfmt::skip]
const LUNAR_INFO: [u32; 201] = [
    0x04bd8, 0x04ae0, 0x0a570, 0x054d5, 0x0d260, 0x0d950, 0x16554, 0x056a0, 0x09ad0, 0x055d2, // 1900-1909
    0x04ae0, 0x0a5b6, 0x0a4d0, 0x0d250, 0x1d255, 0x0b540, 0x0d6a0, 0x0ada2, 0x095b0, 0x14977, // 1910-1919
    0x04970, 0x0a4b0, 0x0b4b5, 0x06a50, 0x06d40, 0x1ab54, 0x02b60, 0x09570, 0x052f2, 0x04970, // 1920-1929
    0x06566, 0x0d4a0, 0x0ea50, 0x06e95, 0x05ad0, 0x02b60, 0x186e3, 0x092e0, 0x1c8d7, 0x0c950, // 1930-1939
    0x0d4a0, 0x1d8a6, 0x0b550, 0x056a0, 0x1a5b4, 0x025d0, 0x092d0, 0x0d2b2, 0x0a950, 0x0b557, // 1940-1949
    0x06ca0, 0x0b550, 0x15355, 0x04da0, 0x0a5b0, 0x14573, 0x052b0, 0x0a9a8, 0x0e950, 0x06aa0, // 1950-1959
    0x0aea6, 0x0ab50, 0x04b60, 0x0aae4, 0x0a570, 0x05260, 0x0f263, 0x0d950, 0x05b57, 0x056a0, // 1960-1969
    0x096d0, 0x04dd5, 0x04ad0, 0x0a4d0, 0x0d4d4, 0x0d250, 0x0d558, 0x0b540, 0x0b6a0, 0x195a6, // 1970-1979
    0x095b0, 0x049b0, 0x0a974, 0x0a4b0, 0x0b27a, 0x06a50, 0x06d40, 0x0af46, 0x0ab60, 0x09570, // 1980-1989
    0x04af5, 0x04970, 0x064b0, 0x074a3, 0x0ea50, 0x06b58, 0x055c0, 0x0ab60, 0x096d5, 0x092e0, // 1990-1999
    0x0c960, 0x0d954, 0x0d4a0, 0x0da50, 0x07552, 0x056a0, 0x0abb7, 0x025d0, 0x092d0, 0x0cab5, // 2000-2009
    0x0a950, 0x0b4a0, 0x0baa4, 0x0ad50, 0x055d9, 0x04ba0, 0x0a5b0, 0x15176, 0x052b0, 0x0a930, // 2010-2019
    0x07954, 0x06aa0, 0x0ad50, 0x05b52, 0x04b60, 0x0a6e6, 0x0a4e0, 0x0d260, 0x0ea65, 0x0d530, // 2020-2029
    0x05aa0, 0x076a3, 0x096d0, 0x04afb, 0x04ad0, 0x0a4d0, 0x1d0b6, 0x0d250, 0x0d520, 0x0dd45, // 2030-2039
    0x0b5a0, 0x056d0, 0x055b2, 0x049b0, 0x0a577, 0x0a4b0, 0x0aa50, 0x1b255, 0x06d20, 0x0ada0, // 2040-2049
    0x14b63, 0x09370, 0x049f8, 0x04970, 0x064b0, 0x168a6, 0x0ea50, 0x06b20, 0x1a6c4, 0x0aae0, // 2050-2059
    0x0a2e0, 0x0d2e3, 0x0c960, 0x0d557, 0x0d4a0, 0x0da50, 0x05d55, 0x056a0, 0x0a6d0, 0x055d4, // 2060-2069
    0x052d0, 0x0a9b8, 0x0a950, 0x0b4a0, 0x0b6a6, 0x0ad50, 0x055a0, 0x0aba4, 0x0a5b0, 0x052b0, // 2070-2079
    0x0b273, 0x06930, 0x07337, 0x06aa0, 0x0ad50, 0x14b55, 0x04b60, 0x0a570, 0x054e4, 0x0d160, // 2080-2089
    0x0e968, 0x0d520, 0x0daa0, 0x16aa6, 0x056d0, 0x04ae0, 0x0a9d4, 0x0a2d0, 0x0d150, 0x0f252, // 2090-2099
    0x0d520, // 2100
];

const TIAN_GAN: [&str; 10] = ["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛", "壬", "癸"];
const DI_ZHI: [&str; 12] = [
    "子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戌", "亥",
];
const ZODIAC: [&str; 12] = [
    "鼠", "牛", "虎", "兔", "龙", "蛇", "马", "羊", "猴", "鸡", "狗", "猪",
];
const LUNAR_MONTHS: [&str; 12] = [
    "正", "二", "三", "四", "五", "六", "七", "八", "九", "十", "冬", "腊",
];
const LUNAR_DAYS: [&str; 30] = [
    "初一", "初二", "初三", "初四", "初五", "初六", "初七", "初八", "初九", "初十", "十一", "十二",
    "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十", "廿一", "廿二", "廿三", "廿四",
    "廿五", "廿六", "廿七", "廿八", "廿九", "三十",
];
const WEEKDAYS_ZH: [&str; 7] = [
    "星期日",
    "星期一",
    "星期二",
    "星期三",
    "星期四",
    "星期五",
    "星期六",
];

/// Gregorian calendar breakdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CivilDateTime {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub millis: u32,
    pub weekday_sun0: usize,
}

impl CivilDateTime {
    /// Converts Unix epoch milliseconds + fixed timezone offset (seconds) into civil date-time.
    pub fn from_unix_ms(unix_ms: i64, offset_secs: i64) -> Self {
        let total_secs = unix_ms.div_euclid(1000) + offset_secs;
        let millis = unix_ms.rem_euclid(1000) as u32;
        let days = total_secs.div_euclid(86_400);
        let secs_of_day = total_secs.rem_euclid(86_400) as u32;
        let (year, month, day) = civil_from_days(days);
        let weekday_sun0 = (days + 4).rem_euclid(7) as usize;
        Self {
            year,
            month,
            day,
            hour: secs_of_day / 3600,
            minute: (secs_of_day % 3600) / 60,
            second: secs_of_day % 60,
            millis,
            weekday_sun0,
        }
    }

    pub fn weekday_zh(&self) -> &'static str {
        WEEKDAYS_ZH[self.weekday_sun0 % 7]
    }

    pub fn format_ymd(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    pub fn format_ymdhms(&self) -> String {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }

    pub fn format_iso_utc(&self, with_millis: bool) -> String {
        if with_millis {
            format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
                self.year, self.month, self.day, self.hour, self.minute, self.second, self.millis
            )
        } else {
            format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
                self.year, self.month, self.day, self.hour, self.minute, self.second
            )
        }
    }
}

/// Howard Hinnant's `civil_from_days` algorithm (Unix epoch `1970-01-01` = day `0`).
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

/// Converts a civil Gregorian date to days since `1970-01-01`.
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = m as u64;
    let d = d as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + (doe as i64) - 719_468
}

/// Chinese Lunar date representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LunarDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub is_leap: bool,
    pub ganzhi: String,
    pub zodiac: &'static str,
    pub month_name: String,
    pub day_name: &'static str,
}

impl LunarDate {
    pub fn short_label(&self) -> String {
        format!("{}{}", self.month_name, self.day_name)
    }

    pub fn full_label(&self) -> String {
        format!("农历{}年{}{}", self.ganzhi, self.month_name, self.day_name)
    }
}

fn leap_month(year: i32) -> u8 {
    let idx = (year - 1900) as usize;
    (LUNAR_INFO[idx] & 0x0f) as u8
}

fn leap_days(year: i32) -> u32 {
    if leap_month(year) != 0 {
        let idx = (year - 1900) as usize;
        if (LUNAR_INFO[idx] & 0x10000) != 0 {
            30
        } else {
            29
        }
    } else {
        0
    }
}

fn month_days(year: i32, month: u8) -> u32 {
    let idx = (year - 1900) as usize;
    if (LUNAR_INFO[idx] & (0x10000 >> month)) != 0 {
        30
    } else {
        29
    }
}

fn year_days(year: i32) -> u32 {
    let idx = (year - 1900) as usize;
    let mut sum = 348u32;
    let mut mask = 0x8000u32;
    while mask > 0x8 {
        if (LUNAR_INFO[idx] & mask) != 0 {
            sum += 1;
        }
        mask >>= 1;
    }
    sum + leap_days(year)
}

/// Converts a Gregorian `(year, month, day)` in `1900-01-31..=2100-12-31` to [`LunarDate`].
pub fn solar_to_lunar(year: i64, month: u32, day: u32) -> Option<LunarDate> {
    // 1900-01-31 is Lunar 1900-01-01
    let epoch_days = days_from_civil(1900, 1, 31);
    let target_days = days_from_civil(year, month, day);
    let mut offset = target_days - epoch_days;
    if offset < 0 {
        return None;
    }

    let mut lunar_year = 1900i32;
    while lunar_year <= 2100 {
        let days_in_year = year_days(lunar_year) as i64;
        if offset < days_in_year {
            break;
        }
        offset -= days_in_year;
        lunar_year += 1;
    }
    if lunar_year > 2100 {
        return None;
    }

    let leap = leap_month(lunar_year);
    let mut is_leap = false;
    let mut lunar_month = 1u8;

    while lunar_month <= 12 {
        let days_in_month = if is_leap {
            leap_days(lunar_year) as i64
        } else {
            month_days(lunar_year, lunar_month) as i64
        };

        if offset < days_in_month {
            break;
        }
        offset -= days_in_month;

        if leap > 0 && lunar_month == leap && !is_leap {
            is_leap = true;
        } else {
            if is_leap {
                is_leap = false;
            }
            lunar_month += 1;
        }
    }

    let lunar_day = (offset + 1) as u8;
    let gz_idx = (lunar_year - 1900 + 36).rem_euclid(60) as usize;
    let ganzhi = format!("{}{}", TIAN_GAN[gz_idx % 10], DI_ZHI[gz_idx % 12]);
    let zodiac = ZODIAC[gz_idx % 12];
    let base_month = LUNAR_MONTHS[(lunar_month - 1) as usize];
    let month_name = if is_leap {
        format!("闰{base_month}月")
    } else {
        format!("{base_month}月")
    };
    let day_name = LUNAR_DAYS[(lunar_day.saturating_sub(1) as usize).min(29)];

    Some(LunarDate {
        year: lunar_year,
        month: lunar_month,
        day: lunar_day,
        is_leap,
        ganzhi,
        zodiac,
        month_name,
        day_name,
    })
}
