use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const OWNER: &str = "ilham";
pub const ROBOT: &str = "palagram_robots";
pub const DELETED_NAME: &str = "Удалённый аккаунт";
/// Владелец официальной группы и канала Palagram.
pub const MAIN_OWNER: &str = "root";
pub const MAIN_GROUP_ID: &str = "palagram_chat";
pub const MAIN_CHANNEL_ID: &str = "palagram_news";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct User {
    /// Логин / @никнейм.
    pub n: String,
    /// Отображаемое имя.
    pub dn: String,
    /// Хэш кода доступа.
    pub h: String,
    pub ts: f64,
    pub rank: u8,
    #[serde(default, alias = "deleted")]
    pub del: bool,
    pub ver: bool,
    pub prem: bool,
    /// ID динамических верификаций из каталога Firebase.
    #[serde(default)]
    pub vf: Vec<String>,
    pub bio: String,
    pub hue: u16,
    pub seen: f64,
    /// Когда пользователь последний раз менял профиль (мс).
    /// Нужно, чтобы админские правки не затирали выбор пользователя.
    pub pu: f64,
    pub views: u64,
    /// Баланс в граммах. Живёт на сервере бота, в Firebase-профиль не пишется.
    #[serde(skip)]
    pub bal: u64,
    /// Постоянный публичный ID. Приходит с сервера бота, не зависит от ника.
    #[serde(skip)]
    pub pid: String,
    /// Номер аккаунта из бота (логин). Виден в профиле.
    pub num: String,
    /// Дополнительные юзернеймы (юзы) на этом же аккаунте.
    #[serde(default)]
    pub nicks: Vec<String>,
    /// Пользовательский баннер профиля: URL фото или видео.
    #[serde(default)]
    pub banner: String,
    /// Тип баннера: "image" или "video".
    #[serde(default)]
    pub banner_type: String,
    pub bot: bool,
    pub sys: bool,
    pub owner: Option<String>,
    pub lock: String,
    pub fol: Vec<String>,
    pub blk: Vec<String>,
    pub mute: Vec<String>,
    pub tags: Vec<String>,
    pub pins: Vec<String>,
    pub gifs: Vec<String>,
    #[serde(rename = "priv")]
    pub privacy: Privacy,
    pub nf: String,
}

