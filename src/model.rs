use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const OWNER: &str = "ilham";
pub const ROBOT: &str = "palagram_robots";
pub const DELETED_NAME: &str = "Удалённый аккаунт";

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
        }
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
    /// Цена в CORD (для совместимости с дропом; в Palagram не списывается).
    pub p: i64,
    /// Выложен ли подарок всем.
    pub live: bool,
    pub ts: f64,
    /// Тираж, заданный админом в админке.
    pub q: i64,
    /// Сколько экземпляров тиража осталось.
    pub left: i64,
}

/// Подарок, выданный конкретному пользователю.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GiftClaim {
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
    /// Порядковый номер улучшения этого подарка (1-й, 2-й, ...).
    pub un: i64,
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

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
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
        self.my_gifts
            .sort_by(|a, b| b.ts.partial_cmp(&a.ts).unwrap_or(std::cmp::Ordering::Equal));
        for list in self.gift_claims.values_mut() {
            list.sort_by(|a, b| b.ts.partial_cmp(&a.ts).unwrap_or(std::cmp::Ordering::Equal));
        }
        self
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
