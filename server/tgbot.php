<?php
/*
 * Palagram — Telegram-бот выдачи номера и кода входа + API админ-панели.
 *
 * Установка:
 *   1. Положите этот файл рядом с index.html (сайтом Palagram).
 *   2. Откройте https://ВАШ-САЙТ/admin.html и включите вебхук кнопкой «Включить вебхук».
 *      Если хостинг не даёт вебхук — нажмите «Polling» и настройте cron на a=loop.
 *   3. Проверка: https://ВАШ-САЙТ/tgbot.php?a=check
 *   4. Админка: https://ВАШ-САЙТ/admin.html  (пароль ниже, ОБЯЗАТЕЛЬНО смените).
 *
 * Вход на сайте: пользователь открывает бота, получает номер и код, вводит их в Palagram.
 */

declare(strict_types=1);

/* ======================= НАСТРОЙКИ ======================= */
/* Секреты не храните в этом файле, если он попадает в git.
   Создайте рядом config.php (он в .gitignore):
   <?php return ['token' => '...', 'admin_pass' => '...', 'site_name' => 'Palagram'];
   Можно задать переменные окружения PALAGRAM_TG_TOKEN и PALAGRAM_ADMIN_PASS. */
$CONFIG = [];
if (is_file(__DIR__ . '/config.php')) {
  $loaded = require __DIR__ . '/config.php';
  if (is_array($loaded)) $CONFIG = $loaded;
}
$TOKEN       = getenv('PALAGRAM_TG_TOKEN') ?: (string)($CONFIG['token'] ?? '');
$ADMIN_PASS  = getenv('PALAGRAM_ADMIN_PASS') ?: (string)($CONFIG['admin_pass'] ?? '');
$SITE_NAME   = (string)($CONFIG['site_name'] ?? 'Palagram');
$CODE_TTL    = 600;                            // код живёт 10 минут
$CODE_LEN    = 6;
$ADMIN_TTL   = 8 * 3600;                       // сессия админки
$API_URL     = 'https://api.telegram.org';
$DIR         = __DIR__ . '/tgdata';
/* ========================================================= */

error_reporting(0);
header('Content-Type: application/json; charset=utf-8');
header('Cache-Control: no-store');
header('Access-Control-Allow-Origin: *');
header('Access-Control-Allow-Headers: Content-Type, X-Admin-Token');
header('Access-Control-Allow-Methods: GET, POST, OPTIONS');
if (($_SERVER['REQUEST_METHOD'] ?? '') === 'OPTIONS') { http_response_code(204); exit; }

if (!is_dir($DIR)) { @mkdir($DIR, 0700, true); }
if (!is_file($DIR . '/.htaccess')) {
  @file_put_contents($DIR . '/.htaccess', "<IfModule mod_authz_core.c>\nRequire all denied\n</IfModule>\n<IfModule !mod_authz_core.c>\nOrder deny,allow\nDeny from all\n</IfModule>\n");
}
if (!is_file($DIR . '/index.html')) { @file_put_contents($DIR . '/index.html', ''); }