impl Default for User {
    fn default() -> Self {
        Self {
            n: String::new(),
            dn: String::new(),
            h: String::new(),
            ts: 0.0,
            rank: 0,
            del: false,
            ver: false,
            prem: false,
            vf: Vec::new(),
            bio: String::new(),
            hue: 0,
            seen: 0.0,
            pu: 0.0,
            views: 0,
            bal: 0,
            pid: String::new(),
            num: String::new(),
            nicks: Vec::new(),
            banner: String::new(),
            banner_type: String::new(),
            bot: false,
            sys: false,
            owner: None,
            lock: String::new(),
            fol: Vec::new(),
            blk: Vec::new(),
            mute: Vec::new(),
            tags: Vec::new(),
            pins: Vec::new(),
            gifs: Vec::new(),
            privacy: Privacy::default(),
            nf: String::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Privacy {
    pub wr: String,
    pub fw: String,
    pub ls: String,
    pub gr: String,
}

impl Default for Privacy {
    fn default() -> Self {
        Self {
            wr: "all".into(),
            fw: "all".into(),
            ls: "all".into(),
            gr: "all".into(),
        }
    }
}

/// Права администратора группы или канала (как в Telegram).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AdminRights {
    /// Изменение профиля группы/канала.
    pub edit: bool,
    /// Удаление сообщений.
    pub delete: bool,
    /// Добавление участников / подписчиков.
    pub invite: bool,
    /// Закрепление сообщений.
    pub pin: bool,
    /// Публикация сообщений в канале.
    pub post: bool,
}

impl Default for AdminRights {
    fn default() -> Self {
        Self {
            edit: true,
            delete: true,
            invite: true,
            pin: true,
            post: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub id: String,
    pub dn: String,
    /// "g" — группа, "c" — канал.
    pub k: String,
    pub own: String,
    pub m: Vec<String>,
    pub hue: u16,
    /// Аватар группы/канала (URL или data URL).
    #[serde(default)]
    pub av: String,
    /// Описание группы или канала.
    pub d: String,
    /// Назначенные администраторы и их права.
    pub adm: HashMap<String, AdminRights>,
    /// Теги участников в этом чате: ник -> тег. Пустая строка — тег снят.
    pub tags: HashMap<String, String>,
    /// Локальная отметка «пользователь покинул группу» (не синхронизируется).
    #[serde(default)]
    pub left: bool,
}

impl Default for Group {
    fn default() -> Self {
        Self {
            id: String::new(),
            dn: String::new(),
            k: "g".into(),
            own: String::new(),
            m: Vec::new(),
            hue: 0,
            av: String::new(),
            d: String::new(),
            adm: HashMap::new(),
            tags: HashMap::new(),
            left: false,
        }
    }
}

impl Group {
    pub fn is_channel(&self) -> bool {
        self.k == "c"
    }

    pub fn is_builtin(&self) -> bool {
        self.id == MAIN_GROUP_ID || self.id == MAIN_CHANNEL_ID
    }

    pub fn is_admin(&self, name: &str) -> bool {
        name == self.own || self.adm.contains_key(name)
    }

    /// Может ли пользователь публиковать сообщения в этом чате.
    /// В каналах это владелец и администраторы с правом публикации.
    pub fn can_post(&self, name: &str) -> bool {
        if !self.m.iter().any(|member| member == name) && name != self.own {
            return false;
        }
        if !self.is_channel() {
            return true;
        }
        name == self.own
            || self
                .adm
                .get(name)
                .map(|rights| rights.post)
                .unwrap_or(false)
    }

    pub fn tag_for(&self, name: &str) -> Option<&str> {
        self.tags
            .get(name)
            .map(String::as_str)
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
    }

    /// Права администратора; владелец имеет все права.
    pub fn rights_for(&self, name: &str) -> AdminRights {
        if name == self.own {
            AdminRights::default()
        } else {
            self.adm.get(name).copied().unwrap_or_default()
        }
    }

    fn admin_can(&self, name: &str, check: impl Fn(&AdminRights) -> bool) -> bool {
        name == self.own || self.adm.get(name).is_some_and(check)
    }

    pub fn can_edit_info(&self, name: &str) -> bool {
        self.admin_can(name, |rights| rights.edit)
    }

    pub fn can_delete(&self, name: &str) -> bool {
        self.admin_can(name, |rights| rights.delete)
    }

    pub fn can_invite(&self, name: &str) -> bool {
        self.admin_can(name, |rights| rights.invite)
    }

    pub fn can_pin(&self, name: &str) -> bool {
        self.admin_can(name, |rights| rights.pin)
    }
}

/// Официальная основная группа и официальный канал Palagram.
pub fn builtin_groups() -> [Group; 2] {
    [
        Group {
            id: MAIN_GROUP_ID.into(),
            dn: "Palagram Chat".into(),
            k: "g".into(),
            own: MAIN_OWNER.into(),
            m: Vec::new(),
            hue: 262,
            av: String::new(),
            d: "Официальная основная группа Palagram. Общайтесь, задавайте вопросы и делитесь новостями.".into(),
            adm: HashMap::new(),
            tags: HashMap::new(),
            left: false,
        },
        Group {
            id: MAIN_CHANNEL_ID.into(),
            dn: "Palagram".into(),
            k: "c".into(),
            own: MAIN_OWNER.into(),
            m: Vec::new(),
            hue: 205,
            av: String::new(),
            d: "Официальный канал Palagram: новости, обновления и анонсы.".into(),
            adm: HashMap::new(),
            tags: HashMap::new(),
            left: false,
        },
    ]
}

pub fn official_owner_user() -> User {
    User {
        n: MAIN_OWNER.into(),
        dn: "Хирос Клод".into(),
        h: "!".into(),
        rank: 10,
        prem: true,
        hue: 164,
        bio: "Владелец Palagram.".into(),
        ..Default::default()
    }
}

pub const WELCOME_CHANNEL_ID: u64 = 1_700_000_000_101;
pub const WELCOME_GROUP_ID: u64 = 1_700_000_000_102;

/// Вложение сообщения. Сами данные лежат в IndexedDB под ключом `id`,
/// а в сообщении хранится только короткая ссылка и метаданные.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Media {
    /// photo, video, circle, voice или file.
    pub k: String,
    pub id: String,
    /// Имя файла.
    pub n: String,
    /// MIME-тип.
    pub m: String,
    /// Размер в байтах.
    pub sz: u64,
    /// Длительность в секундах (для видео, кружков и голосовых).
    pub d: f64,
    pub w: u32,
    pub h: u32,
}

impl Media {
    pub fn reply_label(&self) -> String {
        match self.k.as_str() {
            "photo" => "Фото".into(),
            "video" => "Видео".into(),
            "circle" => "Видеосообщение".into(),
            "voice" => "Голосовое сообщение".into(),
            "file" => {
                if self.n.trim().is_empty() {
                    "Файл".into()
                } else {
                    format!("Файл · {}", self.n)
                }
            }
            _ => "Вложение".into(),
        }
    }

    pub fn size_label(&self) -> String {
        format_bytes(self.sz)
    }

    pub fn ext(&self) -> String {
        if self.n.contains('.') {
            let ext: String = self
                .n
                .rsplit('.')
                .next()
                .unwrap_or("")
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(5)
                .collect();
            if !ext.is_empty() {
                return ext.to_uppercase();
            }
        }
        match self.m.as_str() {
            "application/pdf" => "PDF".into(),
            "application/zip" => "ZIP".into(),
            _ if self.m.starts_with("text/") => "TXT".into(),
            _ => "FILE".into(),
        }
    }
}

pub fn format_duration(seconds: f64) -> String {
    let total = if seconds.is_finite() {
        seconds.max(0.0).round() as u64
    } else {
        0
    };
    format!("{}:{:02}", total / 60, total % 60)
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} Б")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} КБ", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} МБ", bytes as f64 / (1024.0 * 1024.0))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Msg {
    pub id: u64,
    pub f: String,
    pub x: String,
    pub t: String,
    pub rd: bool,
    pub sy: bool,
    pub s: Option<String>,
    pub img: Option<String>,
    pub v: Option<String>,
    pub rp: Option<u64>,
    pub fw: Option<String>,
    pub ed: bool,
    /// Вложение (фото, видео, кружок, голосовое или файл).
    pub media: Option<Media>,
}

impl Default for Msg {
    fn default() -> Self {
        Self {
            id: 0,
            f: String::new(),
            x: String::new(),
            t: String::new(),
            rd: false,
            sy: false,
            s: None,
            img: None,
            v: None,
            rp: None,
            fw: None,
            ed: false,
            media: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Post {
    pub id: u64,
    pub n: String,
    pub x: String,
    pub ts: f64,
    pub lk: Vec<String>,
    pub rt: Vec<String>,
    pub bm: Vec<String>,
}

impl Default for Post {
    fn default() -> Self {
        Self {
            id: 0,
            n: String::new(),
            x: String::new(),
            ts: 0.0,
            lk: Vec::new(),
            rt: Vec::new(),
            bm: Vec::new(),
        }
    }
}

/// Подарок из каталога «Дроп подарков».
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Gift {
    pub id: String,
    /// Эмодзи-заглушка, если нет картинки.
    pub e: String,
    pub n: String,
    /// Путь к картинке относительно сайта, например `gifts/g_heart.webp`.
    pub img: String,
    /// Цена в граммах. Списывается с баланса при покупке в приложении.
    pub p: i64,
    /// Выложен ли подарок всем.
    pub live: bool,
    pub ts: f64,
    /// Тираж, заданный админом в админке. 0 — без ограничения тиража.
    pub q: i64,
    /// Сколько экземпляров тиража осталось.
    pub left: i64,
    /// Улучшенные модели Telegram-подарка из `models/<tg>/`.
    /// Может отсутствовать в старых записях — тогда список берётся из
    /// встроенного каталога приложения.
    pub u: Vec<String>,
    /// Цена улучшения в граммах. 0 — использовать цену подарка.
    pub up_p: i64,
    /// Категория подарка из админки, например `tg`.
    pub cat: String,
    /// short_name встроенного Telegram-подарка.
    pub tg: String,
    /// Базовая TGS-модель.
    pub base: String,
    /// Папка улучшенных моделей, например `models/scared_cat/`.
    pub up: String,
}

impl Gift {
    /// Цена в граммах; отрицательные значения считаются нулевыми.
    pub fn price(&self) -> u64 {
        self.p.max(0) as u64
    }

    /// Ограничен ли тираж подарка.
    pub fn limited(&self) -> bool {
        self.q > 0
    }

    /// Сколько экземпляров осталось для ограниченного тиража.
    pub fn left_count(&self) -> i64 {
        self.left.max(0)
    }

    /// Можно ли купить подарок сейчас (без учёта баланса и владения).
    pub fn in_stock(&self) -> bool {
        !self.limited() || self.left_count() > 0
    }

    /// Цена одного улучшения в граммах.
    pub fn upgrade_price(&self) -> u64 {
        if self.up_p > 0 {
            self.up_p as u64
        } else {
            self.price()
        }
    }
}

/// Подарок, выданный конкретному пользователю.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GiftClaim {
    /// Уникальный ключ экземпляра в `gift_claims/<ник>/<ключ>`.
    /// Позволяет владеть несколькими копиями одного подарка.
    #[serde(default)]
    pub key: String,
    pub id: String,
    pub e: String,
    pub n: String,
    pub img: String,
    pub ts: f64,
    /// short_name базового подарка Telegram, если выдан встроенный подарок.
    pub tg: String,
    /// Выбранная улучшенная модель из `models/<tg>/`, пусто — базовая.
    pub m: String,
    /// Путь к TGS-модели относительно каталога подарков.
    pub tgs: String,
    /// 1, если выдан вариант после улучшения, иначе 0.
    pub up: i64,
    /// 1, если подарок уже улучшен (одноразовое улучшение завершено), иначе 0.
    pub un: i64,
    /// Порядковый номер коллекционного подарка после улучшения (0 — не присвоен).
    pub num: i64,
    /// Независимый от модели фон подарка: seed для выбора настоящего backdrop Telegram.
    #[serde(default)]
    pub bg: String,
    /// Подарок установлен в премиум-статус профиля владельца.
    #[serde(default)]
    pub ps: bool,
    /// Ник, который подарил этот подарок (пусто — куплен или выдан себе).
    #[serde(default)]
    pub gf: String,
}

impl GiftClaim {
    /// Ключ экземпляра; старые записи без поля используют id как ключ.
    pub fn key_or_id(&self) -> String {
        let key = self.key.trim();
        if key.is_empty() {
            self.id.trim().to_string()
        } else {
            key.to_string()
        }
    }
}

/// Динамический значок верификации. Создаётся в админке и хранится в Firebase,
/// поэтому новый значок появляется в приложении без пересборки.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Verification {
    pub id: String,
    pub name: String,
    /// Эмодзи или короткая подпись.
    pub icon: String,
    /// Цвет в hex, например `#4db8ff`.
    pub color: String,
    /// URL картинки значка (если загружена в админке вместо эмодзи).
    pub image: String,
    pub live: bool,
    pub ts: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub ac: String,
    pub bl: u32,
    pub fs: u32,
    pub snd: bool,
    pub vib: bool,
    pub fx: bool,
    pub s3d: bool,
    pub cpt: bool,
    pub lite: bool,
    pub hpv: bool,
    pub bg: u8,
    pub alk: bool,
    pub shd: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ac: "#b98cff".into(),
            bl: 30,
            fs: 15,
            snd: true,
            vib: true,
            fx: true,
            s3d: true,
            cpt: false,
            lite: false,
            hpv: false,
            bg: 0,
            alk: true,
            shd: false,
        }
    }
}

