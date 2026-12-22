//! Основные понятия игры: страны, области, провинции, режимы экономики, стройка, производство.

use crate::date::Date;
use crate::map::ProvinceId;

pub type CountryId = usize;

/// Пять государственных курсов экономики (задача 2 в Linear).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EconomyMode {
    Peace,
    Partial,
    War,
    Full,
    Total,
}

impl EconomyMode {
    pub const ALL: [EconomyMode; 5] = [
        EconomyMode::Peace,
        EconomyMode::Partial,
        EconomyMode::War,
        EconomyMode::Full,
        EconomyMode::Total,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            EconomyMode::Peace => "Мирная экономика",
            EconomyMode::Partial => "Частичная мобилизация",
            EconomyMode::War => "Военная экономика",
            EconomyMode::Full => "Полная мобилизация",
            EconomyMode::Total => "Тотальная мобилизация",
        }
    }

    /// Эффективность выпуска техники.
    pub fn military_output(self) -> f32 {
        [1.0, 1.1, 1.25, 1.4, 1.6][self.index()]
    }

    /// Скорость стройки гражданскими заводами.
    pub fn construction_speed(self) -> f32 {
        [1.0, 0.95, 0.9, 0.8, 0.7][self.index()]
    }

    /// Доля гражданских заводов, которые заняты товарами для населения и не строят.
    pub fn consumer_share(self) -> f32 {
        [0.35, 0.3, 0.25, 0.18, 0.1][self.index()]
    }

    /// Сколько населения в год можно призвать (доля).
    pub fn manpower_per_year(self) -> f32 {
        [0.004, 0.008, 0.015, 0.025, 0.04][self.index()]
    }
}

/// Что строят гражданские заводы.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildKind {
    CivilianFactory,
    MilitaryFactory,
    Infrastructure,
    Fort,
}

impl BuildKind {
    /// Сколько «заводо-дней» нужно: 10 заводов строят гражданский завод за 72 дня.
    pub fn cost(self) -> f32 {
        match self {
            BuildKind::CivilianFactory => 720.0,
            BuildKind::MilitaryFactory => 540.0,
            BuildKind::Infrastructure => 420.0,
            BuildKind::Fort => 300.0,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            BuildKind::CivilianFactory => "Гражданский завод",
            BuildKind::MilitaryFactory => "Военный завод",
            BuildKind::Infrastructure => "Инфраструктура",
            BuildKind::Fort => "Укрепление",
        }
    }

    /// Укрепления стоят в провинции, всё остальное строится для области целиком.
    pub fn for_province(self) -> bool {
        self == BuildKind::Fort
    }
}

/// Одна стройка в очереди.
#[derive(Clone, Debug)]
pub struct Construction {
    pub kind: BuildKind,
    /// Провинция укрепления; для заводов и инфраструктуры важна только её область.
    pub province: ProvinceId,
    pub progress: f32,
    /// Сколько гражданских заводов работало на стройке в последний день.
    pub assigned: u32,
}

/// Что выпускают военные заводы.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Equipment {
    Infantry,
    Armor,
}

impl Equipment {
    pub const ALL: [Equipment; 2] = [Equipment::Infantry, Equipment::Armor];

    /// «Заводо-дней» на одну дивизию.
    pub fn cost(self) -> f32 {
        match self {
            Equipment::Infantry => 100.0,
            Equipment::Armor => 260.0,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Equipment::Infantry => "Пехотная дивизия",
            Equipment::Armor => "Танковая дивизия",
        }
    }
}

/// Линия производства: набор военных заводов, которые выпускают один тип техники.
#[derive(Clone, Debug)]
pub struct ProductionLine {
    pub kind: Equipment,
    pub factories: u32,
    /// 0..1, растёт, пока линия выпускает одно и то же.
    pub efficiency: f32,
    pub progress: f32,
}

impl ProductionLine {
    pub const START_EFFICIENCY: f32 = 0.3;

    pub fn new(kind: Equipment, factories: u32) -> ProductionLine {
        ProductionLine {
            kind,
            factories,
            efficiency: ProductionLine::START_EFFICIENCY,
            progress: 0.0,
        }
    }
}

/// Тысяч человек на одну дивизию.
pub const MEN_PER_DIVISION: f32 = 10.0;
/// Максимум гражданских заводов на одной стройке.
pub const MAX_FACTORIES_PER_PROJECT: u32 = 10;
/// Максимальный уровень укреплений.
pub const MAX_FORT: u32 = 5;
/// Максимальный уровень инфраструктуры области.
pub const MAX_INFRASTRUCTURE: u32 = 5;

