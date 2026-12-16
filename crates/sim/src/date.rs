//! Игровой календарь. Игра начинается 1 января 1936 года и идёт по дням.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Season {
    Winter,
    Spring,
    Summer,
    Autumn,
}

impl Season {
    pub fn name(self) -> &'static str {
        match self {
            Season::Winter => "зима",
            Season::Spring => "весна",
            Season::Summer => "лето",
            Season::Autumn => "осень",
        }
    }
}

const MONTHS: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];

impl Date {
    pub const START: Date = Date {
        year: 1936,
        month: 1,
        day: 1,
    };

    pub fn days_in_month(year: i32, month: u32) -> u32 {
        match month {
            2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    pub fn next(self) -> Date {
        if self.day < Date::days_in_month(self.year, self.month) {
            Date {
                day: self.day + 1,
                ..self
            }
        } else if self.month < 12 {
            Date {
                month: self.month + 1,
                day: 1,
                ..self
            }
        } else {
            Date {
                year: self.year + 1,
                month: 1,
                day: 1,
            }
        }
    }

    pub fn season(self) -> Season {
        match self.month {
            12 | 1 | 2 => Season::Winter,
            3..=5 => Season::Spring,
            6..=8 => Season::Summer,
            _ => Season::Autumn,
        }
    }

    /// Насколько быстро идут армии: зимой медленно, весной распутица.
    pub fn army_speed(self) -> f32 {
        match self.month {
            12 | 1 | 2 => 0.6,
            3 | 4 => 0.7,
            _ => 1.0,
        }
    }

    /// Например «1 января 1936».
    pub fn text(self) -> String {
        format!(
            "{} {} {}",
            self.day,
            MONTHS[(self.month - 1) as usize],
            self.year
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolls_over_months_and_years() {
        assert_eq!(
            Date {
                year: 1936,
                month: 2,
                day: 28
            }
            .next(),
            Date {
                year: 1936,
                month: 2,
                day: 29
            }
        );
        assert_eq!(
            Date {
                year: 1937,
                month: 2,
                day: 28
            }
            .next(),
            Date {
                year: 1937,
                month: 3,
                day: 1
            }
        );
        assert_eq!(
            Date {
                year: 1936,
                month: 12,
                day: 31
            }
            .next(),
            Date {
                year: 1937,
                month: 1,
                day: 1
            }
        );
        let mut d = Date::START;
        for _ in 0..366 {
            d = d.next();
        }
        assert_eq!(
            d,
            Date {
                year: 1937,
                month: 1,
                day: 1
            }
        );
        assert_eq!(Date::START.text(), "1 января 1936");
    }
}