fn default_premium_price() -> u64 {
    500
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    pub users: HashMap<String, User>,
    pub msgs: HashMap<String, Vec<Msg>>,
    pub feed: Vec<Post>,
    pub groups: HashMap<String, Group>,
    pub set: Settings,
    /// Каталог подарков, который заполняет админка.
    pub gifts: HashMap<String, Gift>,
    /// Подарки текущего пользователя.
    pub my_gifts: Vec<GiftClaim>,
    /// Все выданные подарки по никам — чтобы показывать их и в чужом профиле.
    pub gift_claims: HashMap<String, Vec<GiftClaim>>,
    /// Каталог динамических верификаций из Firebase.
    pub verifications: HashMap<String, Verification>,
    /// Цена Premium в граммах (приходит с сервера).
    #[serde(default = "default_premium_price")]
    pub premium_price: u64,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            users: HashMap::new(),
            msgs: HashMap::new(),
            feed: Vec::new(),
            groups: HashMap::new(),
            set: Settings::default(),
            gifts: HashMap::new(),
            my_gifts: Vec::new(),
            gift_claims: HashMap::new(),
            verifications: HashMap::new(),
            premium_price: default_premium_price(),
        }
    }
}

impl AppState {
    pub fn normalized(mut self) -> Self {
        self.set.bl = self.set.bl.clamp(8, 50);
        self.set.fs = self.set.fs.clamp(13, 19);
        if self.set.ac.is_empty() {
            self.set.ac = Settings::default().ac;
        }
        if !self.users.contains_key(ROBOT) {
            self.users.insert(ROBOT.into(), robot_user());
        }
        for user in self.users.values_mut() {
            if user.del {
                user.dn = DELETED_NAME.into();
                user.ver = false;
                user.prem = false;
                user.rank = 0;
                user.vf.clear();
            }
            if user.dn.is_empty() {
                user.dn = user.n.clone();
            }
            if user.hue == 0 && !user.n.is_empty() {
                user.hue = hue(&user.n);
            }
            if user.h.is_empty() {
                user.h = "!".into();
            }
        }
        for msgs in self.msgs.values_mut() {
            msgs.sort_by_key(|m| m.id);
        }
        for claim in self.my_gifts.iter_mut() {
            if claim.key.trim().is_empty() {
                claim.key = claim.id.clone();
            }
        }
        for list in self.gift_claims.values_mut() {
            for claim in list.iter_mut() {
                if claim.key.trim().is_empty() {
                    claim.key = claim.id.clone();
                }
            }
            list.sort_by(|a, b| b.ts.partial_cmp(&a.ts).unwrap_or(std::cmp::Ordering::Equal));
        }
        self.my_gifts
            .sort_by(|a, b| b.ts.partial_cmp(&a.ts).unwrap_or(std::cmp::Ordering::Equal));
        self
    }