#[derive(Clone, Debug)]
pub struct Country {
    pub code: String,
    pub name: String,
    pub color: [u8; 3],
    pub leader: String,
    pub alive: bool,
    pub capital: ProvinceId,
    /// Дивизии (дробные: потерянная часть дивизии тоже считается).
    pub infantry: f32,
    pub armor: f32,
    /// Живая сила в запасе, тысяч человек.
    pub manpower: f32,
    pub mode: EconomyMode,
    /// Куда идёт переход режима экономики и сколько дней осталось.
    pub mode_target: Option<(EconomyMode, u32)>,
    pub queue: Vec<Construction>,
    pub lines: Vec<ProductionLine>,
    /// Доля сил в наступлении (0..1).
    pub offensive: f32,
    pub aggression: f32,
    /// Провинции, которые приказано атаковать в первую очередь.
    pub attack_orders: Vec<ProvinceId>,
    /// Провинции, куда приказано стянуть больше войск.
    pub reinforce_orders: Vec<ProvinceId>,
    /// До какого дня партии страна отдыхает после войны (ИИ не начинает новую).
    pub rest_until: u32,
}

impl Country {
    pub fn army(&self) -> f32 {
        self.infantry + self.armor
    }

    /// Качество войск: танки делают каждую дивизию сильнее.
    pub fn quality(&self) -> f32 {
        self.quality_on(1.0)
    }

    /// То же на местности, где танки полезны лишь на долю `tanks` (горы, болота, лес).
    pub fn quality_on(&self, tanks: f32) -> f32 {
        let army = self.army();
        if army <= 0.0 {
            1.0
        } else {
            1.0 + 1.2 * tanks * self.armor / army
        }
    }

    pub fn lose_divisions(&mut self, amount: f32) {
        let army = self.army();
        if army <= 0.0 {
            return;
        }
        let k = ((army - amount) / army).max(0.0);
        self.infantry *= k;
        self.armor *= k;
    }
}

/// Область в игре: экономика и управление.
#[derive(Clone, Debug)]
pub struct Area {
    /// Законный владелец.
    pub owner: CountryId,
    /// Кто управляет сейчас. Меняется, только когда заняты все провинции области.
    pub controller: CountryId,
    /// Население, млн человек.
    pub population: f32,
    pub civilian: u32,
    pub military: u32,
    /// Дороги, железные дороги, порты: 0..5.
    pub infrastructure: u32,
    /// Добыча по порядку Resource::ALL.
    pub resources: [u8; 5],
}

impl Area {
    pub fn occupied(&self) -> bool {
        self.owner != self.controller
    }

    pub fn factories(&self) -> u32 {
        self.civilian + self.military
    }
}

/// Провинция в игре: тактика.
#[derive(Clone, Debug)]
pub struct Province {
    /// Чьи войска держат провинцию.
    pub controller: CountryId,
    pub fort: u32,
    /// Историческое название укреплений («Линия Мажино»).
    pub fort_name: Option<String>,
    /// Сколько дивизий стоит в провинции (считается каждый день автоматически).
    pub garrison: f32,
}

#[derive(Clone, Debug)]
pub struct War {
    pub attacker: CountryId,
    pub defender: CountryId,
    pub since: Date,
    pub since_day: u32,
}

impl War {
    pub fn involves(&self, c: CountryId) -> bool {
        self.attacker == c || self.defender == c
    }

    pub fn other(&self, c: CountryId) -> CountryId {
        if self.attacker == c {
            self.defender
        } else {
            self.attacker
        }
    }
}

/// Идущий бой за провинцию. Когда progress доходит до 1, провинция захвачена.
#[derive(Clone, Debug)]
pub struct Battle {
    pub target: ProvinceId,
    pub attacker: CountryId,
    /// Откуда идёт удар (своя провинция по соседству).
    pub from: ProvinceId,
    pub by_sea: bool,
    /// Удар идёт через реку.
    pub by_river: bool,
    /// Сколько дней ещё наводят переправу (пока не 0, бой не продвигается).
    pub crossing: u32,
    pub progress: f32,
    /// Прирост progress за последний день (для плавной заливки на экране).
    pub rate: f32,
}

#[derive(Clone, Debug)]
pub struct NewsItem {
    pub date: Date,
    pub text: String,
}

/// Газета, которая ставит игру на паузу.
#[derive(Clone, Debug)]
pub struct Newspaper {
    pub date: Date,
    pub headline: String,
    pub text: String,
}