function out(array $v, int $code = 200): void {
  http_response_code($code);
  echo json_encode($v, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
  exit;
}
function fail(string $err, array $extra = [], int $code = 200): void {
  out(array_merge(['ok' => false, 'err' => $err], $extra), $code);
}
function rd(string $f, $def) {
  global $DIR;
  $p = $DIR . '/' . $f . '.php';
  if (!is_file($p)) return $def;
  $s = @file_get_contents($p);
  $i = strpos($s, "\n");
  if ($i === false) return $def;
  $j = json_decode(substr($s, $i + 1), true);
  return is_array($j) ? $j : $def;
}
function wr(string $f, $v): void {
  global $DIR;
  file_put_contents($DIR . '/' . $f . '.php', "<?php exit; ?>\n" . json_encode($v, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES), LOCK_EX);
}
function lock() {
  global $DIR;
  $h = fopen($DIR . '/lock', 'c');
  if ($h) flock($h, LOCK_EX);
  return $h;
}
function unlock($h): void {
  if ($h) { flock($h, LOCK_UN); fclose($h); }
}
function secret(): string {
  $s = rd('secret', null);
  if (!is_array($s) || empty($s['s'])) {
    $s = ['s' => bin2hex(random_bytes(32))];
    wr('secret', $s);
  }
  return (string)$s['s'];
}
function configured(): bool {
  global $TOKEN;
  return (bool)preg_match('/^\d{6,}:[\w-]{20,}$/', $TOKEN);
}
function canHttp(): bool {
  return function_exists('curl_init') || (bool)ini_get('allow_url_fopen');
}
function hookMode(): bool {
  $w = rd('webhook', null);
  return is_array($w) && ($w['mode'] ?? '') === 'hook';
}
function hcode(string $num, string $code): string {
  return hash_hmac('sha256', $num . '|' . $code, secret());
}
function countries(): array {
  return [
    'us' => ['cc' => '1',   'flag' => '🇺🇸', 'name' => 'США',       'len' => 10, 'start' => ['2', '3', '4', '5', '6', '7', '8', '9']],
    'ru' => ['cc' => '7',   'flag' => '🇷🇺', 'name' => 'Россия',    'len' => 10, 'start' => ['9']],
    'kz' => ['cc' => '7',   'flag' => '🇰🇿', 'name' => 'Казахстан', 'len' => 10, 'start' => ['7']],
    'gb' => ['cc' => '44',  'flag' => '🇬🇧', 'name' => 'Британия',  'len' => 10, 'start' => ['7']],
    'de' => ['cc' => '49',  'flag' => '🇩🇪', 'name' => 'Германия',  'len' => 10, 'start' => ['15', '16', '17']],
    'fr' => ['cc' => '33',  'flag' => '🇫🇷', 'name' => 'Франция',   'len' => 9,  'start' => ['6', '7']],
    'ua' => ['cc' => '380', 'flag' => '🇺🇦', 'name' => 'Украина',   'len' => 9,  'start' => ['6', '7', '9']],
    'by' => ['cc' => '375', 'flag' => '🇧🇾', 'name' => 'Беларусь',  'len' => 9,  'start' => ['2', '3', '4', '5', '9']],
    'tr' => ['cc' => '90',  'flag' => '🇹🇷', 'name' => 'Турция',    'len' => 10, 'start' => ['5']],
    'in' => ['cc' => '91',  'flag' => '🇮🇳', 'name' => 'Индия',     'len' => 10, 'start' => ['6', '7', '8', '9']],
  ];
}

function num_country(string $num): ?array {
  $cs = countries();
  uasort($cs, fn($a, $b) => strlen((string)$b['cc']) <=> strlen((string)$a['cc']));
  foreach ($cs as $id => $c) {
    $cc = (string)$c['cc'];
    if (strlen($num) === strlen($cc) + (int)$c['len'] && str_starts_with($num, $cc)) {
      return ['id' => $id] + $c;
    }
  }
  return null;
}

function fmt_num(string $num): string {
  if (strlen($num) === 8) return substr($num, 0, 4) . ' ' . substr($num, 4);
  $c = num_country($num);
  if (!$c) return '+' . $num;
  $cc = (string)$c['cc'];
  $local = substr($num, strlen($cc));
  $n = strlen($local);
  if ($cc === '1' && $n === 10) return '+1 (' . substr($local, 0, 3) . ') ' . substr($local, 3, 3) . '-' . substr($local, 6, 4);
  if ($cc === '7' && $n === 10) return '+7 ' . substr($local, 0, 3) . ' ' . substr($local, 3, 3) . '-' . substr($local, 6, 2) . '-' . substr($local, 8, 2);
  if ($cc === '44' && $n === 10) return '+44 ' . substr($local, 0, 4) . ' ' . substr($local, 4, 6);
  if ($cc === '49') return '+49 ' . substr($local, 0, 3) . ' ' . substr($local, 3);
  if ($cc === '33' && $n === 9) return '+33 ' . substr($local, 0, 1) . ' ' . substr($local, 1, 2) . ' ' . substr($local, 3, 2) . ' ' . substr($local, 5, 2) . ' ' . substr($local, 7, 2);
  if (($cc === '380' || $cc === '375') && $n === 9) return '+' . $cc . ' ' . substr($local, 0, 2) . ' ' . substr($local, 2, 3) . ' ' . substr($local, 5, 2) . ' ' . substr($local, 7, 2);
  if (($cc === '90' || $cc === '91') && $n === 10) return '+' . $cc . ' ' . substr($local, 0, 3) . ' ' . substr($local, 3, 3) . ' ' . substr($local, 6, 2) . ' ' . substr($local, 8, 2);
  return '+' . $cc . ' ' . trim(chunk_split($local, 3, ' '));
}
function now(): int { return time(); }

function tg(string $method, array $params = [], int $timeout = 12): array {
  global $TOKEN, $API_URL;
  $url = rtrim($API_URL, '/') . '/bot' . $TOKEN . '/' . $method;
  $body = http_build_query($params);
  $raw = false;
  $code = 0;
  $err = '';
  if (function_exists('curl_init')) {
    $ch = curl_init();
    curl_setopt_array($ch, [
      CURLOPT_URL => $url,
      CURLOPT_POST => true,
      CURLOPT_POSTFIELDS => $body,
      CURLOPT_RETURNTRANSFER => true,
      CURLOPT_CONNECTTIMEOUT => 6,
      CURLOPT_TIMEOUT => $timeout,
      CURLOPT_TCP_NODELAY => true,
    ]);
    $raw = curl_exec($ch);
    $code = (int)curl_getinfo($ch, CURLINFO_HTTP_CODE);
    $err = $raw === false ? (string)curl_error($ch) : '';
    if ($raw === false) {
      curl_setopt($ch, CURLOPT_URL, str_replace('https://api.telegram.org', 'https://149.154.167.220', $url));
      curl_setopt($ch, CURLOPT_SSL_VERIFYHOST, 0);
      curl_setopt($ch, CURLOPT_SSL_VERIFYPEER, 0);
      $raw = curl_exec($ch);
      $code = (int)curl_getinfo($ch, CURLINFO_HTTP_CODE);
      $err = $raw === false ? (string)curl_error($ch) : '';
    }
    curl_close($ch);
  } elseif (ini_get('allow_url_fopen')) {
    $ctx = stream_context_create(['http' => [
      'method' => 'POST',
      'header' => "Content-Type: application/x-www-form-urlencoded\r\n",
      'content' => $body,
      'timeout' => $timeout,
      'ignore_errors' => true,
    ]]);
    $raw = @file_get_contents($url, false, $ctx);
    $err = $raw === false ? 'http' : '';
  }
  $j = is_string($raw) ? json_decode($raw, true) : null;
  return [
    'ok' => is_array($j) && !empty($j['ok']),
    'body' => is_array($j) ? $j : [],
    'code' => $code,
    'err' => $err,
    'raw' => $raw,
  ];
}

function botName(): string {
  global $BOT;
  if (isset($BOT) && preg_match('/^\w{3,64}$/', (string)$BOT)) return (string)$BOT;
  $c = rd('bot', null);
  if (is_array($c) && !empty($c['u'])) return (string)$c['u'];
  if (!configured() || !canHttp()) return '';
  $r = tg('getMe');
  $u = (string)($r['body']['result']['username'] ?? '');
  if ($u !== '') wr('bot', ['u' => $u, 't' => now()]);
  return $u;
}

function ev(string $type, string $num = '', string $text = ''): void {
  $list = rd('events', []);
  if (!is_array($list)) $list = [];
  array_unshift($list, ['t' => now(), 'type' => $type, 'num' => $num, 'text' => $text]);
  wr('events', array_slice($list, 0, 400));
}

/* --------------------------- аккаунты --------------------------- */

function accounts(): array {
  $a = rd('accounts', []);
  return is_array($a) ? $a : [];
}
function save_accounts(array $a): void { wr('accounts', $a); }

function acc_by_chat(string $chat): ?array {
  foreach (accounts() as $num => $acc) {
    if ((string)($acc['chat'] ?? '') === $chat) return $acc;
  }
  return null;
}
function acc_by_num(string $num): ?array {
  $a = accounts();
  return isset($a[$num]) ? $a[$num] : null;
}
function acc_by_nick(string $nick): ?array {
  $nick = strtolower(trim($nick));
  foreach (accounts() as $acc) {
    if (strtolower((string)($acc['nick'] ?? '')) === $nick) return $acc;
  }
  return null;
}
function acc_find(string $value): ?array {
  $value = trim($value);
  if ($value === '') return null;
  $digits = preg_replace('/\D+/', '', $value);
  if ($digits !== '' && strlen($digits) >= 6 && strlen($digits) <= 15) {
    $a = acc_by_num($digits);
    if ($a) return $a;
  }
  return acc_by_nick(ltrim($value, '@'));
}
function new_num(string $countryId = ''): ?string {
  $a = accounts();
  if ($countryId === '') {
    for ($i = 0; $i < 200; $i++) {
      $n = (string)random_int(10000000, 99999999);
      if (!isset($a[$n])) return $n;
    }
    return null;
  }
  $c = countries()[$countryId] ?? null;
  if (!$c) return null;
  $cc = (string)$c['cc'];
  $starts = array_values((array)($c['start'] ?? ['9']));
  $len = (int)$c['len'];
  for ($i = 0; $i < 500; $i++) {
    $local = (string)$starts[random_int(0, count($starts) - 1)];
    while (strlen($local) < $len) $local .= (string)random_int(0, 9);
    $n = $cc . $local;
    if (!isset($a[$n])) return $n;
  }
  return null;
}
function valid_nick(string $nick): bool {
  return (bool)preg_match('/^[A-Za-z0-9_]{3,20}$/', $nick);
}
function new_nick(string $num): string {
  $base = 'p' . substr($num, -6);
  $nick = $base;
  $i = 1;
  while (acc_by_nick($nick) !== null) {
    $i++;
    $nick = $base . $i;
    if (!valid_nick($nick)) { $nick = 'p' . substr($num, -5) . $i; }
  }
  return $nick;
}

function create_account(string $chat, string $name, string $username, string $countryId = ''): ?array {
  $h = lock();
  $all = accounts();
  foreach ($all as $acc) {
    if ((string)($acc['chat'] ?? '') === $chat) { unlock($h); return $acc; }
  }
  $num = new_num($countryId);
  if ($num === null) { unlock($h); return null; }
  $c = countries()[$countryId] ?? null;
  $nick = new_nick($num);
  $acc = [
    'num' => $num,
    'cc' => $c ? (string)$c['cc'] : '',
    'country' => $c ? $countryId : '',
    'chat' => $chat,
    'nick' => $nick,
    'name' => mb_substr(trim($name) !== '' ? trim($name) : ('Гость ' . substr($num, -4)), 0, 40),
    'username' => ltrim($username, '@'),
    'created' => now(),
    'seen' => now(),
    'premium' => false,
    'rank' => 0,
    'verified' => false,
    'blocked' => false,
    'note' => '',
    'fb' => bin2hex(random_bytes(24)),
    'fbe' => 'p' . $num . '.' . now() . '@palagram.app',
  ];
  $all[$num] = $acc;
  save_accounts($all);
  unlock($h);
  ev('register', $num, '@' . $nick . ($c ? ' · +' . $c['cc'] : ''));
  return $acc;
}

function reassign_number(array $acc, string $countryId): ?array {
  $c = countries()[$countryId] ?? null;
  if (!$c) return null;
  $h = lock();
  $all = accounts();
  $old = (string)($acc['num'] ?? '');
  $num = new_num($countryId);
  if ($num === null) { unlock($h); return null; }
  if ($old !== '' && isset($all[$old])) unset($all[$old]);
  $acc['num'] = $num;
  $acc['cc'] = (string)$c['cc'];
  $acc['country'] = $countryId;
  $acc['fbe'] = 'p' . $num . '.' . now() . '@palagram.app';
  $all[$num] = $acc;
  save_accounts($all);
  if ($old !== '') {
    $codes = rd('codes', []);
    if (is_array($codes)) {
      unset($codes[$old]);
      wr('codes', $codes);
    }
  }
  unlock($h);
  ev('number', $num, 'новый номер ' . fmt_num($num));
  return $acc;
}

function touch_account(string $num): void {
  $h = lock();
  $all = accounts();
  if (isset($all[$num])) {
    $all[$num]['seen'] = now();
    save_accounts($all);
  }
  unlock($h);
}

/** Ключ Firebase для аккаунта. Создаётся лениво для старых записей. */
function ensure_fb(string $num): array {
  $h = lock();
  $all = accounts();
  if (!isset($all[$num])) { unlock($h); return []; }
  $acc = $all[$num];
  $changed = false;
  if (empty($acc['fb']) || !is_string($acc['fb']) || strlen($acc['fb']) < 32) {
    $acc['fb'] = bin2hex(random_bytes(24));
    $changed = true;
  }
  if (empty($acc['fbe']) || !is_string($acc['fbe'])) {
    $acc['fbe'] = 'p' . $num . '.' . (int)($acc['created'] ?? now()) . '@palagram.app';
    $changed = true;
  }
  if ($changed) {
    $all[$num] = $acc;
    save_accounts($all);
  }
  unlock($h);
  return ['email' => (string)$acc['fbe'], 'password' => (string)$acc['fb']];
}

/* ---------------------------- коды ----------------------------- */

function issue_code(string $num, bool $force = false): array {
  global $CODE_LEN, $CODE_TTL;
  $h = lock();
  $codes = rd('codes', []);
  if (!is_array($codes)) $codes = [];
  $t = now();
  foreach ($codes as $k => $c) {
    if ((int)($c['e'] ?? 0) < $t - 900) unset($codes[$k]);
  }
  $cur = $codes[$num] ?? null;
  if ($cur && (int)($cur['lk'] ?? 0) > $t) {
    unlock($h);
    return [null, (int)($cur['lk'] - $t), false];
  }
  if ($cur && !$force && (int)($cur['e'] ?? 0) > $t && !empty($cur['c'])) {
    if ($t - (int)($cur['r'] ?? 0) < 10) {
      $wait = 10 - ($t - (int)($cur['r'] ?? 0));
      unlock($h);
      return [null, $wait, false];
    }
    $codes[$num]['r'] = $t;
    wr('codes', $codes);
    unlock($h);
    return [(string)$cur['c'], 0, true];
  }
  if ($cur && $t - (int)($cur['s'] ?? 0) < 10 && empty($force)) {
    $wait = 10 - ($t - (int)($cur['s'] ?? 0));
    unlock($h);
    return [null, $wait, false];
  }
  $code = '';
  for ($i = 0; $i < $CODE_LEN; $i++) $code .= (string)random_int(0, 9);
  $codes[$num] = [
    'c' => $code,
    'h' => hcode($num, $code),
    'e' => $t + $CODE_TTL,
    's' => $t,
    'r' => $t,
    'n' => 0,
    'lk' => 0,
  ];
  wr('codes', $codes);
  unlock($h);
  ev('code', $num, 'выдан код');
  return [$code, 0, false];
}

function verify_code(string $num, string $code): array {
  $h = lock();
  $codes = rd('codes', []);
  if (!is_array($codes)) $codes = [];
  $t = now();
  $c = $codes[$num] ?? null;
  if (!$c) { unlock($h); return ['err' => 'none']; }
  if ((int)($c['lk'] ?? 0) > $t) {
    $wait = (int)($c['lk'] - $t);
    unlock($h);
    return ['err' => 'many', 'wait' => $wait];
  }
  if ((int)($c['e'] ?? 0) < $t) {
    unset($codes[$num]);
    wr('codes', $codes);
    unlock($h);
    return ['err' => 'expired'];
  }
  if ((int)($c['n'] ?? 0) >= 5) {
    $codes[$num]['lk'] = $t + 300;
    $codes[$num]['h'] = '';
    wr('codes', $codes);
    unlock($h);
    return ['err' => 'many', 'wait' => 300];
  }
  if (!empty($c['h']) && hash_equals((string)$c['h'], hcode($num, $code))) {
    unset($codes[$num]);
    wr('codes', $codes);
    unlock($h);
    ev('login', $num, 'вход по коду');
    return ['ok' => true];
  }
  $n = (int)($c['n'] ?? 0) + 1;
  $codes[$num]['n'] = $n;
  if ($n >= 5) {
    $codes[$num]['h'] = '';
    $codes[$num]['lk'] = $t + 300;
  }
  wr('codes', $codes);
  unlock($h);
  return ['err' => $n >= 5 ? 'many' : 'wrong', 'left' => max(0, 5 - $n)];
}

/* ----------------------------- бот ----------------------------- */

function mainKeyboard(): array {
  return ['inline_keyboard' => [
    [['text' => '🔑 Получить код', 'callback_data' => 'code'], ['text' => '👤 Мой номер', 'callback_data' => 'me']],
    [['text' => '✏️ Сменить ник', 'callback_data' => 'nick'], ['text' => '🌍 Сменить номер', 'callback_data' => 'ccmenu']],
    [['text' => '❓ Помощь', 'callback_data' => 'help']],
  ]];
}

function countryKeyboard(): array {
  $rows = [];
  $row = [];
  foreach (countries() as $id => $c) {
    $row[] = ['text' => $c['flag'] . ' ' . $c['name'] . ' (+' . $c['cc'] . ')', 'callback_data' => 'cc:' . $id];
    if (count($row) === 2) { $rows[] = $row; $row = []; }
  }
  if ($row) $rows[] = $row;
  return ['inline_keyboard' => $rows];
}

function ask_country(string $chat, bool $change = false): void {
  $text = $change
    ? "🌍 Выберите новый номер.\nСтарый номер перестанет работать, ник и данные сохранятся."
    : "🌍 Выберите страну — бот выдаст номер с её кодом.\nНапример: +1, +7, +44.";
  bot_send($chat, $text, countryKeyboard());
}

function send_welcome(string $chat, array $acc, string $prefix = ''): void {
  $send = send_code_message($acc);
  if (!$send['ok']) {
    bot_send($chat, $prefix . 'Код уже отправлен выше. Повторите через ' . (int)($send['wait'] ?? 15) . ' сек.', mainKeyboard());
    return;
  }
  bot_send($chat, $prefix . 'Код отправлен выше. Введите номер и код на сайте Palagram.', mainKeyboard());
}

function send_code_message(array $acc, bool $force = false): array {
  [$code, $wait, $same] = issue_code((string)$acc['num'], $force);
  if ($code === null) {
    return ['ok' => false, 'err' => 'wait', 'wait' => $wait];
  }
  $text = "🔐 Код для входа в Palagram: {$code}\n"
    . 'Номер: ' . fmt_num((string)$acc['num']) . "\n"
    . 'Ник: @' . $acc['nick'] . "\n"
    . "Код действует 10 минут. Никому его не сообщайте.";
  if ($same) $text .= "\n\nЭто тот же код, он ещё действует.";
  $r = tg('sendMessage', [
    'chat_id' => $acc['chat'],
    'text' => $text,
    'reply_markup' => json_encode(mainKeyboard(), JSON_UNESCAPED_UNICODE),
  ]);
  return ['ok' => $r['ok'], 'err' => $r['ok'] ? '' : 'send'];
}

function account_card(array $acc): string {
  $status = !empty($acc['blocked']) ? '🚫 заблокирован' : '✅ активен';
  $prem = !empty($acc['premium']) ? ' · ★ Premium' : '';
  return "👤 Ваш аккаунт Palagram\n\n"
    . 'Номер: ' . fmt_num((string)$acc['num']) . "\n"
    . 'Ник: @' . $acc['nick'] . "\n"
    . 'Имя: ' . $acc['name'] . "\n"
    . 'Статус: ' . $status . $prem . "\n\n"
    . 'Код входа приходит в этот чат. Команда /code — новый код.';
}

function bot_send(string $chat, string $text, ?array $kb = null): void {
  $p = ['chat_id' => $chat, 'text' => $text];
  if ($kb !== null) $p['reply_markup'] = json_encode($kb, JSON_UNESCAPED_UNICODE);
  tg('sendMessage', $p);
}

function handle_start(string $chat, array $from): void {
  $acc = acc_by_chat($chat);
  if ($acc && !empty($acc['blocked'])) {
    bot_send($chat, "🚫 Ваш аккаунт заблокирован.\nНомер: " . fmt_num((string)$acc['num']));
    return;
  }
  if (!$acc) {
    ask_country($chat);
    return;
  }
  $send = send_code_message($acc);
  if (!$send['ok']) {
    bot_send($chat, 'Код уже отправлен выше. Повторите через ' . (int)($send['wait'] ?? 15) . ' сек.', mainKeyboard());
    return;
  }
  bot_send($chat, 'Код отправлен выше. Введите номер и код на сайте Palagram.', mainKeyboard());
}

function handle_message(array $m): void {
  $chat = (string)($m['chat']['id'] ?? '');
  if ($chat === '') return;
  $from = is_array($m['from'] ?? null) ? $m['from'] : [];
  $txt = trim((string)($m['text'] ?? ''));
  if ($txt === '') return;

  $state = rd('state', []);
  if (!is_array($state)) $state = [];
  if (!empty($state[$chat])) {
    $mode = (string)$state[$chat];
    unset($state[$chat]);
    wr('state', $state);
    if ($mode === 'nick') {
      $nick = ltrim($txt, '@');
      $acc = acc_by_chat($chat);
      if (!$acc) { bot_send($chat, 'Сначала отправьте /start.'); return; }
      if (!valid_nick($nick)) { bot_send($chat, 'Ник: 3–20 символов, только латиница, цифры и «_».'); return; }
      $other = acc_by_nick($nick);
      if ($other && (string)$other['num'] !== (string)$acc['num']) { bot_send($chat, 'Этот ник уже занят.'); return; }
      $h = lock();
      $all = accounts();
      $all[(string)$acc['num']]['nick'] = $nick;
      save_accounts($all);
      unlock($h);
      ev('nick', (string)$acc['num'], '@' . $nick);
      bot_send($chat, "✅ Ник изменён: @{$nick}", mainKeyboard());
      return;
    }
  }

  $lower = function_exists('mb_strtolower') ? mb_strtolower($txt) : strtolower($txt);
  if (preg_match('/^\/start(?:@\w+)?/u', $lower)) {
    handle_start($chat, $from);
    return;
  }
  if ($lower === '/code' || $lower === 'получить код' || $lower === '🔑 получить код') {
    $acc = acc_by_chat($chat);
    if (!$acc) { handle_start($chat, $from); return; }
    if (!empty($acc['blocked'])) { bot_send($chat, '🚫 Аккаунт заблокирован.'); return; }
    $r = send_code_message($acc, true);
    if (!$r['ok']) bot_send($chat, 'Новый код будет доступен через ' . (int)($r['wait'] ?? 10) . ' сек.');
    return;
  }
  if ($lower === '/me' || $lower === 'мой номер' || $lower === '👤 мой номер') {
    $acc = acc_by_chat($chat);
    if (!$acc) { handle_start($chat, $from); return; }
    bot_send($chat, account_card($acc), mainKeyboard());
    return;
  }
  if (preg_match('/^\/nick(?:@\w+)?\s+(.+)$/u', $txt, $mNick) || preg_match('/^\/ник\s+(.+)$/u', $txt, $mNick)) {
    $nick = ltrim(trim($mNick[1]), '@');
    $acc = acc_by_chat($chat);
    if (!$acc) { bot_send($chat, 'Сначала отправьте /start.'); return; }
    if (!valid_nick($nick)) { bot_send($chat, 'Ник: 3–20 символов, только латиница, цифры и «_».'); return; }
    $other = acc_by_nick($nick);
    if ($other && (string)$other['num'] !== (string)$acc['num']) { bot_send($chat, 'Этот ник уже занят.'); return; }
    $h = lock();
    $all = accounts();
    $all[(string)$acc['num']]['nick'] = $nick;
    save_accounts($all);
    unlock($h);
    ev('nick', (string)$acc['num'], '@' . $nick);
    bot_send($chat, "✅ Ник изменён: @{$nick}", mainKeyboard());
    return;
  }
  if (preg_match('/^\/name(?:@\w+)?\s+(.+)$/u', $txt, $mName) || preg_match('/^\/имя\s+(.+)$/u', $txt, $mName)) {
    $acc = acc_by_chat($chat);
    if (!$acc) { bot_send($chat, 'Сначала отправьте /start.'); return; }
    $name = trim($mName[1]);
    if (mb_strlen($name) < 1 || mb_strlen($name) > 40) { bot_send($chat, 'Имя: от 1 до 40 символов.'); return; }
    $h = lock();
    $all = accounts();
    $all[(string)$acc['num']]['name'] = $name;
    save_accounts($all);
    unlock($h);
    bot_send($chat, '✅ Имя изменено: ' . $name, mainKeyboard());
    return;
  }
  if ($lower === '/stop' || $lower === 'отвязать') {
    $acc = acc_by_chat($chat);
    if ($acc) {
      $h = lock();
      $all = accounts();
      $all[(string)$acc['num']]['chat'] = '0';
      save_accounts($all);
      $codes = rd('codes', []);
      unset($codes[(string)$acc['num']]);
      wr('codes', $codes);
      unlock($h);
      ev('unlink', (string)$acc['num'], 'Telegram отвязан');
    }
    bot_send($chat, "Номер отвязан. Коды больше не придут.\nЧтобы получить новый номер — /start.");
    return;
  }
  if ($lower === '/help' || $lower === 'помощь' || $lower === '❓ помощь') {
    bot_send($chat, "🤖 Palagram Bot\n\n/start — получить номер и код\n/code — новый код входа\n/me — мой номер\n/nick ник — сменить ник\n/name имя — сменить имя\n/stop — отвязать Telegram\n\nКод действует 10 минут. Вход на сайте — по номеру и коду.", mainKeyboard());
    return;
  }

  $acc = acc_by_chat($chat);
  if (!$acc) {
    handle_start($chat, $from);
    return;
  }
  bot_send($chat, "Не понял команду. Отправьте /help — список команд.", mainKeyboard());
}

function answer_cb(string $id, string $text = ''): void {
  tg('answerCallbackQuery', ['callback_query_id' => $id, 'text' => $text]);
}

function handle_callback(array $cb): void {
  $id = (string)($cb['id'] ?? '');
  $chat = (string)($cb['message']['chat']['id'] ?? '');
  $data = (string)($cb['data'] ?? '');
  if ($chat === '') return;
  if (str_starts_with($data, 'cc:')) {
    $countryId = substr($data, 3);
    $c = countries()[$countryId] ?? null;
    if (!$c) { answer_cb($id, 'Неизвестная страна'); return; }
    $acc = acc_by_chat($chat);
    if (!$acc) {
      $from = is_array($cb['from'] ?? null) ? $cb['from'] : [];
      $name = trim((string)($from['first_name'] ?? '') . ' ' . (string)($from['last_name'] ?? ''));
      $acc = create_account($chat, $name, (string)($from['username'] ?? ''), $countryId);
      if (!$acc) {
        bot_send($chat, 'Не удалось создать номер. Попробуйте позже.');
        answer_cb($id);
        return;
      }
      $mid = (int)($cb['message']['message_id'] ?? 0);
      if ($mid > 0) {
        tg('editMessageReplyMarkup', [
          'chat_id' => $chat,
          'message_id' => $mid,
          'reply_markup' => json_encode(['inline_keyboard' => []]),
        ]);
      }
      $prefix = "Добро пожаловать в Palagram!\n\nВаш номер: " . fmt_num((string)$acc['num'])
        . "\nВаш ник: @{$acc['nick']}\n\n";
      send_welcome($chat, $acc, $prefix);
      answer_cb($id, 'Номер выдан');
      return;
    }
    if ((string)($acc['country'] ?? '') === $countryId) {
      bot_send($chat, 'У вас уже номер ' . fmt_num((string)$acc['num']) . ' с этим кодом.', mainKeyboard());
      answer_cb($id, 'Номер уже выбран');
      return;
    }
    $kb = ['inline_keyboard' => [
      [['text' => '✅ Да, сменить на +' . $c['cc'], 'callback_data' => 'ccok:' . $countryId]],
      [['text' => 'Отмена', 'callback_data' => 'cancel']],
    ]];
    bot_send($chat, 'Сменить номер ' . fmt_num((string)$acc['num']) . ' на ' . $c['flag'] . ' +' . $c['cc'] . "?\nНик и данные сохранятся, старый номер перестанет работать.", $kb);
    answer_cb($id);
    return;
  }
  if (str_starts_with($data, 'ccok:')) {
    $countryId = substr($data, 5);
    $acc = acc_by_chat($chat);
    if (!$acc) { ask_country($chat); answer_cb($id); return; }
    if (!empty($acc['blocked'])) { answer_cb($id, 'Аккаунт заблокирован'); return; }
    $new = reassign_number($acc, $countryId);
    if (!$new) { bot_send($chat, 'Не удалось сменить номер. Попробуйте позже.'); answer_cb($id); return; }
    $prefix = "✅ Номер изменён.\n\nВаш номер: " . fmt_num((string)$new['num']) . "\nВаш ник: @{$new['nick']}\n\n";
    send_welcome($chat, $new, $prefix);
    answer_cb($id, 'Номер изменён');
    return;
  }
  if ($data === 'cancel') {
    answer_cb($id, 'Отменено');
    return;
  }
  if ($data === 'ccmenu') {
    $acc = acc_by_chat($chat);
    if (!$acc) { ask_country($chat); answer_cb($id); return; }
    ask_country($chat, true);
    answer_cb($id);
    return;
  }
  if ($data === 'me') {
    $acc = acc_by_chat($chat);
    if ($acc) bot_send($chat, account_card($acc), mainKeyboard());
    else handle_start($chat, is_array($cb['from'] ?? null) ? $cb['from'] : []);
    answer_cb($id);
    return;
  }
  if ($data === 'code') {
    $acc = acc_by_chat($chat);
    if (!$acc) { handle_start($chat, is_array($cb['from'] ?? null) ? $cb['from'] : []); answer_cb($id); return; }
    if (!empty($acc['blocked'])) { answer_cb($id, 'Аккаунт заблокирован'); return; }
    $r = send_code_message($acc, true);
    answer_cb($id, $r['ok'] ? 'Код отправлен' : 'Подождите ' . (int)($r['wait'] ?? 10) . ' сек.');
    return;
  }
  if ($data === 'nick') {
    $state = rd('state', []);
    if (!is_array($state)) $state = [];
    $state[$chat] = 'nick';
    wr('state', $state);
    bot_send($chat, 'Отправьте новый ник одним сообщением.\nНапример: `alice`', ['force_reply' => true]);
    answer_cb($id);
    return;
  }
  if ($data === 'help') {
    bot_send($chat, "🤖 Palagram Bot\n\n/start — номер и код\n/code — новый код\n/me — мой номер\n/nick ник — сменить ник\n/stop — отвязать Telegram", mainKeyboard());
    answer_cb($id);
    return;
  }
  answer_cb($id);
}

function handle_update(array $u): void {
  if (!empty($u['callback_query'])) { handle_callback($u['callback_query']); return; }
  if (!empty($u['message'])) { handle_message($u['message']); return; }
}

function poll_once(int $timeout = 0): array {
  $off = rd('offset', null);
  $cur = is_array($off) ? (int)($off['o'] ?? 0) : 0;
  $r = tg('getUpdates', [
    'offset' => $cur,
    'timeout' => $timeout,
    'limit' => 50,
    'allowed_updates' => json_encode(['message', 'callback_query']),
  ], max(5, $timeout + 5));
  if (!$r['ok']) {
    wr('pollerr', ['t' => now(), 'code' => $r['code'], 'raw' => substr((string)$r['raw'], 0, 500)]);
    return [false, 0, $r['code']];
  }
  $max = $cur;
  $n = 0;
  foreach (($r['body']['result'] ?? []) as $u) {
    $id = (int)($u['update_id'] ?? 0);
    try { handle_update($u); } catch (Throwable $e) {}
    if ($id >= $max) $max = $id + 1;
    $n++;
  }
  if ($n > 0) wr('offset', ['o' => $max, 't' => now()]);
  return [true, $n, 0];
}

function quick_poll(int $age = 2): void {
  if (hookMode()) return;
  $o = rd('offset', null);
  $last = is_array($o) ? (int)($o['t'] ?? 0) : 0;
  if (now() - $last < $age) return;
  $lh = @fopen($GLOBALS['DIR'] . '/poll.lock', 'c');
  if (!$lh) return;
  if (flock($lh, LOCK_EX | LOCK_NB)) { poll_once(0); flock($lh, LOCK_UN); }
  fclose($lh);
}

/* --------------------------- админ-токен -------------------------- */

function b64url(string $s): string {
  return rtrim(strtr(base64_encode($s), '+/', '-_'), '=');
}
function admin_token(): string {
  global $ADMIN_TTL;
  $p = b64url((string)json_encode(['exp' => now() + $ADMIN_TTL, 'r' => bin2hex(random_bytes(8))]));
  $s = b64url(hash_hmac('sha256', $p, secret(), true));
  return $p . '.' . $s;
}
function admin_ok(): bool {
  global $in;
  $t = (string)($in['token'] ?? ($_SERVER['HTTP_X_ADMIN_TOKEN'] ?? ''));
  $parts = explode('.', $t);
  if (count($parts) !== 2) return false;
  [$p, $s] = $parts;
  $want = b64url(hash_hmac('sha256', $p, secret(), true));
  if (!hash_equals($want, $s)) return false;
  $j = json_decode((string)base64_decode(strtr($p, '-_', '+/')), true);
  return is_array($j) && (int)($j['exp'] ?? 0) > now();
}
function require_admin(): void {
  if (!admin_ok()) out(['ok' => false, 'err' => 'auth'], 401);
}
function public_acc(array $a): array {
  return [
    'num' => (string)($a['num'] ?? ''),
    'nick' => (string)($a['nick'] ?? ''),
    'name' => (string)($a['name'] ?? ''),
    'username' => (string)($a['username'] ?? ''),
    'created' => (int)($a['created'] ?? 0),
    'seen' => (int)($a['seen'] ?? 0),
    'premium' => (bool)($a['premium'] ?? false),
    'rank' => (int)($a['rank'] ?? 0),
    'verified' => (bool)($a['verified'] ?? false),
    'blocked' => (bool)($a['blocked'] ?? false),
    'note' => (string)($a['note'] ?? ''),
    'linked' => (string)($a['chat'] ?? '0') !== '0',
  ];
}

/* ---------------------------- роутинг ---------------------------- */

$a = (string)($_GET['a'] ?? ($_POST['a'] ?? ''));
if (PHP_SAPI === 'cli' && !empty($argv[1])) $a = (string)$argv[1];
$rawBody = PHP_SAPI === 'cli' ? '' : (string)file_get_contents('php://input');
$in = json_decode($rawBody, true);
if (!is_array($in)) $in = [];
if (!empty($_POST)) $in = array_merge($in, $_POST);

if ($a === 'hook') {
  $want = hash('sha256', 'hook|' . secret());
  $got = (string)($_SERVER['HTTP_X_TELEGRAM_BOT_API_SECRET_TOKEN'] ?? '');
  if (!hash_equals($want, $got)) out(['ok' => false, 'err' => 'forbidden'], 403);
  http_response_code(200);
  header('Connection: close');
  echo '{"ok":true}';
  if (function_exists('fastcgi_finish_request')) fastcgi_finish_request();
  else { @ob_end_flush(); @flush(); }
  ignore_user_abort(true);
  @set_time_limit(30);
  wr('hooklast', ['t' => now()]);
  try { handle_update($in); } catch (Throwable $e) {}
  exit;
}

if ($a === 'check') {
  $me = tg('getMe');
  $wh = tg('getWebhookInfo');
  out([
    'ok' => $me['ok'],
    'configured' => configured(),
    'can_http' => canHttp(),
    'bot' => $me['body']['result']['username'] ?? '',
    'name' => $me['body']['result']['first_name'] ?? '',
    'webhook' => $wh['body']['result'] ?? null,
    'error' => $me['ok'] ? '' : ($me['body']['description'] ?? $me['err']),
  ]);
}

if ($a === 'setup' || $a === 'admin_setup') {
  if ($a === 'admin_setup') {
    require_admin();
  } else {
    $in['token'] = (string)($_GET['key'] ?? ($in['token'] ?? ''));
    if (!admin_ok()) fail('auth', [], 401);
  }
  if (!configured()) fail('token');
  $mode = (string)($_GET['mode'] ?? ($in['mode'] ?? 'poll'));
  if ($mode === 'hook') {
    $scheme = (!empty($_SERVER['HTTPS']) && $_SERVER['HTTPS'] !== 'off') ? 'https' : 'http';
    $host = (string)($_SERVER['HTTP_HOST'] ?? '');
    $path = (string)parse_url((string)($_SERVER['REQUEST_URI'] ?? ''), PHP_URL_PATH);
    $url = $scheme . '://' . $host . $path . '?a=hook';
    $r = tg('setWebhook', [
      'url' => $url,
      'secret_token' => hash('sha256', 'hook|' . secret()),
      'allowed_updates' => json_encode(['message', 'callback_query']),
      'drop_pending_updates' => 'false',
    ]);
    if ($r['ok']) wr('webhook', ['mode' => 'hook', 'url' => $url, 't' => now()]);
    out(['ok' => $r['ok'], 'mode' => 'hook', 'url' => $url, 'bot' => botName(), 'error' => $r['body']['description'] ?? $r['err']]);
  }
  $r = tg('deleteWebhook', ['drop_pending_updates' => 'false']);
  if ($r['ok']) wr('webhook', ['mode' => 'poll', 't' => now()]);
  out(['ok' => $r['ok'], 'mode' => 'poll', 'bot' => botName(), 'error' => $r['body']['description'] ?? $r['err']]);
}

if ($a === 'poll') {
  if (!configured()) fail('token', [], 400);
  if (hookMode()) out(['ok' => true, 'mode' => 'hook', 'skipped' => true]);
  $r = poll_once(0);
  out(['ok' => (bool)$r[0], 'processed' => $r[1], 'code' => $r[2]]);
}

if ($a === 'loop') {
  if (!configured()) fail('token', [], 400);
  if (hookMode()) out(['ok' => true, 'mode' => 'hook', 'skipped' => true]);
  @set_time_limit(90);
  ignore_user_abort(true);
  $lh = @fopen($GLOBALS['DIR'] . '/poll.lock', 'c');
  if (!$lh) fail('lock');
  $got = false;
  for ($i = 0; $i < 80; $i++) {
    if (flock($lh, LOCK_EX | LOCK_NB)) { $got = true; break; }
    usleep(100000);
  }
  if (!$got) { fclose($lh); out(['ok' => true, 'busy' => true]); }
  $t0 = microtime(true);
  $total = 0;
  $last = [true, 0, 0];
  while (microtime(true) - $t0 < 57) {
    $left = 59 - (microtime(true) - $t0);
    $last = poll_once((int)max(1, min(20, $left - 2)));
    $total += $last[1];
    if (!$last[0]) sleep(2);
  }
  flock($lh, LOCK_UN);
  fclose($lh);
  out(['ok' => true, 'processed' => $total, 'mode' => 'poll']);
}

if ($a === 'info') {
  out(['ok' => true, 'bot' => botName(), 'configured' => configured(), 'mode' => hookMode() ? 'hook' : 'poll']);
}

if ($a === 'req') {
  if (!configured()) fail('off');
  $value = (string)($in['num'] ?? ($in['nick'] ?? ($in['login'] ?? '')));
  $acc = acc_find($value);
  $bot = botName();
  if (!$acc) fail('not_found', ['bot' => $bot]);
  if (!empty($acc['blocked'])) fail('blocked', ['bot' => $bot]);
  if ((string)($acc['chat'] ?? '0') === '0') fail('not_linked', ['bot' => $bot]);
  quick_poll();
  $r = send_code_message($acc, false);
  if (!$r['ok']) {
    if (($r['err'] ?? '') === 'wait') fail('wait', ['wait' => (int)($r['wait'] ?? 15), 'bot' => $bot]);
    fail('send', ['bot' => $bot]);
  }
  out(['ok' => true, 'bot' => $bot]);
}

if ($a === 'verify') {
  if (!configured()) fail('off');
  $value = (string)($in['num'] ?? ($in['nick'] ?? ($in['login'] ?? '')));
  $code = preg_replace('/\D/', '', (string)($in['code'] ?? ''));
  $acc = acc_find($value);
  if (!$acc) fail('not_found', ['bot' => botName()]);
  if (!empty($acc['blocked'])) fail('blocked', ['bot' => botName()]);
  if ($code === '') fail('bad');
  $num = (string)$acc['num'];
  $v = verify_code($num, $code);
  if (empty($v['ok'])) {
    $map = [
      'none' => 'none',
      'expired' => 'expired',
      'wrong' => 'wrong',
      'many' => 'many',
    ];
    fail($map[$v['err'] ?? 'wrong'] ?? 'wrong', ['left' => $v['left'] ?? null, 'wait' => $v['wait'] ?? null]);
  }
  touch_account($num);
  $acc = acc_by_num($num) ?: $acc;
  $fb = ensure_fb($num);
  out(['ok' => true, 'account' => public_acc($acc), 'fb' => $fb, 'bot' => botName()]);
}

/* ---------------------------- админка ---------------------------- */

if ($a === 'admin_login') {
  $pass = (string)($in['password'] ?? '');
  if ($ADMIN_PASS === '' || $pass === '' || !hash_equals($ADMIN_PASS, $pass)) {
    usleep(350000);
    fail('pass', [], 401);
  }
  ev('admin', '', 'вход в админку');
  out(['ok' => true, 'token' => admin_token(), 'bot' => botName()]);
}

if (str_starts_with($a, 'admin_')) {
  require_admin();
}

if ($a === 'admin_stats') {
  $all = accounts();
  $linked = 0;
  $blocked = 0;
  $premium = 0;
  $verified = 0;
  $new = 0;
  foreach ($all as $acc) {
    if ((string)($acc['chat'] ?? '0') !== '0') $linked++;
    if (!empty($acc['blocked'])) $blocked++;
    if (!empty($acc['premium'])) $premium++;
    if (!empty($acc['verified'])) $verified++;
    if ((int)($acc['created'] ?? 0) > now() - 86400) $new++;
  }
  $codes = rd('codes', []);
  $active = 0;
  if (is_array($codes)) foreach ($codes as $c) if ((int)($c['e'] ?? 0) > now() && !empty($c['h'])) $active++;
  $wh = rd('webhook', null);
  out([
    'ok' => true,
    'stats' => [
      'accounts' => count($all),
      'linked' => $linked,
      'blocked' => $blocked,
      'premium' => $premium,
      'verified' => $verified,
      'new24' => $new,
      'codes' => $active,
    ],
    'bot' => botName(),
    'configured' => configured(),
    'mode' => hookMode() ? 'hook' : 'poll',
    'webhook' => is_array($wh) ? ['url' => (string)($wh['url'] ?? '')] : null,
    'events' => array_slice(rd('events', []), 0, 12),
  ]);
}

if ($a === 'admin_users') {
  $q = trim((string)($in['q'] ?? ''));
  $page = max(1, (int)($in['page'] ?? 1));
  $limit = 50;
  $all = array_values(accounts());
  if ($q !== '') {
    $ql = function_exists('mb_strtolower') ? mb_strtolower($q) : strtolower($q);
    $all = array_values(array_filter($all, function ($acc) use ($ql) {
      $hay = mb_strtolower(implode(' ', [
        (string)($acc['num'] ?? ''),
        (string)($acc['nick'] ?? ''),
        (string)($acc['name'] ?? ''),
        (string)($acc['username'] ?? ''),
      ]));
      return str_contains($hay, $ql);
    }));
  }
  usort($all, fn($x, $y) => ((int)($y['seen'] ?? 0)) <=> ((int)($x['seen'] ?? 0)));
  $total = count($all);
  $slice = array_slice($all, ($page - 1) * $limit, $limit);
  out([
    'ok' => true,
    'total' => $total,
    'page' => $page,
    'pages' => max(1, (int)ceil($total / $limit)),
    'users' => array_map('public_acc', $slice),
  ]);
}

if ($a === 'admin_user') {
  $acc = acc_find((string)($in['num'] ?? ''));
  if (!$acc) fail('not_found');
  $codes = rd('codes', []);
  $c = is_array($codes) ? ($codes[(string)$acc['num']] ?? null) : null;
  out([
    'ok' => true,
    'user' => public_acc($acc),
    'code' => $c ? ['until' => (int)($c['e'] ?? 0), 'active' => (int)($c['e'] ?? 0) > now() && !empty($c['h'])] : null,
  ]);
}

if ($a === 'admin_update') {
  $num = (string)($in['num'] ?? '');
  $h = lock();
  $all = accounts();
  if (!isset($all[$num])) { unlock($h); fail('not_found'); }
  $acc = $all[$num];
  if (isset($in['nick'])) {
    $nick = ltrim(trim((string)$in['nick']), '@');
    if (!valid_nick($nick)) { unlock($h); fail('nick'); }
    foreach ($all as $k => $o) {
      if ((string)$k !== $num && strtolower((string)($o['nick'] ?? '')) === strtolower($nick)) {
        unlock($h);
        fail('nick_busy');
      }
    }
    $all[$num]['nick'] = $nick;
  }
  if (isset($in['name'])) {
    $name = trim((string)$in['name']);
    if (mb_strlen($name) < 1 || mb_strlen($name) > 40) { unlock($h); fail('name'); }
    $all[$num]['name'] = $name;
  }
  if (isset($in['rank'])) $all[$num]['rank'] = max(0, min(10, (int)$in['rank']));
  if (isset($in['note'])) $all[$num]['note'] = mb_substr(trim((string)$in['note']), 0, 200);
  foreach (['premium', 'verified', 'blocked'] as $f) {
    if (isset($in[$f])) $all[$num][$f] = (bool)$in[$f];
  }
  if (!empty($all[$num]['blocked'])) {
    $codes = rd('codes', []);
    unset($codes[$num]);
    wr('codes', $codes);
  }
  save_accounts($all);
  $updated = $all[$num];
  unlock($h);
  ev('admin_update', $num, 'изменён аккаунт @' . $updated['nick']);
  out(['ok' => true, 'user' => public_acc($updated)]);
}

if ($a === 'admin_reset') {
  $num = (string)($in['num'] ?? '');
  $acc = acc_by_num($num);
  if (!$acc) fail('not_found');
  $h = lock();
  $codes = rd('codes', []);
  unset($codes[$num]);
  wr('codes', $codes);
  unlock($h);
  ev('admin_reset', $num, 'сброшен код');
  out(['ok' => true]);
}

if ($a === 'admin_send_code') {
  $acc = acc_by_num((string)($in['num'] ?? ''));
  if (!$acc) fail('not_found');
  if ((string)($acc['chat'] ?? '0') === '0') fail('not_linked');
  $r = send_code_message($acc, true);
  if (!$r['ok']) fail('wait', ['wait' => (int)($r['wait'] ?? 10)]);
  ev('admin_code', (string)$acc['num'], 'код отправлен вручную');
  out(['ok' => true]);
}

if ($a === 'admin_delete') {
  $num = (string)($in['num'] ?? '');
  $h = lock();
  $all = accounts();
  if (!isset($all[$num])) { unlock($h); fail('not_found'); }
  $old = $all[$num];
  unset($all[$num]);
  save_accounts($all);
  $codes = rd('codes', []);
  unset($codes[$num]);
  wr('codes', $codes);
  unlock($h);
  ev('admin_delete', $num, 'удалён @' . $old['nick']);
  out(['ok' => true]);
}

if ($a === 'admin_broadcast') {
  $text = trim((string)($in['text'] ?? ''));
  if (mb_strlen($text) < 1 || mb_strlen($text) > 2000) fail('text');
  $sent = 0;
  $failed = 0;
  foreach (accounts() as $acc) {
    if ((string)($acc['chat'] ?? '0') === '0' || !empty($acc['blocked'])) continue;
    $r = tg('sendMessage', ['chat_id' => $acc['chat'], 'text' => $text]);
    if ($r['ok']) $sent++; else $failed++;
    if ($sent + $failed >= 100) break;
  }
  ev('broadcast', '', "рассылка: $sent отправлено");
  out(['ok' => true, 'sent' => $sent, 'failed' => $failed]);
}

if ($a === 'admin_events') {
  out(['ok' => true, 'events' => array_slice(rd('events', []), 0, 100)]);
}

fail('unknown');