    /// Гарантирует наличие официальной основной группы и канала у каждого
    /// пользователя, а также их владельца — Хирос Клод.
    pub fn ensure_official_chats(&mut self, me: &str) {
        if !self.users.contains_key(MAIN_OWNER) {
            self.users.insert(MAIN_OWNER.into(), official_owner_user());
        } else if let Some(owner) = self.users.get_mut(MAIN_OWNER) {
            if owner.del {
                *owner = official_owner_user();
            } else if owner.dn.trim().is_empty() {
                owner.dn = "Хирос Клод".into();
            }
        }
        let mut known: Vec<String> = self
            .users
            .values()
            .filter(|user| !user.bot && !user.del)
            .map(|user| user.n.clone())
            .collect();
        known.sort();
        for template in builtin_groups() {
            let id = template.id.clone();
            let entry = self.groups.entry(id.clone()).or_insert_with(|| template.clone());
            // Тип и владелец официальных чатов фиксированы, а название,
            // аватар и описание могут менять владелец и администраторы.
            entry.id = id.clone();
            if entry.dn.trim().is_empty() {
                entry.dn = template.dn.clone();
            }
            entry.k = template.k.clone();
            entry.own = template.own.clone();
            if entry.hue == 0 {
                entry.hue = template.hue;
            }
            if entry.d.trim().is_empty() {
                entry.d = template.d.clone();
            }
            entry.left = false;
            for nick in &known {
                if !entry.m.iter().any(|member| member == nick) {
                    entry.m.push(nick.clone());
                }
            }
            if !entry.m.iter().any(|member| member == me) && !me.is_empty() {
                entry.m.push(me.to_string());
            }
            if !entry.m.iter().any(|member| member == MAIN_OWNER) {
                entry.m.insert(0, MAIN_OWNER.to_string());
            }
            entry.adm.remove(MAIN_OWNER);
            let members = entry.m.clone();
            entry.adm.retain(|nick, _| members.iter().any(|m| m == nick));
        }
        // Приветственные сообщения от владельца с фиксированными ID,
        // чтобы они не дублировались при синхронизации между устройствами.
        let channel_key = group_key(MAIN_CHANNEL_ID);
        let channel_msgs = self.msgs.entry(channel_key).or_default();
        if !channel_msgs.iter().any(|msg| msg.id == WELCOME_CHANNEL_ID) {
            channel_msgs.push(Msg {
                id: WELCOME_CHANNEL_ID,
                f: MAIN_OWNER.into(),
                x: "Добро пожаловать в официальный канал Palagram! Здесь публикуются новости и обновления.".into(),
                t: "10:00".into(),
                ..Default::default()
            });
            channel_msgs.sort_by_key(|m| m.id);
        }
        let group_chat_key = group_key(MAIN_GROUP_ID);
        let group_msgs = self.msgs.entry(group_chat_key).or_default();
        if !group_msgs.iter().any(|msg| msg.id == WELCOME_GROUP_ID) {
            group_msgs.push(Msg {
                id: WELCOME_GROUP_ID,
                f: MAIN_OWNER.into(),
                x: "Добро пожаловать в основную группу Palagram! Общайтесь и будьте в курсе событий.".into(),
                t: "10:00".into(),
                ..Default::default()
            });
            group_msgs.sort_by_key(|m| m.id);
        }
    }

    /// Меняет публичный ник, сохраняя чаты, группы и подписки.
    pub fn rename_user(&mut self, old: &str, new: &str) -> bool {
        if old == new || old.is_empty() || new.is_empty() {
            return false;
        }
        let Some(mut user) = self.users.remove(old) else {
            return false;
        };
        user.n = new.to_string();
        user.nicks.retain(|nick| !nick.eq_ignore_ascii_case(new));
        self.users.insert(new.to_string(), user);

        let keys: Vec<String> = self.msgs.keys().cloned().collect();
        for key in keys {
            if key.starts_with('#') {
                continue;
            }
            let Some((a, b)) = key.split_once('|') else {
                continue;
            };
            if a != old && b != old {
                continue;
            }
            let next_a = if a == old { new } else { a };
            let next_b = if b == old { new } else { b };
            if let Some(list) = self.msgs.remove(&key) {
                self.msgs
                    .entry(dm_key(next_a, next_b))
                    .or_default()
                    .extend(list);
            }
        }
        for list in self.msgs.values_mut() {
            for msg in list.iter_mut() {
                if msg.f == old {
                    msg.f = new.to_string();
                }
                if msg.fw.as_deref() == Some(old) {
                    msg.fw = Some(new.to_string());
                }
            }
        }
        for group in self.groups.values_mut() {
            for member in group.m.iter_mut() {
                if member == old {
                    *member = new.to_string();
                }
            }
            if group.own == old {
                group.own = new.to_string();
            }
            if let Some(rights) = group.adm.remove(old) {
                group.adm.insert(new.to_string(), rights);
            }
            if let Some(tag) = group.tags.remove(old) {
                group.tags.insert(new.to_string(), tag);
            }
        }
        for post in self.feed.iter_mut() {
            if post.n == old {
                post.n = new.to_string();
            }
            for list in [&mut post.lk, &mut post.rt, &mut post.bm] {
                for value in list.iter_mut() {
                    if value == old {
                        *value = new.to_string();
                    }
                }
            }
        }
        for user in self.users.values_mut() {
            for list in [&mut user.fol, &mut user.blk, &mut user.mute, &mut user.pins] {
                for value in list.iter_mut() {
                    if value == old {
                        *value = new.to_string();
                    }
                }
            }
            if user.owner.as_deref() == Some(old) {
                user.owner = Some(new.to_string());
            }
        }
        if let Some(list) = self.gift_claims.remove(old) {
            self.gift_claims.insert(new.to_string(), list);
        }
        self.msgs.entry(dm_key(new, new)).or_default();
        true
    }

    /// Основной ник пользователя, если передали его дополнительный юз.
    pub fn resolve_nick(&self, name: &str) -> String {
        if self.users.contains_key(name) {
            return name.to_string();
        }
        let lower = name.trim().trim_start_matches('@').to_lowercase();
        if lower.is_empty() {
            return name.to_string();
        }
        for user in self.users.values() {
            if user.n.to_lowercase() == lower
                || user.nicks.iter().any(|nick| nick.to_lowercase() == lower)
            {
                return user.n.clone();
            }
        }
        name.to_string()
    }

    /// Занят ли ник или дополнительный юз пользователем или группой.
    pub fn nick_taken(&self, name: &str) -> bool {
        if self.groups.contains_key(name) {
            return true;
        }
        let lower = name.trim().trim_start_matches('@').to_lowercase();
        if lower.is_empty() {
            return false;
        }
        self.users.values().any(|user| {
            user.n.to_lowercase() == lower
                || user.nicks.iter().any(|nick| nick.to_lowercase() == lower)
        })
    }

    pub fn display(&self, name: &str) -> String {
        if let Some(user) = self.users.get(name) {
            if user.del {
                return DELETED_NAME.into();
            }
            if !user.dn.is_empty() {
                return user.dn.clone();
            }
        }
        if let Some(group) = self.groups.get(name) {
            return group.dn.clone();
        }
        name.to_string()
    }

    pub fn is_group(&self, name: &str) -> bool {
        self.groups.contains_key(name)
    }

    pub fn chat_key(&self, me: &str, partner: &str) -> String {
        if self.is_group(partner) {
            format!("#{partner}")
        } else {
            dm_key(me, partner)
        }
    }

    pub fn messages(&self, me: &str, partner: &str) -> &[Msg] {
        self.msgs
            .get(&self.chat_key(me, partner))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn unread(&self, me: &str, partner: &str) -> usize {
        if self.is_group(partner) {
            return 0;
        }
        self.messages(me, partner)
            .iter()
            .filter(|m| m.f != me && !m.rd)
            .count()
    }

    pub fn total_unread(&self, me: &str) -> usize {
        self.peers(me)
            .into_iter()
            .map(|peer| self.unread(me, &peer))
            .sum()
    }

    /// Все личные собеседники и группы, где состоит пользователь.
    pub fn peers(&self, me: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for key in self.msgs.keys() {
            if key.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = key.split('|').collect();
            if parts.len() != 2 {
                continue;
            }
            let peer = if parts[0] == me {
                parts[1]
            } else if parts[1] == me {
                parts[0]
            } else {
                continue;
            };
            if !peer.is_empty() && !out.iter().any(|p| p == peer) {
                out.push(peer.to_string());
            }
        }
        for group in self.groups.values() {
            if group.m.iter().any(|m| m == me) && !out.iter().any(|p| p == &group.id) {
                out.push(group.id.clone());
            }
        }
        out
    }

    pub fn posts_by(&self, name: &str) -> usize {
        self.feed.iter().filter(|p| p.n == name).count()
    }

    /// Выданные подарки по нику без учёта регистра (ключи из админки в нижнем регистре).
    pub fn claims_for(&self, name: &str) -> Vec<GiftClaim> {
        self.gift_claims
            .get(name)
            .cloned()
            .or_else(|| {
                self.gift_claims
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case(name))
                    .map(|(_, list)| list.clone())
            })
            .unwrap_or_default()
    }

    /// Подарок, установленный пользователем в премиум-статус (если есть).
    pub fn premium_gift_for(&self, me: &str, name: &str) -> Option<GiftClaim> {
        let mut list = self.claims_for(name);
        if list.is_empty() && name.eq_ignore_ascii_case(me) {
            list = self.my_gifts.clone();
        }
        list.into_iter().find(|claim| claim.ps)
    }
}

pub fn robot_user() -> User {
    User {
        n: ROBOT.into(),
        dn: "Palagram Robots".into(),
        h: "!".into(),
        ts: 0.0,
        rank: 0,
        del: false,
        vf: Vec::new(),
        ver: true,
        prem: false,
        bio: "Официальный бот для создания и управления ботами Palagram.".into(),
        hue: 200,
        seen: 0.0,
        pu: 0.0,
        views: 0,
        bal: 0,
        pid: String::new(),
        num: String::new(),
        nicks: Vec::new(),
        banner: String::new(),
        banner_type: String::new(),
        bot: true,
        sys: true,
        owner: None,
        lock: String::new(),
        fol: Vec::new(),
        blk: Vec::new(),
        mute: Vec::new(),
        tags: Vec::new(),
        pins: Vec::new(),
        gifs: Vec::new(),
        privacy: Privacy::default(),
        nf: String::new(),
    }
}

impl User {
    /// Совпадает ли основной ник или дополнительный юз с запросом (в нижнем регистре).
    pub fn nick_matches(&self, query_lower: &str) -> bool {
        self.n.to_lowercase().contains(query_lower)
            || self
                .nicks
                .iter()
                .any(|nick| nick.to_lowercase().contains(query_lower))
    }
}

/// Чистит дополнительные юзернеймы: только латиница/цифры/«_», без основного
/// ника, без дублей по регистру, не больше 20 штук.
pub fn normalize_nicks(primary: &str, raw: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in raw {
        let nick = item.trim().trim_start_matches('@').to_string();
        if nick.is_empty()
            || nick.len() > 32
            || !nick.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            || nick.eq_ignore_ascii_case(primary)
            || out.iter().any(|existing| existing.eq_ignore_ascii_case(&nick))
        {
            continue;
        }
        out.push(nick);
        if out.len() >= 20 {
            break;
        }
    }
    out
}

pub fn dm_key(a: &str, b: &str) -> String {
    let mut parts = [a, b];
    parts.sort();
    format!("{}|{}", parts[0], parts[1])
}

pub fn group_key(id: &str) -> String {
    format!("#{id}")
}

pub fn hue(name: &str) -> u16 {
    let sum: u32 = name.chars().map(|c| c as u32 * 7).sum();
    (sum % 300) as u16
}

/// Публичный ID Palagram: 9 цифр, тот же, что считает сервер бота.
pub fn pid(nick: &str) -> String {
    let hash = code_hash(nick, "id");
    let value = u64::from_str_radix(&hash, 16).unwrap_or(0) % 1_000_000_000;
    format!("{value:09}")
}

pub fn code_hash(nick: &str, code: &str) -> String {
    let mut h: u32 = 5381;
    for c in format!("{nick}:{code}").chars() {
        h = h.wrapping_mul(33) ^ c as u32;
    }
    format!("{h:x}")
}

pub fn rank_name(rank: u8) -> &'static str {
    match rank {
        0 => "",
        1 => "Новичок",
        2 => "Участник",
        3 => "Активный",
        4 => "Мастер",
        5 => "Элита",
        6 => "Легенда",
        7 => "Титан",
        8 => "Мифик",
        9 => "Космос",
        _ => "Бог",
    }
}

pub fn rank_color(rank: u8) -> &'static str {
    match rank {
        0 => "#9aa4b2",
        1 => "#9aa4b2",
        2 => "#6fe3a1",
        3 => "#5fd3ff",
        4 => "#6f9bff",
        5 => "#b98cff",
        6 => "#ffd166",
        7 => "#ff9f5a",
        8 => "#ff6fa8",
        9 => "#7dffea",
        _ => "#ffffff",
    }
}

pub fn plural(n: usize, one: &'static str, few: &'static str, many: &'static str) -> String {
    let a = n % 100;
    let b = n % 10;
    let word = if a > 10 && a < 15 {
        many
    } else if b == 1 {
        one
    } else if b > 1 && b < 5 {
        few
    } else {
        many
    };
    format!("{n} {word}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gift_price_and_tirage_rules() {
        let mut gift = Gift {
            p: -10,
            ..Gift::default()
        };
        assert_eq!(gift.price(), 0);
        assert!(!gift.limited());
        assert!(gift.in_stock());

        gift.p = 120;
        assert_eq!(gift.price(), 120);

        gift.q = 3;
        gift.left = 0;
        assert!(gift.limited());
        assert!(!gift.in_stock());

        gift.left = 2;
        assert!(gift.in_stock());
        assert_eq!(gift.left_count(), 2);

        gift.left = -5;
        assert_eq!(gift.left_count(), 0);
        assert!(!gift.in_stock());
    }

    #[test]
    fn gift_claims_lookup_ignores_case() {
        let claim = GiftClaim {
            id: "tg_scared_cat".into(),
            n: "Scared Cat".into(),
            ..GiftClaim::default()
        };
        let mut state = AppState::default();
        state.gift_claims.insert(
            "p1234".into(),
            vec![claim.clone()],
        );
        assert_eq!(state.claims_for("p1234"), vec![claim.clone()]);
        assert_eq!(state.claims_for("P1234"), vec![claim]);
        assert!(state.claims_for("other").is_empty());
    }

    #[test]
    fn duration_is_clamped_and_padded() {
        assert_eq!(format_duration(0.0), "0:00");
        assert_eq!(format_duration(-3.0), "0:00");
        assert_eq!(format_duration(f64::NAN), "0:00");
        assert_eq!(format_duration(f64::INFINITY), "0:00");
        assert_eq!(format_duration(9.4), "0:09");
        assert_eq!(format_duration(59.6), "1:00");
        assert_eq!(format_duration(125.0), "2:05");
        assert_eq!(format_duration(3600.0), "60:00");
    }

    #[test]
    fn bytes_use_russian_units() {
        assert_eq!(format_bytes(0), "0 Б");
        assert_eq!(format_bytes(1023), "1023 Б");
        assert_eq!(format_bytes(1024), "1.0 КБ");
        assert_eq!(format_bytes(1536), "1.5 КБ");
        assert_eq!(format_bytes(1024 * 1024), "1.0 МБ");
        assert_eq!(format_bytes(25 * 1024 * 1024), "25.0 МБ");
    }

    #[test]
    fn dm_key_ignores_argument_order() {
        assert_eq!(dm_key("b", "a"), dm_key("a", "b"));
        assert_eq!(dm_key("a", "b"), "a|b");
        assert_ne!(dm_key("a", "b"), dm_key("a", "c"));
    }

    #[test]
    fn group_key_is_prefixed() {
        assert_eq!(group_key("42"), "#42");
    }

    #[test]
    fn hue_is_stable_and_bounded() {
        assert_eq!(hue("хирос клод >_<"), hue("хирос клод >_<"));
        assert_ne!(hue("alice"), hue("bob"));
        for name in ["", "a", "ник", "очень длинное имя пользователя"] {
            assert!(hue(name) < 300);
        }
    }

    #[test]
    fn code_hash_is_stable_and_salted() {
        let base = code_hash("nick", "1234");
        assert_eq!(base, code_hash("nick", "1234"));
        assert_ne!(base, code_hash("nick", "4321"));
        assert_ne!(base, code_hash("other", "1234"));
        assert!(base.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn pid_is_nine_digits_and_stable() {
        let value = pid("root");
        assert_eq!(value, pid("root"));
        assert_eq!(value.len(), 9);
        assert!(value.chars().all(|c| c.is_ascii_digit()));
        assert_ne!(value, pid("admin"));
    }

    #[test]
    fn ranks_have_names_and_colors() {
        assert_eq!(rank_name(0), "");
        assert_eq!(rank_name(1), "Новичок");
        assert_eq!(rank_name(10), "Бог");
        assert_eq!(rank_name(255), "Бог");
        assert_eq!(rank_color(0), rank_color(1));
        assert_ne!(rank_color(1), rank_color(10));
        for rank in 0..=10u8 {
            assert!(rank_color(rank).starts_with('#'));
        }
    }

    #[test]
    fn plural_follows_russian_rules() {
        let word = |n| plural(n, "сообщение", "сообщения", "сообщений");
        assert_eq!(word(0), "0 сообщений");
        assert_eq!(word(1), "1 сообщение");
        assert_eq!(word(2), "2 сообщения");
        assert_eq!(word(4), "4 сообщения");
        assert_eq!(word(5), "5 сообщений");
        assert_eq!(word(11), "11 сообщений");
        assert_eq!(word(14), "14 сообщений");
        assert_eq!(word(21), "21 сообщение");
        assert_eq!(word(22), "22 сообщения");
        assert_eq!(word(25), "25 сообщений");
        assert_eq!(word(111), "111 сообщений");
    }

    #[test]
    fn media_reply_labels_cover_all_kinds() {
        let media = |k: &str, n: &str| Media {
            k: k.into(),
            n: n.into(),
            ..Media::default()
        };
        assert_eq!(media("photo", "a.jpg").reply_label(), "Фото");
        assert_eq!(media("video", "a.mp4").reply_label(), "Видео");
        assert_eq!(media("circle", "").reply_label(), "Видеосообщение");
        assert_eq!(media("voice", "").reply_label(), "Голосовое сообщение");
        assert_eq!(media("file", "report.pdf").reply_label(), "Файл · report.pdf");
        assert_eq!(media("file", "  ").reply_label(), "Файл");
        assert_eq!(media("sticker", "").reply_label(), "Вложение");
    }

    #[test]
    fn media_ext_prefers_file_name_then_mime() {
        let media = |n: &str, m: &str| Media {
            n: n.into(),
            m: m.into(),
            ..Media::default()
        };
        assert_eq!(media("clip.MP4", "").ext(), "MP4");
        assert_eq!(media("archive.tar.gz", "").ext(), "GZ");
        assert_eq!(media("", "application/pdf").ext(), "PDF");
        assert_eq!(media("", "application/zip").ext(), "ZIP");
        assert_eq!(media("", "text/plain").ext(), "TXT");
        assert_eq!(media("", "application/octet-stream").ext(), "FILE");
        assert_eq!(media("no-extension", "image/png").ext(), "FILE");
        assert_eq!(media("weird.??", "").ext(), "FILE");
    }

    #[test]
    fn media_size_label_uses_bytes_helper() {
        let media = Media {
            sz: 2048,
            ..Media::default()
        };
        assert_eq!(media.size_label(), "2.0 КБ");
    }

    #[test]
    fn media_and_msg_deserialize_with_defaults() {
        let media: Media = serde_json::from_str(r#"{"k":"photo","id":"m1"}"#).unwrap();
        assert_eq!(media.k, "photo");
        assert_eq!(media.id, "m1");
        assert_eq!(media.sz, 0);
        assert!(media.n.is_empty());

        let msg: Msg = serde_json::from_str(r#"{"id":7,"t":"привет"}"#).unwrap();
        assert_eq!(msg.id, 7);
        assert_eq!(msg.t, "привет");
        assert!(msg.media.is_none());
        assert!(msg.rp.is_none());

        let with_media: Msg =
            serde_json::from_str(r#"{"id":8,"media":{"k":"voice","id":"v1","d":12.5}}"#).unwrap();
        let attached = with_media.media.unwrap();
        assert_eq!(attached.k, "voice");
        assert_eq!(attached.d, 12.5);
    }

    #[test]
    fn media_round_trips_through_json() {
        let media = Media {
            k: "file".into(),
            id: "abc".into(),
            n: "документ.pdf".into(),
            m: "application/pdf".into(),
            sz: 4096,
            d: 0.0,
            w: 0,
            h: 0,
        };
        let json = serde_json::to_string(&media).unwrap();
        let back: Media = serde_json::from_str(&json).unwrap();
        assert_eq!(back, media);
    }
}
