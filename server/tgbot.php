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
$ADMIN_NAME  = (string)($CONFIG['admin_name'] ?? 'Главный');
$SITE_NAME   = (string)($CONFIG['site_name'] ?? 'Palagram');
$CURRENCY    = (string)($CONFIG['currency'] ?? 'граммы');
$DATABASE    = rtrim((string)($CONFIG['database_url'] ?? ''), '/');
$CODE_TTL    = 600;                            // код живёт 10 минут
$CODE_LEN    = 6;
$START_BONUS = max(0, (int)($CONFIG['start_bonus'] ?? 150)); // стартовый бонус новым аккаунтам, граммы
$PREMIUM_PRICE = max(0, (int)($CONFIG['premium_price'] ?? 500)); // цена Premium в граммах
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
function admins(): array {
  $a = rd('admins', []);
  return is_array($a) ? $a : [];
}
function save_admins(array $a): void { wr('admins', $a); }
function admin_name_ok(string $name): bool {
  return (bool)preg_match('/^[\p{L}\p{N} _.\-]{2,32}$/u', $name);
}
function admin_find(string $name): ?array {
  $needle = function_exists('mb_strtolower') ? mb_strtolower($name) : strtolower($name);
  foreach (admins() as $admin) {
    $candidate = (string)($admin['name'] ?? '');
    $hay = function_exists('mb_strtolower') ? mb_strtolower($candidate) : strtolower($candidate);
    if ($hay === $needle) return $admin;
  }
  return null;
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

function start_bonus(): int {
  global $START_BONUS;
  return max(0, (int)$START_BONUS);
}

function fmt_grams(int $value): string {
  $n = abs($value) % 100;
  $n1 = $n % 10;
  if ($n > 10 && $n < 20) return $value . ' грамм';
  if ($n1 === 1) return $value . ' грамм';
  if ($n1 >= 2 && $n1 <= 4) return $value . ' грамма';
  return $value . ' грамм';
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

/** Данные зеркала кошелька для RTDB. Пустой массив, если у аккаунта нет ника. */
function fb_account_payload(array $acc): array {
  $nick = (string)($acc['nick'] ?? '');
  if ($nick === '') return [];
  $pid = account_id($acc);
  $vf = [];
  if (!empty($acc['vf']) && is_array($acc['vf'])) {
    foreach ($acc['vf'] as $id) {
      if (is_string($id) && $id !== '') $vf[] = $id;
    }
  }
  return [
    'pid' => $pid,
    'nick' => $nick,
    'nicks' => acc_extra_nicks($acc),
    'banner' => (string)($acc['banner'] ?? ''),
    'banner_type' => (string)($acc['banner_type'] ?? ''),
    'num' => (string)($acc['num'] ?? ''),
    'name' => (string)($acc['name'] ?? ''),
    'bal' => (int)($acc['bal'] ?? 0),
    'deleted' => !empty($acc['deleted']),
    'blocked' => !empty($acc['blocked']),
    'premium' => !empty($acc['premium']),
    'rank' => (int)($acc['rank'] ?? 0),
    'verified' => !empty($acc['verified']),
    'vf' => array_values($vf),
    'updated' => now(),
  ];
}

/** Зеркало кошелька в Firebase для приложения. Ключ — Palagram ID. */
function fb_sync_account(array $acc): void {
  global $DATABASE;
  if ($DATABASE === '') return;
  $payloadArr = fb_account_payload($acc);
  if (!$payloadArr) return;
  $payload = json_encode($payloadArr, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
  $url = $DATABASE . '/palagram/accounts/' . rawurlencode((string)$payloadArr['pid']) . '.json';
  if (function_exists('curl_init')) {
    $h = curl_init($url);
    curl_setopt_array($h, [
      CURLOPT_CUSTOMREQUEST => 'PUT',
      CURLOPT_POSTFIELDS => $payload,
      CURLOPT_HTTPHEADER => ['Content-Type: application/json'],
      CURLOPT_RETURNTRANSFER => true,
      CURLOPT_TIMEOUT => 3,
      CURLOPT_CONNECTTIMEOUT => 2,
    ]);
    @curl_exec($h);
    @curl_close($h);
    return;
  }
  @file_get_contents($url, false, stream_context_create(['http' => [
    'method' => 'PUT',
    'header' => "Content-Type: application/json\r\n",
    'content' => $payload,
    'timeout' => 3,
  ]]));
}

function fb_delete_account(string $pid): void {
  global $DATABASE;
  if ($DATABASE === '' || $pid === '') return;
  $url = $DATABASE . '/palagram/accounts/' . rawurlencode($pid) . '.json';
  if (function_exists('curl_init')) {
    $h = curl_init($url);
    curl_setopt_array($h, [
      CURLOPT_CUSTOMREQUEST => 'DELETE',
      CURLOPT_RETURNTRANSFER => true,
      CURLOPT_TIMEOUT => 3,
      CURLOPT_CONNECTTIMEOUT => 2,
    ]);
    @curl_exec($h);
    @curl_close($h);
    return;
  }
  @file_get_contents($url, false, stream_context_create(['http' => [
    'method' => 'DELETE',
    'timeout' => 3,
  ]]));
}

/** Универсальный запрос к Realtime Database. Возвращает [успех, данные]. */
function fb_request(string $method, string $path, $value = null): array {
  global $DATABASE;
  if ($DATABASE === '') return [false, null];
  $clean = trim($path, '/');
  $segments = array_map('rawurlencode', explode('/', $clean));
  $url = rtrim($DATABASE, '/') . '/palagram/' . implode('/', $segments) . '.json';
  $payload = $value === null ? null : json_encode($value, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
  if (function_exists('curl_init')) {
    $h = curl_init($url);
    $opts = [
      CURLOPT_CUSTOMREQUEST => $method,
      CURLOPT_RETURNTRANSFER => true,
      CURLOPT_TIMEOUT => 8,
      CURLOPT_CONNECTTIMEOUT => 3,
    ];
    if ($payload !== null) {
      $opts[CURLOPT_POSTFIELDS] = $payload;
      $opts[CURLOPT_HTTPHEADER] = ['Content-Type: application/json'];
    }
    curl_setopt_array($h, $opts);
    $raw = curl_exec($h);
    $errno = curl_errno($h);
    $code = (int)curl_getinfo($h, CURLINFO_HTTP_CODE);
    curl_close($h);
    if ($errno || $code < 200 || $code >= 300) return [false, null];
    if ($raw === false || trim((string)$raw) === '') return [true, null];
    $json = json_decode((string)$raw, true);
    return [true, json_last_error() === JSON_ERROR_NONE ? $json : null];
  }
  if (!ini_get('allow_url_fopen')) return [false, null];
  $opts = [
    'method' => $method,
    'header' => "Content-Type: application/json\r\n",
    'timeout' => 8,
    'ignore_errors' => true,
  ];
  if ($payload !== null) $opts['content'] = $payload;
  $raw = @file_get_contents($url, false, stream_context_create(['http' => $opts]));
  $headers = function_exists('http_get_last_response_headers')
    ? (http_get_last_response_headers() ?: [])
    : ($http_response_header ?? []);
  $code = 0;
  if (isset($headers[0]) && preg_match('/\s(\d{3})\s/', $headers[0] . ' ', $match)) {
    $code = (int)$match[1];
  }
  if ($raw === false || $code < 200 || $code >= 300) return [false, null];
  if (trim($raw) === '') return [true, null];
  $json = json_decode($raw, true);
  return [true, json_last_error() === JSON_ERROR_NONE ? $json : null];
}

/**
 * Несколько GET-запросов к RTDB одновременно (curl_multi).
 * Возвращает [путь => [успех, данные]].
 */
function fb_get_many(array $paths): array {
  global $DATABASE;
  $result = [];
  if ($DATABASE === '') {
    foreach ($paths as $p) $result[$p] = [false, null];
    return $result;
  }
  $paths = array_values(array_unique(array_map('strval', $paths)));
  if (!function_exists('curl_multi_init')) {
    foreach ($paths as $p) $result[$p] = fb_request('GET', $p);
    return $result;
  }
  $mh = curl_multi_init();
  $handles = [];
  foreach ($paths as $p) {
    $clean = trim($p, '/');
    $segments = array_map('rawurlencode', explode('/', $clean));
    $url = rtrim($DATABASE, '/') . '/palagram/' . implode('/', $segments) . '.json';
    $h = curl_init($url);
    curl_setopt_array($h, [
      CURLOPT_RETURNTRANSFER => true,
      CURLOPT_TIMEOUT => 8,
      CURLOPT_CONNECTTIMEOUT => 3,
    ]);
    curl_multi_add_handle($mh, $h);
    $handles[$p] = $h;
  }
  do {
    $status = curl_multi_exec($mh, $running);
    if ($running) curl_multi_select($mh, 1.0);
  } while ($running && $status === CURLM_OK);
  foreach ($handles as $p => $h) {
    $raw = curl_multi_getcontent($h);
    $errno = curl_errno($h);
    $code = (int)curl_getinfo($h, CURLINFO_HTTP_CODE);
    curl_multi_remove_handle($mh, $h);
    curl_close($h);
    if ($errno || $code < 200 || $code >= 300) {
      $result[$p] = [false, null];
      continue;
    }
    if ($raw === false || trim((string)$raw) === '') {
      $result[$p] = [true, null];
      continue;
    }
    $json = json_decode((string)$raw, true);
    $result[$p] = [true, json_last_error() === JSON_ERROR_NONE ? $json : null];
  }
  curl_multi_close($mh);
  return $result;
}

/**
 * Атомарный multi-path PATCH к /palagram.json одним запросом.
 * Ключи — пути относительно palagram (без .json), например gift_claims/nick/key.
 */
function fb_update(array $updates): bool {
  global $DATABASE;
  if (!$updates) return true;
  if ($DATABASE === '') return false;
  $payload = json_encode($updates, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
  if ($payload === false) return false;
  $url = rtrim($DATABASE, '/') . '/palagram.json';
  if (function_exists('curl_init')) {
    $h = curl_init($url);
    curl_setopt_array($h, [
      CURLOPT_CUSTOMREQUEST => 'PATCH',
      CURLOPT_POSTFIELDS => $payload,
      CURLOPT_HTTPHEADER => ['Content-Type: application/json'],
      CURLOPT_RETURNTRANSFER => true,
      CURLOPT_TIMEOUT => 8,
      CURLOPT_CONNECTTIMEOUT => 3,
    ]);
    @curl_exec($h);
    $errno = curl_errno($h);
    $code = (int)curl_getinfo($h, CURLINFO_HTTP_CODE);
    curl_close($h);
    return !$errno && $code >= 200 && $code < 300;
  }
  if (!ini_get('allow_url_fopen')) return false;
  $raw = @file_get_contents($url, false, stream_context_create(['http' => [
    'method' => 'PATCH',
    'header' => "Content-Type: application/json\r\n",
    'content' => $payload,
    'timeout' => 8,
    'ignore_errors' => true,
  ]]));
  $headers = function_exists('http_get_last_response_headers')
    ? (http_get_last_response_headers() ?: [])
    : ($http_response_header ?? []);
  $code = 0;
  if (isset($headers[0]) && preg_match('/\s(\d{3})\s/', $headers[0] . ' ', $match)) $code = (int)$match[1];
  return $raw !== false && $code >= 200 && $code < 300;
}

/**
 * Кэш каталога подарков (gifts/*) для покупки без лишнего GET к RTDB.
 * Файл обновляется после покупок с тиражом и сбрасывается из админки
 * (admin_cache_clear) при любом изменении gifts/*. TTL ограничивает
 * устаревание, если сброс не дошёл.
 */
function gift_catalog_cache_get(bool $allowFetch = true): ?array {
  global $DATABASE;
  $cache = rd('cache_gifts', null);
  $fresh = is_array($cache)
    && isset($cache['gifts']) && is_array($cache['gifts'])
    && (time() - (int)($cache['at'] ?? 0)) <= 300;
  if ($fresh || !$allowFetch) return $fresh ? $cache : null;
  if ($DATABASE === '') return null;
  [$ok, $all] = fb_request('GET', 'gifts');
  if (!$ok) return null;
  $cache = ['at' => time(), 'gifts' => is_array($all) ? $all : []];
  wr('cache_gifts', $cache);
  return $cache;
}

function gift_catalog_cache_store(array $cache): void {
  wr('cache_gifts', $cache);
}

function gift_catalog_cache_clear(): void {
  global $DIR;
  @unlink($DIR . '/cache_gifts.php');
}

/** Максимальный уже выданный номер подарка по всем коллекциям. -1 — ошибка чтения. */
function max_collectible_number(string $gid): int {
  [$ok, $claims] = fb_request('GET', 'gift_claims');
  if (!$ok) return -1;
  $max = 0;
  if (is_array($claims)) {
    foreach ($claims as $list) {
      if (!is_array($list)) continue;
      foreach ($list as $claim) {
        if (!is_array($claim)) continue;
        if ((string)($claim['id'] ?? '') !== $gid) continue;
        $n = isset($claim['num']) && is_numeric($claim['num']) ? max(0, (int)$claim['num']) : 0;
        if ($n > $max) $max = $n;
      }
    }
  }
  return $max;
}

/**
 * Следующий номер по уже прочитанному счётчику gift_numbers/<gid>.
 * Если счётчик есть и больше нуля — доверяем ему (без скана всех заявок);
 * полный скан gift_claims нужен только для старых подарков без счётчика.
 */
function next_collectible_from_counter(string $gid, $cur): int {
  if ($cur !== null && $cur !== '' && !is_numeric($cur)) return 0;
  $stored = ($cur === null || $cur === '') ? 0 : max(0, (int)$cur);
  if ($stored > 0) return $stored + 1;
  $max = max_collectible_number($gid);
  if ($max < 0) return 0;
  return $max + 1;
}

/**
 * Следующий глобальный номер коллекционного подарка (№1, №2, №3, ...).
 * Нумерация общая для всех игроков и не сбрасывается: номер выдаётся
 * один раз при улучшении и навсегда остаётся за этой копией.
 * Вызывать под lock(). При ошибке возвращает 0 — улучшение прерывается.
 */
function next_collectible_number(string $gid): int {
  $path = 'gift_numbers/' . $gid;
  [$ok, $cur] = fb_request('GET', $path);
  if (!$ok) return 0;
  $next = next_collectible_from_counter($gid, $cur);
  if ($next <= 0) return 0;
  [$putOk, ] = fb_request('PUT', $path, $next);
  return $putOk ? $next : 0;
}

/** Каталог лотов: номера и юзернеймы с ценой в граммах. */
function lots(): array {
  $l = rd('lots', []);
  if (!is_array($l)) $l = [];
  if (!isset($l['numbers']) || !is_array($l['numbers'])) $l['numbers'] = [];
  if (!isset($l['nicks']) || !is_array($l['nicks'])) $l['nicks'] = [];
  return $l;
}
function save_lots(array $l): void { wr('lots', $l); }
function lot_kind(string $kind): string { return $kind === 'nick' ? 'nicks' : 'numbers'; }
function lot_value(array $lot, string $kind): string {
  return $kind === 'nick' ? (string)($lot['nick'] ?? '') : (string)($lot['num'] ?? '');
}
function lot_public(array $lot, string $kind): array {
  return [
    'kind' => $kind === 'nick' ? 'nick' : 'num',
    'value' => lot_value($lot, $kind),
    'price' => (int)($lot['price'] ?? 0),
    'owner' => (string)($lot['owner'] ?? ''),
    'owner_id' => (string)($lot['owner_id'] ?? ''),
    'created' => (int)($lot['created'] ?? 0),
  ];
}
function lots_public(): array {
  $l = lots();
  $numbers = [];
  foreach ($l['numbers'] as $lot) {
    if (is_array($lot)) $numbers[] = lot_public($lot, 'num');
  }
  $nicks = [];
  foreach ($l['nicks'] as $lot) {
    if (is_array($lot)) $nicks[] = lot_public($lot, 'nick');
  }
  usort($numbers, fn($a, $b) => strcmp($a['value'], $b['value']));
  usort($nicks, fn($a, $b) => strcmp($a['value'], $b['value']));
  return ['numbers' => $numbers, 'nicks' => $nicks];
}
/** Каталог динамических верификаций: значок создаётся в админке и живёт в Firebase. */
function verifications(): array {
  $v = rd('verifications', []);
  return is_array($v) ? $v : [];
}
function save_verifications(array $v): void { wr('verifications', $v); }
function verif_public(array $v, string $id = ''): array {
  return [
    'id' => $id !== '' ? $id : (string)($v['id'] ?? ''),
    'name' => (string)($v['name'] ?? ''),
    'icon' => (string)($v['icon'] ?? ''),
    'color' => (string)($v['color'] ?? ''),
    'image' => (string)($v['image'] ?? ''),
    'live' => !empty($v['live']),
    'ts' => (int)($v['ts'] ?? 0),
  ];
}
function verifications_public(): array {
  $out = [];
  foreach (verifications() as $id => $v) {
    if (is_array($v)) $out[] = verif_public($v, (string)$id);
  }
  usort($out, fn($a, $b) => ((int)$b['ts']) <=> ((int)$a['ts']));
  return $out;
}
/** Зеркало каталога значков для приложения (sync каждые 4 секунды). */
function fb_sync_verifications(): void {
  global $DATABASE;
  if ($DATABASE === '') return;
  $catalog = verifications();
  $payload = json_encode(empty($catalog) ? new stdClass() : $catalog, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
  $url = $DATABASE . '/palagram/verifications.json';
  if (function_exists('curl_init')) {
    $h = curl_init($url);
    curl_setopt_array($h, [
      CURLOPT_CUSTOMREQUEST => 'PUT',
      CURLOPT_POSTFIELDS => $payload,
      CURLOPT_HTTPHEADER => ['Content-Type: application/json'],
      CURLOPT_RETURNTRANSFER => true,
      CURLOPT_TIMEOUT => 3,
      CURLOPT_CONNECTTIMEOUT => 2,
    ]);
    @curl_exec($h);
    @curl_close($h);
    return;
  }
  @file_get_contents($url, false, stream_context_create(['http' => [
    'method' => 'PUT',
    'header' => "Content-Type: application/json\r\n",
    'content' => $payload,
    'timeout' => 3,
  ]]));
}
function account_id(array $acc): string {
  $pid = (string)($acc['pid'] ?? '');
  if ($pid !== '' && preg_match('/^\d{1,12}$/', $pid)) return str_pad($pid, 9, '0', STR_PAD_LEFT);
  return pid_for((string)($acc['nick'] ?? ''));
}
/** Дополнительные юзернеймы аккаунта (кроме основного ника). */
function acc_extra_nicks(array $acc): array {
  $main = trim((string)($acc['nick'] ?? ''));
  $list = $acc['nicks'] ?? [];
  if (!is_array($list)) return [];
  $out = [];
  foreach ($list as $raw) {
    if (!is_string($raw)) continue;
    $nick = ltrim(trim($raw), '@');
    if ($nick === '' || !preg_match('/^[A-Za-z0-9_]{1,32}$/', $nick)) continue;
    if ($main !== '' && strcasecmp($main, $nick) === 0) continue;
    $dup = false;
    foreach ($out as $existing) {
      if (strcasecmp($existing, $nick) === 0) { $dup = true; break; }
    }
    if (!$dup) $out[] = $nick;
    if (count($out) >= 20) break;
  }
  return $out;
}
/** Основной ник + все дополнительные юзернеймы. */
function acc_all_nicks(array $acc): array {
  $out = [];
  $main = trim((string)($acc['nick'] ?? ''));
  if ($main !== '') $out[] = $main;
  foreach (acc_extra_nicks($acc) as $nick) $out[] = $nick;
  return $out;
}
function acc_has_nick(array $acc, string $nick): bool {
  $nick = ltrim(trim($nick), '@');
  if ($nick === '') return false;
  foreach (acc_all_nicks($acc) as $item) {
    if (strcasecmp($item, $nick) === 0) return true;
  }
  return false;
}
function acc_nick_taken(array $all, string $nick, string $exceptNum = ''): bool {
  foreach ($all as $num => $acc) {
    if ($exceptNum !== '' && (string)$num === $exceptNum) continue;
    if (is_array($acc) && acc_has_nick($acc, $nick)) return true;
  }
  return false;
}
/** Добавить дополнительный юз на аккаунт, сохранив основной ник. */
function acc_add_nick(array $acc, string $nick): array {
  $nick = ltrim(trim($nick), '@');
  $extra = acc_extra_nicks($acc);
  if ($nick !== '' && !acc_has_nick($acc, $nick)) $extra[] = $nick;
  if ($extra) $acc['nicks'] = array_values($extra);
  else unset($acc['nicks']);
  return $acc;
}
/** Сменить основной ник; если он был доп. юзернеймом — убрать из списка. */
function acc_set_primary_nick(array $acc, string $nick): array {
  $nick = ltrim(trim($nick), '@');
  $extra = [];
  foreach (acc_extra_nicks($acc) as $item) {
    if (strcasecmp($item, $nick) !== 0) $extra[] = $item;
  }
  $acc['nick'] = $nick;
  if ($extra) $acc['nicks'] = array_values($extra);
  else unset($acc['nicks']);
  return $acc;
}
function add_grams(array $acc, int $delta): int {
  $bal = max(0, (int)($acc['bal'] ?? 0) + $delta);
  return $bal;
}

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
  $nick = ltrim(trim($nick), '@');
  if ($nick === '') return null;
  foreach (accounts() as $acc) {
    if (is_array($acc) && acc_has_nick($acc, $nick)) return $acc;
  }
  return null;
}
function acc_find(string $value): ?array {
  $value = trim($value);
  if ($value === '') return null;
  $digits = preg_replace('/\D+/', '', $value);
  if ($digits !== '' && strlen($digits) <= 15) {
    $a = acc_by_num($digits);
    if ($a) return $a;
  }
  return acc_by_nick(ltrim($value, '@'));
}
/** Закрепляет публичный ID за старыми аккаунтами: ник можно менять, ID остаётся. */
function migrate_account_pids(): void {
  if (rd('pids_v1', null) !== null) return;
  $h = lock();
  $all = accounts();
  $changed = false;
  foreach ($all as $num => $acc) {
    if ((string)($acc['pid'] ?? '') === '') {
      $acc['pid'] = pid_for((string)($acc['nick'] ?? ''));
      $all[$num] = $acc;
      $changed = true;
    }
  }
  if ($changed) save_accounts($all);
  wr('pids_v1', ['done' => now()]);
  unlock($h);
}

/** Публичный ID Palagram — тот же, что показывает приложение. */
function pid_for(string $nick): string {
  $h = 5381;
  $s = $nick . ':id';
  $len = strlen($s);
  for ($i = 0; $i < $len; $i++) {
    $h = (($h * 33) & 0xFFFFFFFF) ^ ord($s[$i]);
  }
  return str_pad((string)($h % 1000000000), 9, '0', STR_PAD_LEFT);
}
function acc_by_pid(string $pid): ?array {
  $pid = preg_replace('/\D+/', '', $pid);
  if ($pid === '') return null;
  $pid = str_pad($pid, 9, '0', STR_PAD_LEFT);
  foreach (accounts() as $acc) {
    if (account_id($acc) === $pid || pid_for((string)($acc['nick'] ?? '')) === $pid) return $acc;
  }
  return null;
}
/** Основной ник аккаунта в нижнем регистре — ключ подарков и чатов. */
function acc_primary_nick(array $acc): string {
  return strtolower(trim((string)($acc['nick'] ?? '')));
}
/** Поиск по Telegram ID, номеру, Palagram ID или нику. */
function acc_by_any(string $value): ?array {
  $value = trim($value);
  if ($value === '') return null;
  $byChat = acc_by_chat($value);
  if ($byChat) return $byChat;
  $digits = preg_replace('/\D+/', '', $value);
  if ($digits !== '') {
    $byNum = acc_by_num($digits);
    if ($byNum) return $byNum;
    $byChat = acc_by_chat($digits);
    if ($byChat) return $byChat;
    $byPid = acc_by_pid($digits);
    if ($byPid) return $byPid;
  }
  return acc_by_nick(ltrim($value, '@'));
}
/** Цель админ-действия: постоянный Palagram ID приоритетнее номера/ника/чата. */
function acc_by_admin_target(array $in): ?array {
  $pid = trim((string)($in['pid'] ?? ''));
  if ($pid !== '') {
    $acc = acc_by_pid($pid);
    if ($acc) return $acc;
  }
  return acc_by_any((string)($in['id'] ?? ($in['num'] ?? ($in['q'] ?? ''))));
}
/**
 * Привязывает существующий аккаунт к Telegram-чату.
 * Нужен для номеров, которые выдал админ: /start с payload или /link.
 */
function link_account(string $chat, string $value, array $from = []): array {
  $value = trim($value);
  if ($value === '') return ['err' => 'empty'];
  $acc = acc_by_any($value);
  if (!$acc) return ['err' => 'not_found'];
  if (!empty($acc['deleted'])) return ['err' => 'deleted', 'account' => $acc];
  if (!empty($acc['blocked'])) return ['err' => 'blocked', 'account' => $acc];
  $num = (string)($acc['num'] ?? '');
  if ($num === '') return ['err' => 'not_found'];
  $current = acc_by_chat($chat);
  if ($current && (string)($current['num'] ?? '') !== $num) {
    return ['err' => 'chat_busy', 'account' => $acc];
  }
  $owner = (string)($acc['chat'] ?? '0');
  if ($owner !== '' && $owner !== '0' && $owner !== $chat) {
    return ['err' => 'linked_other', 'account' => $acc];
  }
  if ($owner !== '' && $owner === $chat) return ['ok' => true, 'account' => $acc, 'already' => true];
  $h = lock();
  $all = accounts();
  if (!isset($all[$num])) { unlock($h); return ['err' => 'not_found']; }
  $all[$num]['chat'] = $chat;
  if (!empty($from['username'])) {
    $all[$num]['username'] = ltrim((string)$from['username'], '@');
  }
  $all[$num]['seen'] = now();
  save_accounts($all);
  $codes = rd('codes', []);
  if (is_array($codes)) { unset($codes[$num]); wr('codes', $codes); }
  $updated = $all[$num];
  unlock($h);
  fb_sync_account($updated);
  ev('link', $num, 'Telegram привязан');
  return ['ok' => true, 'account' => $updated];
}

function country_id_by_num(string $num): string {
  foreach (countries() as $id => $c) {
    $cc = (string)$c['cc'];
    if (strlen($num) === strlen($cc) + (int)$c['len'] && str_starts_with($num, $cc)) return (string)$id;
  }
  return '';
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
function valid_nick(string $nick, string $current = ''): bool {
  // Существующий короткий ник (например root) можно сохранять без смены.
  if ($current !== '' && strcasecmp($nick, $current) === 0) {
    return (bool)preg_match('/^[A-Za-z0-9_]{1,32}$/', $nick);
  }
  return (bool)preg_match('/^[A-Za-z0-9_]{5,32}$/', $nick);
}
/** Админ может выдавать любые корректные ники (включая короче 5 символов). */
function valid_admin_nick(string $nick): bool {
  return (bool)preg_match('/^[A-Za-z0-9_]{1,32}$/', $nick);
}
function new_nick(string $num): string {
  $base = 'p' . substr($num, -4);
  $nick = $base;
  $i = 0;
  while (acc_by_nick($nick) !== null) {
    $i++;
    $suffix = (string)$i;
    $nick = substr($base, 0, max(1, 5 - strlen($suffix))) . $suffix;
    if ($i > 90) $nick = 'p' . random_int(1000, 9999);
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
    'pid' => pid_for($nick),
    'name' => mb_substr(trim($name) !== '' ? trim($name) : ('Гость ' . substr($num, -4)), 0, 40),
    'username' => ltrim($username, '@'),
    'created' => now(),
    'seen' => now(),
    'premium' => false,
    'rank' => 0,
    'verified' => false,
    'blocked' => false,
    'note' => '',
    'price' => 0,
    'bal' => start_bonus(),
    'fb' => bin2hex(random_bytes(24)),
    'fbe' => 'p' . $num . '.' . now() . '@palagram.app',
  ];
  $all[$num] = $acc;
  save_accounts($all);
  unlock($h);
  ev('register', $num, '@' . $nick . ($c ? ' · +' . $c['cc'] : ''));
  fb_sync_account($acc);
  return $acc;
}

/** Создание аккаунта админом: можно задать номер, ник и цену. */
function create_account_ex(string $chat, string $name, string $username, string $countryId = '', string $num = '', string $nick = '', int $price = 0, ?int $balance = null): array {
  $h = lock();
  $all = accounts();
  $chat = trim($chat);
  if ($chat !== '') {
    foreach ($all as $acc) {
      if ((string)($acc['chat'] ?? '') === $chat) { unlock($h); return ['err' => 'exists', 'account' => $acc]; }
    }
  }
  $num = (string)preg_replace('/\D+/', '', $num);
  if ($num === '') {
    $num = new_num($countryId);
    if ($num === null) { unlock($h); return ['err' => 'no_numbers']; }
  } else {
    if (!preg_match('/^\d{1,15}$/', $num) || $num === str_repeat('0', strlen($num))) { unlock($h); return ['err' => 'num']; }
    if (isset($all[$num])) { unlock($h); return ['err' => 'num_busy']; }
  }
  $nick = ltrim(trim($nick), '@');
  if ($nick === '') {
    $nick = new_nick($num);
  } else {
    if (!valid_admin_nick($nick)) { unlock($h); return ['err' => 'nick']; }
    if (acc_by_nick($nick)) { unlock($h); return ['err' => 'nick_busy']; }
  }
  $countryId = $countryId !== '' ? $countryId : country_id_by_num($num);
  $c = countries()[$countryId] ?? null;
  $acc = [
    'num' => $num,
    'cc' => $c ? (string)$c['cc'] : '',
    'country' => $c ? $countryId : '',
    'chat' => $chat !== '' ? $chat : '0',
    'nick' => $nick,
    'pid' => pid_for($nick),
    'name' => mb_substr(trim($name) !== '' ? trim($name) : ('Гость ' . substr($num, -4)), 0, 40),
    'username' => ltrim($username, '@'),
    'created' => now(),
    'seen' => now(),
    'premium' => false,
    'rank' => 0,
    'verified' => false,
    'blocked' => false,
    'note' => '',
    'price' => max(0, $price),
    'bal' => $balance === null ? start_bonus() : max(0, $balance),
    'fb' => bin2hex(random_bytes(24)),
    'fbe' => 'p' . $num . '.' . now() . '@palagram.app',
  ];
  $all[$num] = $acc;
  save_accounts($all);
  unlock($h);
  ev('admin_register', $num, '@' . $nick . ' · ID ' . account_id($acc));
  fb_sync_account($acc);
  return ['ok' => true, 'account' => $acc];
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
  if (empty($acc['fbe'])) {
    $acc['fbe'] = 'p' . $num . '.' . now() . '@palagram.app';
  }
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
  fb_sync_account($acc);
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
    [['text' => '🛒 Магазин', 'callback_data' => 'shop'], ['text' => '💰 Баланс', 'callback_data' => 'balance']],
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
  $rows[] = [['text' => '🔗 У меня уже есть номер', 'callback_data' => 'link']];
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
  $nicks = acc_all_nicks($acc);
  $nicksLine = count($nicks) > 1
    ? 'Юзернеймы: ' . implode(', ', array_map(static fn(string $n): string => '@' . $n, $nicks)) . "\n"
    : '';
  return "👤 Ваш аккаунт Palagram\n\n"
    . 'Номер: ' . fmt_num((string)$acc['num']) . "\n"
    . 'Ник: @' . $acc['nick'] . "\n"
    . $nicksLine
    . 'ID: ' . account_id($acc) . "\n"
    . 'Имя: ' . $acc['name'] . "\n"
    . 'Баланс: ' . fmt_grams((int)($acc['bal'] ?? 0)) . "\n"
    . 'Статус: ' . $status . $prem . "\n\n"
    . 'Код входа приходит в этот чат. Команда /code — новый код.';
}

function shop_text(array $acc): string {
  $l = lots();
  $lines = ["🛒 Магазин Palagram\nБаланс: " . fmt_grams((int)($acc['bal'] ?? 0)) . "\n"];
  $nums = [];
  foreach ($l['numbers'] as $lot) {
    if ((string)($lot['owner'] ?? '') === '') $nums[] = $lot;
  }
  $nicks = [];
  foreach ($l['nicks'] as $lot) {
    if ((string)($lot['owner'] ?? '') === '') $nicks[] = $lot;
  }
  usort($nums, fn($a, $b) => (int)($a['price'] ?? 0) <=> (int)($b['price'] ?? 0));
  usort($nicks, fn($a, $b) => (int)($a['price'] ?? 0) <=> (int)($b['price'] ?? 0));
  if (!$nums && !$nicks) {
    $lines[] = 'Пока пусто. Администратор ещё не выложил номера и юзернеймы.';
  }
  if ($nums) {
    $lines[] = "📱 Номера:";
    foreach (array_slice($nums, 0, 15) as $lot) {
      $lines[] = '• ' . fmt_num((string)$lot['num']) . ' — ' . fmt_grams((int)($lot['price'] ?? 0));
    }
  }
  if ($nicks) {
    $lines[] = "\n@ Юзернеймы:";
    foreach (array_slice($nicks, 0, 15) as $lot) {
      $lines[] = '• @' . $lot['nick'] . ' — ' . fmt_grams((int)($lot['price'] ?? 0));
    }
  }
  if ($nums || $nicks) {
    $lines[] = "\nКупить: /buy_num номер или /buy_nick ник";
  }
  return implode("\n", $lines);
}

function nick_lot_guard(string $chat, string $nick): bool {
  $l = lots();
  $key = strtolower(trim($nick));
  if (!isset($l['nicks'][$key])) return false;
  $lot = $l['nicks'][$key];
  if ((string)($lot['owner'] ?? '') !== '') return false;
  bot_send($chat, '🔒 @' . $nick . ' продаётся в магазине за ' . fmt_grams((int)($lot['price'] ?? 0)) . ".\nКупить: /buy_nick " . $nick);
  return true;
}

function bot_buy_number(string $chat, string $value): void {
  $acc = acc_by_chat($chat);
  if (!$acc) { bot_send($chat, 'Сначала отправьте /start.'); return; }
  if (!empty($acc['deleted'])) { bot_send($chat, '🗑 Аккаунт удалён.'); return; }
  $value = (string)preg_replace('/\D+/', '', $value);
  $l = lots();
  $lot = $l['numbers'][$value] ?? null;
  if (!is_array($lot) || (string)($lot['owner'] ?? '') !== '') {
    bot_send($chat, 'Такого номера нет в продаже. Список: /shop');
    return;
  }
  $price = max(0, (int)($lot['price'] ?? 0));
  if ((int)($acc['bal'] ?? 0) < $price) {
    bot_send($chat, 'Недостаточно грамм. Нужно ' . fmt_grams($price) . ', у вас ' . fmt_grams((int)($acc['bal'] ?? 0)) . '.');
    return;
  }
  $old = (string)$acc['num'];
  $h = lock();
  $all = accounts();
  if (!isset($all[$old])) { unlock($h); bot_send($chat, 'Аккаунт не найден.'); return; }
  if ($old !== $value && isset($all[$value])) { unlock($h); bot_send($chat, 'Номер уже занят.'); return; }
  $c = num_country($value);
  $a = $all[$old];
  unset($all[$old]);
  $a['num'] = $value;
  $a['cc'] = $c ? (string)$c['cc'] : '';
  $a['country'] = $c ? (string)$c['id'] : '';
  $a['bal'] = max(0, (int)($a['bal'] ?? 0) - $price);
  $all[$value] = $a;
  save_accounts($all);
  $codes = rd('codes', []);
  if (is_array($codes)) { unset($codes[$old]); wr('codes', $codes); }
  unlock($h);
  $l['numbers'][$value]['owner'] = (string)$a['nick'];
  $l['numbers'][$value]['owner_id'] = account_id($a);
  $l['numbers'][$value]['granted'] = now();
  save_lots($l);
  fb_sync_account($a);
  ev('buy_num', $value, '@' . $a['nick'] . ' купил номер за ' . fmt_grams($price));
  bot_send($chat, "✅ Номер куплен: " . fmt_num($value) . "\nБаланс: " . fmt_grams((int)$a['bal']), mainKeyboard());
}

function bot_buy_nick(string $chat, string $value): void {
  $acc = acc_by_chat($chat);
  if (!$acc) { bot_send($chat, 'Сначала отправьте /start.'); return; }
  if (!empty($acc['deleted'])) { bot_send($chat, '🗑 Аккаунт удалён.'); return; }
  $value = ltrim(trim($value), '@');
  if (!valid_nick($value)) { bot_send($chat, 'Ник: от 5 до 32 символов, латиница, цифры и «_».'); return; }
  $l = lots();
  $key = strtolower($value);
  $lot = $l['nicks'][$key] ?? null;
  if (!is_array($lot) || (string)($lot['owner'] ?? '') !== '') {
    bot_send($chat, 'Этот юзернейм не продаётся. Список: /shop');
    return;
  }
  $price = max(0, (int)($lot['price'] ?? 0));
  if ((int)($acc['bal'] ?? 0) < $price) {
    bot_send($chat, 'Недостаточно грамм. Нужно ' . fmt_grams($price) . ', у вас ' . fmt_grams((int)($acc['bal'] ?? 0)) . '.');
    return;
  }
  $num = (string)$acc['num'];
  $h = lock();
  $all = accounts();
  if (!isset($all[$num])) { unlock($h); bot_send($chat, 'Аккаунт не найден.'); return; }
  if (acc_has_nick($all[$num], $value)) {
    unlock($h);
    bot_send($chat, 'Этот юзернейм уже есть на вашем аккаунте.');
    return;
  }
  if (acc_nick_taken($all, $value, $num)) {
    unlock($h);
    bot_send($chat, 'Этот ник уже занят.');
    return;
  }
  if (count(acc_extra_nicks($all[$num])) >= 20) {
    unlock($h);
    bot_send($chat, 'На аккаунте уже слишком много юзернеймов.');
    return;
  }
  $oldNick = (string)($all[$num]['nick'] ?? '');
  $all[$num] = acc_add_nick($all[$num], $value);
  $all[$num]['bal'] = max(0, (int)($all[$num]['bal'] ?? 0) - $price);
  save_accounts($all);
  $a = $all[$num];
  unlock($h);
  $l['nicks'][$key]['owner'] = (string)($a['nick'] ?? '');
  $l['nicks'][$key]['owner_id'] = account_id($a);
  $l['nicks'][$key]['granted'] = now();
  save_lots($l);
  fb_sync_account($a);
  ev('buy_nick', $num, '@' . $value . ' → @' . $oldNick . ' за ' . fmt_grams($price));
  bot_send($chat, "✅ Юзернейм добавлен: @{$value}\nОсновной ник: @{$oldNick}\nБаланс: " . fmt_grams((int)$a['bal']), mainKeyboard());
}

function bot_send(string $chat, string $text, ?array $kb = null): void {
  $p = ['chat_id' => $chat, 'text' => $text];
  if ($kb !== null) $p['reply_markup'] = json_encode($kb, JSON_UNESCAPED_UNICODE);
  tg('sendMessage', $p);
}

function handle_start(string $chat, array $from, string $payload = ''): void {
  $acc = acc_by_chat($chat);
  if ($acc && !empty($acc['blocked'])) {
    bot_send($chat, "🚫 Ваш аккаунт заблокирован.\nНомер: " . fmt_num((string)$acc['num']));
    return;
  }
  if ($acc && !empty($acc['deleted'])) {
    bot_send($chat, "🗑 Этот аккаунт удалён. Восстановить его может администратор.");
    return;
  }
  if (!$acc && $payload !== '') {
    $linked = link_account($chat, $payload, $from);
    if (!empty($linked['ok'])) {
      $acc = $linked['account'];
      send_welcome($chat, $acc, "✅ Номер привязан к этому Telegram.\n\n");
      return;
    }
    $reason = (string)($linked['err'] ?? '');
    $messages = [
      'not_found' => 'Номер не найден. Проверьте номер или выберите страну ниже.',
      'linked_other' => 'Этот номер уже привязан к другому Telegram.',
      'chat_busy' => 'Этот Telegram уже привязан к другому номеру.',
      'deleted' => 'Этот аккаунт удалён. Восстановить его может администратор.',
      'blocked' => 'Этот аккаунт заблокирован администратором.',
      'empty' => 'Не указан номер для привязки.',
    ];
    bot_send($chat, $messages[$reason] ?? 'Не удалось привязать номер. Попробуйте ещё раз.');
    ask_country($chat);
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
    if ($mode === 'link') {
      $linked = link_account($chat, $txt, $from);
      if (!empty($linked['ok'])) {
        send_welcome($chat, $linked['account'], "✅ Номер привязан к этому Telegram.\n\n");
        return;
      }
      $reason = (string)($linked['err'] ?? '');
      $messages = [
        'not_found' => 'Номер не найден. Проверьте номер и отправьте его ещё раз.',
        'linked_other' => 'Этот номер уже привязан к другому Telegram.',
        'chat_busy' => 'Этот Telegram уже привязан к другому номеру.',
        'deleted' => 'Этот аккаунт удалён. Восстановить его может администратор.',
        'blocked' => 'Этот аккаунт заблокирован администратором.',
      ];
      bot_send($chat, $messages[$reason] ?? 'Не удалось привязать номер. Попробуйте ещё раз.');
      return;
    }
    if ($mode === 'nick') {
      $nick = ltrim($txt, '@');
      $acc = acc_by_chat($chat);
      if (!$acc) { bot_send($chat, 'Сначала отправьте /start.'); return; }
      if (!valid_nick($nick, (string)($acc['nick'] ?? ''))) { bot_send($chat, 'Ник: от 5 до 32 символов, только латиница, цифры и «_».'); return; }
      $other = acc_by_nick($nick);
      if ($other && (string)$other['num'] !== (string)$acc['num']) { bot_send($chat, 'Этот ник уже занят.'); return; }
      if (nick_lot_guard($chat, $nick)) return;
      $oldNick = (string)($acc['nick'] ?? '');
      $h = lock();
      $all = accounts();
      $all[(string)$acc['num']] = acc_set_primary_nick($all[(string)$acc['num']], $nick);
      save_accounts($all);
      $updated = $all[(string)$acc['num']];
      unlock($h);
      fb_sync_account($updated);
      if ($oldNick !== '' && strcasecmp($oldNick, $nick) !== 0) {
        fb_delete_user($oldNick);
        fb_purge_chats($oldNick);
      }
      ev('nick', (string)$acc['num'], '@' . $nick);
      bot_send($chat, "✅ Ник изменён: @{$nick}", mainKeyboard());
      return;
    }
  }

  $lower = function_exists('mb_strtolower') ? mb_strtolower($txt) : strtolower($txt);
  $linked = acc_by_chat($chat);
  if ($linked && !empty($linked['deleted']) && !preg_match('/^\/start(?:@\w+)?/u', $lower)) {
    bot_send($chat, '🗑 Этот аккаунт удалён. Восстановить его может администратор.');
    return;
  }
  if (preg_match('/^\/start(?:@\w+)?(?:\s+(\S+))?/u', $lower, $mStart)) {
    handle_start($chat, $from, isset($mStart[1]) ? trim((string)$mStart[1]) : '');
    return;
  }
  if (preg_match('/^\/(?:link|привязать)(?:@\w+)?(?:\s+(\S+))?/u', $lower, $mLink)) {
    $value = isset($mLink[1]) ? trim((string)$mLink[1]) : '';
    if ($value === '') {
      $state = rd('state', []);
      if (!is_array($state)) $state = [];
      $state[$chat] = 'link';
      wr('state', $state);
      bot_send($chat, 'Отправьте номер, который вам выдал администратор, одним сообщением. Например: 33683023656');
      return;
    }
    $linked = link_account($chat, $value, $from);
    if (!empty($linked['ok'])) {
      send_welcome($chat, $linked['account'], "✅ Номер привязан к этому Telegram.\n\n");
      return;
    }
    $reason = (string)($linked['err'] ?? '');
    $messages = [
      'not_found' => 'Номер не найден. Проверьте номер.',
      'linked_other' => 'Этот номер уже привязан к другому Telegram.',
      'chat_busy' => 'Этот Telegram уже привязан к другому номеру.',
      'deleted' => 'Этот аккаунт удалён. Восстановить его может администратор.',
      'blocked' => 'Этот аккаунт заблокирован администратором.',
    ];
    bot_send($chat, $messages[$reason] ?? 'Не удалось привязать номер.');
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
    if (!valid_nick($nick, (string)($acc['nick'] ?? ''))) { bot_send($chat, 'Ник: от 5 до 32 символов, только латиница, цифры и «_».'); return; }
    $other = acc_by_nick($nick);
    if ($other && (string)$other['num'] !== (string)$acc['num']) { bot_send($chat, 'Этот ник уже занят.'); return; }
    if (nick_lot_guard($chat, $nick)) return;
    $oldNick = (string)($acc['nick'] ?? '');
    $h = lock();
    $all = accounts();
    $all[(string)$acc['num']] = acc_set_primary_nick($all[(string)$acc['num']], $nick);
    save_accounts($all);
    $updated = $all[(string)$acc['num']];
    unlock($h);
    fb_sync_account($updated);
    if ($oldNick !== '' && strcasecmp($oldNick, $nick) !== 0) {
      fb_delete_user($oldNick);
      fb_purge_chats($oldNick);
    }
    ev('nick', (string)$acc['num'], '@' . $nick);
    bot_send($chat, "✅ Ник изменён: @{$nick}", mainKeyboard());
    return;
  }
  if (preg_match('/^\/buy_num(?:@\w+)?\s+(\d{3,15})/u', $txt, $mBuyNum)) {
    bot_buy_number($chat, $mBuyNum[1]);
    return;
  }
  if (preg_match('/^\/buy_nick(?:@\w+)?\s+@?([A-Za-z0-9_]{5,32})/u', $txt, $mBuyNick)) {
    bot_buy_nick($chat, $mBuyNick[1]);
    return;
  }
  if ($lower === '/shop' || $lower === '🛒 магазин' || $lower === 'магазин') {
    $acc = acc_by_chat($chat);
    if (!$acc) { handle_start($chat, $from); return; }
    bot_send($chat, shop_text($acc), mainKeyboard());
    return;
  }
  if ($lower === '/balance' || $lower === 'баланс' || $lower === '💰 баланс') {
    $acc = acc_by_chat($chat);
    if (!$acc) { handle_start($chat, $from); return; }
    bot_send($chat, '💰 Баланс: ' . fmt_grams((int)($acc['bal'] ?? 0)) . "\nID: " . account_id($acc) . "\nПополнить может администратор по вашему ID.", mainKeyboard());
    return;
  }
  if ($lower === '/id' || $lower === 'мой id' || $lower === '🆔 мой id') {
    $acc = acc_by_chat($chat);
    if (!$acc) { handle_start($chat, $from); return; }
    bot_send($chat, '🆔 Ваш Palagram ID: ' . account_id($acc) . "\nНик: @{$acc['nick']}", mainKeyboard());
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
    bot_send($chat, "🤖 Palagram Bot\n\n/start — получить номер и код\n/code — новый код входа\n/me — мой аккаунт и баланс\n/id — мой Palagram ID\n/nick ник — сменить ник\n/name имя — сменить имя\n/shop — номера и юзернеймы\n/buy_num номер — купить номер\n/buy_nick ник — купить юзернейм\n/balance — баланс\n/link номер — привязать существующий номер\n/stop — отвязать Telegram\n\nЦена указана в граммах. Пополнить баланс может администратор по ID.", mainKeyboard());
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
        . "\nВаш ник: @{$acc['nick']}\n"
        . (start_bonus() > 0 ? 'Стартовый бонус: ' . fmt_grams(start_bonus()) . "\n" : '') . "\n";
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
  if ($data === 'link') {
    $state = rd('state', []);
    if (!is_array($state)) $state = [];
    $state[$chat] = 'link';
    wr('state', $state);
    bot_send($chat, 'Отправьте номер, который вам выдал администратор, одним сообщением. Например: 33683023656');
    answer_cb($id);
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
  if ($data === 'shop') {
    $acc = acc_by_chat($chat);
    if ($acc) bot_send($chat, shop_text($acc), mainKeyboard());
    else handle_start($chat, is_array($cb['from'] ?? null) ? $cb['from'] : []);
    answer_cb($id);
    return;
  }
  if ($data === 'balance') {
    $acc = acc_by_chat($chat);
    if ($acc) bot_send($chat, '💰 Баланс: ' . fmt_grams((int)($acc['bal'] ?? 0)) . "\nID: " . account_id($acc), mainKeyboard());
    else handle_start($chat, is_array($cb['from'] ?? null) ? $cb['from'] : []);
    answer_cb($id);
    return;
  }
  if ($data === 'help') {
    bot_send($chat, "🤖 Palagram Bot\n\n/start — номер и код\n/code — новый код\n/me — мой аккаунт\n/id — Palagram ID\n/nick ник — сменить ник\n/shop — магазин\n/balance — баланс\n/link номер — привязать номер\n/stop — отвязать Telegram", mainKeyboard());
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
function admin_token(string $name, bool $owner): string {
  global $ADMIN_TTL;
  $p = b64url((string)json_encode([
    'exp' => now() + $ADMIN_TTL,
    'r' => bin2hex(random_bytes(8)),
    'n' => $name,
    'o' => $owner ? 1 : 0,
  ]));
  $s = b64url(hash_hmac('sha256', $p, secret(), true));
  return $p . '.' . $s;
}
function admin_claims(): ?array {
  global $in;
  $t = (string)($in['token'] ?? ($_SERVER['HTTP_X_ADMIN_TOKEN'] ?? ''));
  $parts = explode('.', $t);
  if (count($parts) !== 2) return null;
  [$p, $s] = $parts;
  $want = b64url(hash_hmac('sha256', $p, secret(), true));
  if (!hash_equals($want, $s)) return null;
  $j = json_decode((string)base64_decode(strtr($p, '-_', '+/')), true);
  if (!is_array($j) || (int)($j['exp'] ?? 0) <= now()) return null;
  return $j;
}
function admin_ok(): bool { return admin_claims() !== null; }
function admin_owner(): bool {
  $j = admin_claims();
  return is_array($j) && (int)($j['o'] ?? 0) === 1;
}
function admin_current_name(): string {
  $j = admin_claims();
  return is_array($j) ? (string)($j['n'] ?? '') : '';
}

/** Сессия профиля: позволяет менять ник и имя без повторного кода. */
function profile_token(string $num): string {
  $p = b64url((string)json_encode([
    'n' => $num,
    'exp' => now() + 60 * 60 * 24 * 30,
  ]));
  $s = b64url(hash_hmac('sha256', 'profile|' . $p, secret(), true));
  return $p . '.' . $s;
}
function profile_account(?string $token): ?array {
  $parts = explode('.', (string)$token);
  if (count($parts) !== 2) return null;
  [$p, $s] = $parts;
  $want = b64url(hash_hmac('sha256', 'profile|' . $p, secret(), true));
  if (!hash_equals($want, $s)) return null;
  $j = json_decode((string)base64_decode(strtr($p, '-_', '+/')), true);
  if (!is_array($j) || (int)($j['exp'] ?? 0) <= now()) return null;
  return acc_by_num((string)($j['n'] ?? ''));
}
/** Удаляет старое зеркало пользователя из Firebase после смены ника. */
function fb_delete_user(string $nick): void {
  global $DATABASE;
  if ($DATABASE === '' || $nick === '') return;
  fb_delete_url($DATABASE . '/palagram/users/' . rawurlencode($nick) . '.json');
}
/** Удаляет переписки старого ника, чтобы они не вернулись после синхронизации. */
function fb_purge_chats(string $nick): void {
  global $DATABASE;
  if ($DATABASE === '' || $nick === '' || !function_exists('curl_init')) return;
  $url = $DATABASE . '/palagram/messages.json?shallow=true';
  $h = curl_init($url);
  curl_setopt_array($h, [
    CURLOPT_RETURNTRANSFER => true,
    CURLOPT_TIMEOUT => 5,
    CURLOPT_CONNECTTIMEOUT => 3,
  ]);
  $raw = (string)@curl_exec($h);
  @curl_close($h);
  $list = json_decode($raw, true);
  if (!is_array($list)) return;
  foreach (array_keys($list) as $chatId) {
    $chat = @hex2bin((string)$chatId);
    if (!is_string($chat) || $chat === '') continue;
    $parts = explode('|', $chat);
    if (!in_array($nick, $parts, true)) continue;
    fb_delete_url($DATABASE . '/palagram/messages/' . rawurlencode((string)$chatId) . '.json');
  }
}
function fb_delete_url(string $url): void {
  if (function_exists('curl_init')) {
    $h = curl_init($url);
    curl_setopt_array($h, [
      CURLOPT_CUSTOMREQUEST => 'DELETE',
      CURLOPT_RETURNTRANSFER => true,
      CURLOPT_TIMEOUT => 4,
      CURLOPT_CONNECTTIMEOUT => 2,
    ]);
    @curl_exec($h);
    @curl_close($h);
    return;
  }
  @file_get_contents($url, false, stream_context_create(['http' => [
    'method' => 'DELETE',
    'timeout' => 4,
  ]]));
}
function require_admin(): void {
  if (!admin_ok()) out(['ok' => false, 'err' => 'auth'], 401);
}
function require_owner(): void {
  if (!admin_owner()) out(['ok' => false, 'err' => 'forbidden'], 403);
}
function admin_public(array $a): array {
  return [
    'name' => (string)($a['name'] ?? ''),
    'created' => (int)($a['created'] ?? 0),
    'seen' => (int)($a['seen'] ?? 0),
    'owner' => false,
  ];
}
function public_acc(array $a): array {
  $nick = (string)($a['nick'] ?? '');
  return [
    'num' => (string)($a['num'] ?? ''),
    'pid' => account_id($a),
    'nick' => $nick,
    'nicks' => acc_extra_nicks($a),
    'banner' => (string)($a['banner'] ?? ''),
    'banner_type' => (string)($a['banner_type'] ?? ''),
    'name' => (string)($a['name'] ?? ''),
    'username' => (string)($a['username'] ?? ''),
    'country' => (string)($a['country'] ?? ''),
    'price' => (int)($a['price'] ?? 0),
    'bal' => (int)($a['bal'] ?? 0),
    'created' => (int)($a['created'] ?? 0),
    'seen' => (int)($a['seen'] ?? 0),
    'premium' => (bool)($a['premium'] ?? false),
    'rank' => (int)($a['rank'] ?? 0),
    'verified' => (bool)($a['verified'] ?? false),
    'deleted' => !empty($a['deleted']),
    'vf' => array_values(array_filter(is_array($a['vf'] ?? null) ? $a['vf'] : [], 'is_string')),
    'blocked' => (bool)($a['blocked'] ?? false),
    'note' => (string)($a['note'] ?? ''),
    'linked' => (string)($a['chat'] ?? '0') !== '0',
  ];
}
function admin_acc(array $a): array {
  $p = public_acc($a);
  $p['chat'] = (string)($a['chat'] ?? '0');
  return $p;
}

/* ---------------------------- роутинг ---------------------------- */

migrate_account_pids();

$a = (string)($_GET['a'] ?? ($_POST['a'] ?? ''));
if (PHP_SAPI === 'cli' && !empty($argv[1])) $a = (string)$argv[1];
$rawBody = PHP_SAPI === 'cli' ? '' : (string)file_get_contents('php://input');
$in = json_decode($rawBody, true);
if (!is_array($in)) $in = [];
if (!empty($_POST)) $in = array_merge($in, $_POST);

/* Диагностика входа: только action, IP и User-Agent, без номеров и кодов. */
if (in_array($a, ['info', 'req', 'verify'], true)) {
  $reqlog = rd('reqlog', []);
  if (!is_array($reqlog)) $reqlog = [];
  array_unshift($reqlog, [
    't' => now(),
    'a' => $a,
    'ip' => (string)($_SERVER['REMOTE_ADDR'] ?? ''),
    'ua' => substr((string)($_SERVER['HTTP_USER_AGENT'] ?? ''), 0, 120),
  ]);
  wr('reqlog', array_slice($reqlog, 0, 40));
}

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
  $lh = @fopen($GLOBALS['DIR'] . '/poll.lock', 'c');
  if ($lh && !flock($lh, LOCK_EX | LOCK_NB)) {
    fclose($lh);
    out(['ok' => true, 'busy' => true, 'processed' => 0]);
  }
  $r = poll_once(0);
  if ($lh) { flock($lh, LOCK_UN); fclose($lh); }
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

if ($a === 'account') {
  $acc = acc_find((string)($in['nick'] ?? ($in['num'] ?? ($in['id'] ?? ''))));
  if (!$acc) fail('not_found');
  if (!empty($acc['blocked'])) fail('blocked');
  out([
    'ok' => true,
    'account' => [
      'num' => (string)($acc['num'] ?? ''),
      'nick' => (string)($acc['nick'] ?? ''),
      'nicks' => acc_extra_nicks($acc),
      'banner' => (string)($acc['banner'] ?? ''),
      'banner_type' => (string)($acc['banner_type'] ?? ''),
      'pid' => account_id($acc),
      'bal' => (int)($acc['bal'] ?? 0),
      'premium' => (bool)($acc['premium'] ?? false),
      'rank' => (int)($acc['rank'] ?? 0),
      'verified' => (bool)($acc['verified'] ?? false),
      'deleted' => !empty($acc['deleted']),
      'vf' => array_values(array_filter(is_array($acc['vf'] ?? null) ? $acc['vf'] : [], 'is_string')),
      'name' => (string)($acc['name'] ?? ''),
      'premium_price' => (int)$PREMIUM_PRICE,
    ],
    'currency' => $CURRENCY,
  ]);
}

if ($a === 'users') {
  $list = [];
  foreach (accounts() as $acc) {
    if (!empty($acc['deleted']) || !empty($acc['blocked'])) continue;
    $nick = (string)($acc['nick'] ?? '');
    if ($nick === '') continue;
    $list[] = [
      'num' => (string)($acc['num'] ?? ''),
      'nick' => $nick,
      'nicks' => acc_extra_nicks($acc),
      'banner' => (string)($acc['banner'] ?? ''),
      'banner_type' => (string)($acc['banner_type'] ?? ''),
      'name' => (string)($acc['name'] ?? ''),
      'pid' => account_id($acc),
      'rank' => (int)($acc['rank'] ?? 0),
      'premium' => !empty($acc['premium']),
      'verified' => !empty($acc['verified']),
      'seen' => (int)($acc['seen'] ?? 0),
    ];
  }
  usort($list, static fn(array $x, array $y): int => strcmp($x['nick'], $y['nick']));
  out(['ok' => true, 'users' => array_slice($list, 0, 1000)]);
}

if ($a === 'req') {
  if (!configured()) fail('off');
  $value = (string)($in['num'] ?? ($in['nick'] ?? ($in['login'] ?? '')));
  $acc = acc_find($value);
  $bot = botName();
  if (!$acc) fail('not_found', ['bot' => $bot]);
  if (!empty($acc['blocked'])) fail('blocked', ['bot' => $bot]);
  if (!empty($acc['deleted'])) fail('deleted', ['bot' => $bot]);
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
  if (!empty($acc['deleted'])) fail('deleted', ['bot' => botName()]);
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
  fb_sync_account($acc);
  out(['ok' => true, 'account' => public_acc($acc), 'fb' => $fb, 'bot' => botName(), 'session' => profile_token($num)]);
}

if ($a === 'profile') {
  $acc = profile_account((string)($in['session'] ?? ''));
  if (!$acc) fail('auth');
  if (!empty($acc['blocked'])) fail('blocked');
  if (!empty($acc['deleted'])) fail('deleted');
  $num = (string)$acc['num'];
  $oldNick = (string)($acc['nick'] ?? '');
  $h = lock();
  $all = accounts();
  $updated = $all[$num] ?? $acc;
  if (isset($in['nick'])) {
    $nick = ltrim(trim((string)$in['nick']), '@');
    if (!valid_nick($nick, $oldNick)) { unlock($h); fail('nick'); }
    if (acc_nick_taken($all, $nick, $num)) { unlock($h); fail('nick_busy'); }
    if (strcasecmp($nick, $oldNick) !== 0) $updated = acc_set_primary_nick($updated, $nick);
    else $updated = acc_set_primary_nick($updated, $oldNick);
  }
  if (isset($in['name'])) {
    $name = trim((string)$in['name']);
    if (mb_strlen($name) < 1 || mb_strlen($name) > 40) { unlock($h); fail('name'); }
    $updated['name'] = $name;
  }
  $all[$num] = $updated;
  save_accounts($all);
  unlock($h);
  if ($oldNick !== '' && strcasecmp($oldNick, (string)$updated['nick']) !== 0) {
    fb_delete_user($oldNick);
    fb_purge_chats($oldNick);
  }
  fb_sync_account($updated);
  ev('profile', $num, 'обновлён профиль @' . $updated['nick']);
  out(['ok' => true, 'account' => public_acc($updated)]);
}

/** Удаляет локальный файл старого баннера, если он лежит в нашей папке banners. */
function banner_remove_file(string $url): void {
  if ($url === '') return;
  $parts = parse_url($url);
  $path = is_array($parts) && isset($parts['path']) ? (string)$parts['path'] : $url;
  $base = rtrim(str_replace('\\', '/', dirname((string)($_SERVER['SCRIPT_NAME'] ?? '/tgbot.php'))), '/');
  $prefix = $base . '/banners/';
  if (strpos($path, $prefix) !== 0) return;
  $name = basename($path);
  if ($name === '' || strpos($name, '..') !== false || !preg_match('/^[A-Za-z0-9_.-]+$/', $name)) return;
  $file = __DIR__ . '/banners/' . $name;
  if (is_file($file)) @unlink($file);
}

if ($a === 'profile_banner') {
  $acc = profile_account((string)($in['session'] ?? ''));
  if (!$acc) fail('auth');
  if (!empty($acc['blocked'])) fail('blocked');
  if (!empty($acc['deleted'])) fail('deleted');
  $num = (string)$acc['num'];
  $h = lock();
  $all = accounts();
  $updated = $all[$num] ?? $acc;
  $oldBanner = (string)($updated['banner'] ?? '');
  if (!empty($in['remove'])) {
    $updated['banner'] = '';
    $updated['banner_type'] = '';
    $all[$num] = $updated;
    save_accounts($all);
    unlock($h);
    banner_remove_file($oldBanner);
    fb_sync_account($updated);
    ev('profile', $num, 'удалён баннер профиля');
    out(['ok' => true, 'banner' => '', 'banner_type' => '', 'account' => public_acc($updated)]);
  }
  $data = (string)($in['data'] ?? '');
  if (!preg_match('#^data:(image/(?:webp|png|jpe?g)|video/(?:mp4|webm|quicktime|3gpp));base64,#i', $data, $match)) {
    unlock($h);
    fail('upload_type');
  }
  $mime = strtolower($match[1]);
  $bin = base64_decode(substr($data, strlen($match[0])), true);
  if ($bin === false || $bin === '') {
    unlock($h);
    fail('upload_type');
  }
  $isVideo = strpos($mime, 'video/') === 0;
  if ($isVideo) {
    if (strlen($bin) > 4000000) { unlock($h); fail('upload_size'); }
    $isMp4 = strlen($bin) > 12 && substr($bin, 4, 4) === 'ftyp';
    $isWebm = substr($bin, 0, 4) === "\x1A\x45\xDF\xA3";
    if (!$isMp4 && !$isWebm) { unlock($h); fail('upload_type'); }
    $ext = $isMp4 ? 'mp4' : 'webm';
    $kind = 'video';
  } else {
    if (strlen($bin) > 2000000) { unlock($h); fail('upload_size'); }
    $info = @getimagesizefromstring($bin);
    if (!$info || !in_array((int)$info[2], [IMAGETYPE_WEBP, IMAGETYPE_PNG, IMAGETYPE_JPEG], true)) {
      unlock($h);
      fail('upload_type');
    }
    $ext = (int)$info[2] === IMAGETYPE_JPEG ? 'jpg' : ((int)$info[2] === IMAGETYPE_PNG ? 'png' : 'webp');
    $kind = 'image';
  }
  $dir = __DIR__ . '/banners';
  if (!is_dir($dir) && !@mkdir($dir, 0755, true)) { unlock($h); fail('upload_write'); }
  if (!is_file($dir . '/.htaccess')) {
    @file_put_contents($dir . '/.htaccess', "<FilesMatch \"\\.(php|phtml|phar|pl|py|cgi|sh)$\">\n  <IfModule mod_authz_core.c>\n    Require all denied\n  </IfModule>\n  <IfModule !mod_authz_core.c>\n    Order deny,allow\n    Deny from all\n  </IfModule>\n</FilesMatch>\n");
  }
  if (!is_file($dir . '/index.html')) @file_put_contents($dir . '/index.html', '');
  $file = $kind . '_' . preg_replace('/\D+/', '', $num) . '_' . bin2hex(random_bytes(5)) . '.' . $ext;
  if (@file_put_contents($dir . '/' . $file, $bin) === false) { unlock($h); fail('upload_write'); }
  $base = rtrim(str_replace('\\', '/', dirname((string)($_SERVER['SCRIPT_NAME'] ?? '/tgbot.php'))), '/');
  $host = (string)($_SERVER['HTTP_HOST'] ?? 'gramcord.online');
  if (!preg_match('/^[A-Za-z0-9.\-]+(?::\d+)?$/', $host)) $host = 'gramcord.online';
  $https = (!empty($_SERVER['HTTP_X_FORWARDED_PROTO']) && strtolower((string)$_SERVER['HTTP_X_FORWARDED_PROTO']) === 'https')
    || (!empty($_SERVER['HTTPS']) && strtolower((string)$_SERVER['HTTPS']) !== 'off');
  $url = ($https ? 'https' : 'http') . '://' . $host . $base . '/banners/' . $file;
  $updated['banner'] = $url;
  $updated['banner_type'] = $kind;
  $all[$num] = $updated;
  save_accounts($all);
  unlock($h);
  if ($oldBanner !== '' && $oldBanner !== $url) banner_remove_file($oldBanner);
  fb_sync_account($updated);
  ev('profile', $num, $kind === 'video' ? 'установлен видео-баннер' : 'установлен фото-баннер');
  out(['ok' => true, 'banner' => $url, 'banner_type' => $kind, 'account' => public_acc($updated)]);
}

/** Отдаёт файл баннера как data URL: приложение грузит его через API-мост,
 *  поэтому баннер виден даже если прямой домен недоступен из WebView. */
if ($a === 'banner_file') {
  $name = (string)($in['file'] ?? ($in['f'] ?? ''));
  if ($name === '' || !preg_match('/^(image|video)_\d+_[a-f0-9]+\.(jpg|png|webp|mp4|webm)$/', $name)) {
    fail('not_found');
  }
  $path = __DIR__ . '/banners/' . $name;
  if (!is_file($path)) fail('not_found');
  $ext = strtolower((string)pathinfo($path, PATHINFO_EXTENSION));
  $mimes = [
    'jpg' => 'image/jpeg',
    'png' => 'image/png',
    'webp' => 'image/webp',
    'mp4' => 'video/mp4',
    'webm' => 'video/webm',
  ];
  $mime = $mimes[$ext] ?? '';
  if ($mime === '') fail('not_found');
  $bin = @file_get_contents($path);
  if ($bin === false || $bin === '') fail('not_found');
  out([
    'ok' => true,
    'mime' => $mime,
    'data' => 'data:' . $mime . ';base64,' . base64_encode($bin),
  ]);
}

/** Список улучшенных моделей из встроенного каталога admin.html. */
function tg_variant_list(string $tg): array {
  static $catalog = null;
  if ($catalog === null) {
    $catalog = [];
    $html = @file_get_contents(__DIR__ . '/admin.html');
    if (is_string($html) && $html !== '') {
      $start = strpos($html, 'const TG_GIFTS = ');
      $end = strpos($html, 'const TG_BY_ID', $start === false ? 0 : $start);
      if ($start !== false && $end !== false && $end > $start) {
        $raw = substr($html, $start + strlen('const TG_GIFTS = '), $end - $start - strlen('const TG_GIFTS = '));
        $raw = rtrim(trim($raw), ';');
        $items = json_decode($raw, true);
        if (is_array($items)) {
          foreach ($items as $item) {
            if (!is_array($item)) continue;
            $id = (string)($item['id'] ?? '');
            if ($id === '') continue;
            $variants = is_array($item['u'] ?? null) ? $item['u'] : [];
            $catalog[$id] = array_values(array_filter($variants, 'is_string'));
          }
        }
      }
    }
  }
  return $catalog[$tg] ?? [];
}

function tg_pretty_variant(string $variant): string {
  $text = trim((string)preg_replace('/\s+/', ' ', str_replace(['_', '-'], ' ', $variant)));
  if (function_exists('mb_convert_case')) {
    return mb_convert_case($text, MB_CASE_TITLE, 'UTF-8');
  }
  return ucwords($text);
}

/** Монохромные/хромированные модели выпадают реже обычных (вес 1 против 4). */
function gift_variant_weight(string $variant): int {
  $v = strtolower($variant);
  return (strpos($v, 'mono') !== false || strpos($v, 'chrome') !== false) ? 1 : 4;
}

/** Взвешенный случайный выбор улучшенной модели. */
function gift_pick_variant(array $variants): string {
  $total = 0;
  foreach ($variants as $variant) $total += gift_variant_weight((string)$variant);
  if ($total <= 0) return '';
  $roll = random_int(1, $total);
  foreach ($variants as $variant) {
    $roll -= gift_variant_weight((string)$variant);
    if ($roll <= 0) return (string)$variant;
  }
  return (string)reset($variants);
}

/** Допустимый ключ экземпляра подарка в gift_claims/<ник>/<ключ>. */
function gift_claim_key_param(array $in, string $gid): string {
  $key = trim((string)($in['key'] ?? $in['claim'] ?? $gid));
  if ($key === '') $key = $gid;
  if (strlen($key) > 120 || !preg_match('/^[A-Za-z0-9_~-]+$/', $key)) fail('gift');
  return $key;
}

/** Уникальный ключ для новой копии подарка: первый — gid, далее gid~random. */
function gift_new_claim_key(array $claims, string $gid): string {
  if (!isset($claims[$gid])) return $gid;
  for ($i = 0; $i < 50; $i++) {
    $key = $gid . '~' . bin2hex(random_bytes(3));
    if (!isset($claims[$key])) return $key;
  }
  return $gid . '~' . bin2hex(random_bytes(6));
}

if ($a === 'gift_buy') {
  $acc = profile_account((string)($in['session'] ?? ''));
  if (!$acc) fail('auth');
  if (!empty($acc['blocked'])) fail('blocked');
  if (!empty($acc['deleted'])) fail('deleted');
  if ($DATABASE === '') fail('off');
  $gid = trim((string)($in['gift'] ?? ($in['id'] ?? '')));
  if ($gid === '' || strlen($gid) > 80 || !preg_match('/^[A-Za-z0-9_-]+$/', $gid)) fail('gift');
  $num = (string)($acc['num'] ?? '');
  if ($num === '') fail('auth');

  $h = lock();
  $all = accounts();
  if (!isset($all[$num])) { unlock($h); fail('auth'); }
  $current = $all[$num];
  if (!empty($current['blocked'])) { unlock($h); fail('blocked'); }
  if (!empty($current['deleted'])) { unlock($h); fail('deleted'); }
  $nick = strtolower(trim((string)($current['nick'] ?? '')));
  if ($nick === '') { unlock($h); fail('auth'); }

  $giftPath = 'gifts/' . $gid;
  // Быстрый путь: каталог уже в локальном кэше — только один атомарный PATCH
  // в RTDB (без предварительных GET подарка и коллекции).
  $cache = gift_catalog_cache_get(true);
  $cachedInCatalog = is_array($cache)
    && isset($cache['gifts'][$gid])
    && is_array($cache['gifts'][$gid]);
  if ($cachedInCatalog) {
    $gift = $cache['gifts'][$gid];
  } else {
    [$giftOk, $gift] = fb_request('GET', $giftPath);
    if (!$giftOk) { unlock($h); fail('buy'); }
    if (!is_array($gift)) { unlock($h); fail('gift'); }
    if (is_array($cache)) {
      $cache['gifts'][$gid] = $gift;
      gift_catalog_cache_store($cache);
    }
  }
  if (empty($gift['live'])) { unlock($h); fail('not_live'); }
  $price = max(0, (int)($gift['p'] ?? 0));
  $q = max(0, (int)($gift['q'] ?? 0));
  $hasLeft = isset($gift['left']) && is_numeric($gift['left']);
  $left = $hasLeft ? max(0, (int)$gift['left']) : $q;
  $limited = $q > 0;
  if ($limited && $left <= 0) { unlock($h); fail('sold_out'); }
  $balance = max(0, (int)($current['bal'] ?? 0));
  if ($balance < $price) {
    unlock($h);
    fail('no_money', ['balance' => $balance, 'price' => $price]);
  }

  // Уникальный ключ копии сразу — без чтения gift_claims/<ник>.
  // Каждая покупка получает отдельную запись и улучшается/дарится независимо.
  $claimKey = $gid . '~' . bin2hex(random_bytes(5));
  $claimPath = 'gift_claims/' . $nick . '/' . $claimKey;

  $isTg = ((string)($gift['cat'] ?? '') === 'tg' && !empty($gift['tg']));
  $claim = [
    'key' => $claimKey,
    'id' => (string)($gift['id'] ?? $gid),
    'e' => (string)($gift['e'] ?? '🎁'),
    'n' => (string)($gift['n'] ?? $gid),
    'img' => (string)($gift['img'] ?? ''),
    'ts' => (int)round(microtime(true) * 1000),
    // Фон не привязан к модели: v2-seed выбирает цвет из 80 официальных
    // фонов и паттерн подарка; для Scared Cat/кастомов — 189 реальных SVG.
    'bg' => $isTg ? ('v2:' . random_int(0, 999999999)) : (string)random_int(100000, 999999),
  ];
  if ($isTg) {
    $tg = (string)$gift['tg'];
    $claim['tg'] = $tg;
    $claim['m'] = '';
    $claim['tgs'] = !empty($gift['base']) ? (string)$gift['base'] : ('tgs/by_name/' . $tg . '.tgs');
    $claim['up'] = 0;
    $claim['un'] = 0;
    $claim['num'] = 0;
  }

  $updated = $current;
  $updated['bal'] = $balance - $price;

  // Claim, остаток тиража и зеркало кошелька — одним атомарным PATCH.
  $updates = [$claimPath => $claim];
  if ($limited) {
    $newLeft = max(0, $left - 1);
    $updates['gifts/' . $gid . '/left'] = $newLeft;
    $gift['left'] = $newLeft;
  }
  $mirror = fb_account_payload($updated);
  if ($mirror) $updates['accounts/' . (string)$mirror['pid']] = $mirror;
  if (!fb_update($updates)) { unlock($h); fail('buy'); }

  if ($limited && is_array($cache)) {
    if (!isset($cache['gifts'][$gid]) || !is_array($cache['gifts'][$gid])) {
      $cache['gifts'][$gid] = $gift;
    }
    $cache['gifts'][$gid]['left'] = $newLeft;
    gift_catalog_cache_store($cache);
  }

  $all[$num] = $updated;
  save_accounts($all);
  $gift['id'] = $gid;
  unlock($h);

  ev('gift', $num, 'куплен подарок «' . (string)$claim['n'] . '»' . ($price > 0 ? ' за ' . fmt_grams($price) : ' бесплатно'));
  out([
    'ok' => true,
    'account' => public_acc($updated),
    'claim' => $claim,
    'gift' => [
      'id' => $gid,
      'left' => (int)($gift['left'] ?? $left),
      'q' => $q,
      'p' => $price,
    ],
    'currency' => $CURRENCY,
  ]);
}

if ($a === 'gift_upgrade') {
  $acc = profile_account((string)($in['session'] ?? ''));
  if (!$acc) fail('auth');
  if (!empty($acc['blocked'])) fail('blocked');
  if (!empty($acc['deleted'])) fail('deleted');
  if ($DATABASE === '') fail('off');
  $gid = trim((string)($in['gift'] ?? ($in['id'] ?? '')));
  if ($gid === '' || strlen($gid) > 80 || !preg_match('/^[A-Za-z0-9_-]+$/', $gid)) fail('gift');
  $num = (string)($acc['num'] ?? '');
  if ($num === '') fail('auth');

  $claimKey = gift_claim_key_param($in, $gid);
  $h = lock();
  $all = accounts();
  if (!isset($all[$num])) { unlock($h); fail('auth'); }
  $current = $all[$num];
  if (!empty($current['blocked'])) { unlock($h); fail('blocked'); }
  if (!empty($current['deleted'])) { unlock($h); fail('deleted'); }
  $nick = strtolower(trim((string)($current['nick'] ?? '')));
  if ($nick === '') { unlock($h); fail('auth'); }

  $giftPath = 'gifts/' . $gid;
  $claimPath = 'gift_claims/' . $nick . '/' . $claimKey;
  $counterPath = 'gift_numbers/' . $gid;
  // Подарок, копия и глобальный счётчик читаются параллельно.
  $reads = fb_get_many([$giftPath, $claimPath, $counterPath]);
  [$giftOk, $gift] = $reads[$giftPath];
  if (!$giftOk) { unlock($h); fail('buy'); }
  if (!is_array($gift)) { unlock($h); fail('gift'); }
  $tg = (string)($gift['tg'] ?? '');
  if ((string)($gift['cat'] ?? '') !== 'tg' || $tg === '') { unlock($h); fail('no_upgrades'); }
  $variants = [];
  if (is_array($gift['u'] ?? null)) {
    $variants = array_values(array_filter($gift['u'], 'is_string'));
  }
  if (!$variants) $variants = tg_variant_list($tg);
  if (!$variants) { unlock($h); fail('no_upgrades'); }

  [$claimOk, $existing] = $reads[$claimPath];
  if (!$claimOk) { unlock($h); fail('buy'); }
  if (!is_array($existing)) { unlock($h); fail('not_owned'); }
  $existingId = (string)($existing['id'] ?? '');
  if ($existingId !== '' && $existingId !== $gid) { unlock($h); fail('not_owned'); }

  if ((int)($existing['up'] ?? 0) > 0 || (int)($existing['un'] ?? 0) > 0) {
    unlock($h);
    fail('already_upgraded');
  }

  $level = 1;
  $variant = gift_pick_variant($variants);
  if ($variant === '') { unlock($h); fail('no_upgrades'); }
  $price = isset($gift['up_p']) && is_numeric($gift['up_p'])
    ? max(0, (int)$gift['up_p'])
    : max(0, (int)($gift['p'] ?? 0));
  $balance = max(0, (int)($current['bal'] ?? 0));
  if ($balance < $price) {
    unlock($h);
    fail('no_money', ['balance' => $balance, 'price' => $price]);
  }

  $prefix = trim((string)($gift['up'] ?? ''));
  if ($prefix === '') $prefix = 'models/' . $tg . '/';
  if (!str_ends_with($prefix, '/')) $prefix .= '/';
  [$counterOk, $counter] = $reads[$counterPath];
  if (!$counterOk) { unlock($h); fail('buy'); }
  $serial = next_collectible_from_counter($gid, $counter);
  if ($serial <= 0) {
    unlock($h);
    fail('buy');
  }
  $updatedClaim = $existing;
  $updatedClaim['key'] = $claimKey;
  $updatedClaim['id'] = $gid;
  $updatedClaim['tg'] = $tg;
  $updatedClaim['m'] = $variant;
  $updatedClaim['tgs'] = $prefix . $variant . '.tgs';
  $updatedClaim['up'] = 1;
  $updatedClaim['un'] = $level;
  $updatedClaim['num'] = $serial;
  // Фон не зависит от модели и сохраняется при улучшении. Seed выдаём
  // только старым записям, у которых поля bg ещё нет.
  if (!isset($updatedClaim['bg']) || trim((string)$updatedClaim['bg']) === '') {
    $updatedClaim['bg'] = $tg !== ''
      ? ('v2:' . random_int(0, 999999999))
      : (string)random_int(100000, 999999);
  }
  $updatedClaim['n'] = (string)($gift['n'] ?? ($existing['n'] ?? $gid))
    . ' · ' . tg_pretty_variant($variant);
  $updatedClaim['ts'] = (int)round(microtime(true) * 1000);

  $updated = $current;
  $updated['bal'] = $balance - $price;

  // Claim, глобальный номер и зеркало кошелька — одним атомарным PATCH.
  $updates = [
    $claimPath => $updatedClaim,
    $counterPath => $serial,
  ];
  $mirror = fb_account_payload($updated);
  if ($mirror) $updates['accounts/' . (string)$mirror['pid']] = $mirror;
  if (!fb_update($updates)) { unlock($h); fail('buy'); }

  $all[$num] = $updated;
  save_accounts($all);
  unlock($h);

  ev('gift', $num, 'улучшил подарок «' . (string)$updatedClaim['n'] . '»'
    . ($price > 0 ? ' за ' . fmt_grams($price) : ' бесплатно'));
  out([
    'ok' => true,
    'account' => public_acc($updated),
    'claim' => $updatedClaim,
    'gift' => [
      'id' => $gid,
      'p' => max(0, (int)($gift['p'] ?? 0)),
      'up_p' => $price,
      'variants' => count($variants),
    ],
    'currency' => $CURRENCY,
  ]);
}


if ($a === 'gift_give') {
  $acc = profile_account((string)($in['session'] ?? ''));
  if (!$acc) fail('auth');
  if (!empty($acc['blocked'])) fail('blocked');
  if (!empty($acc['deleted'])) fail('deleted');
  if ($DATABASE === '') fail('off');
  $gid = trim((string)($in['gift'] ?? ($in['id'] ?? '')));
  if ($gid === '' || strlen($gid) > 80 || !preg_match('/^[A-Za-z0-9_-]+$/', $gid)) fail('gift');
  $num = (string)($acc['num'] ?? '');
  if ($num === '') fail('auth');
  $to = strtolower(ltrim(trim((string)($in['to'] ?? '')), '@'));
  if ($to === '' || strlen($to) > 32 || !preg_match('/^[A-Za-z0-9_]+$/', $to)) fail('to');

  $h = lock();
  $all = accounts();
  if (!isset($all[$num])) { unlock($h); fail('auth'); }
  $current = $all[$num];
  if (!empty($current['blocked'])) { unlock($h); fail('blocked'); }
  if (!empty($current['deleted'])) { unlock($h); fail('deleted'); }
  $nick = strtolower(trim((string)($current['nick'] ?? '')));
  if ($nick === '') { unlock($h); fail('auth'); }
  $target = acc_by_nick($to);
  if (!$target || !empty($target['deleted']) || !empty($target['blocked'])) {
    unlock($h);
    fail('user');
  }
  if ((string)($target['num'] ?? '') === $num) { unlock($h); fail('self'); }
  $to = acc_primary_nick($target);
  if ($to === '') { unlock($h); fail('user'); }

  $claimKey = gift_claim_key_param($in, $gid);
  $srcPath = 'gift_claims/' . $nick . '/' . $claimKey;
  [$srcOk, $claim] = fb_request('GET', $srcPath);
  if (!$srcOk || !is_array($claim)) { unlock($h); fail('not_owned'); }
  $claimId = (string)($claim['id'] ?? '');
  if ($claimId !== '' && $claimId !== $gid) { unlock($h); fail('not_owned'); }
  [$dstOk, $targetClaims] = fb_request('GET', 'gift_claims/' . $to);
  if (!$dstOk) { unlock($h); fail('gift'); }
  if (!is_array($targetClaims)) $targetClaims = [];
  $dstKey = gift_new_claim_key($targetClaims, $gid);
  $dstPath = 'gift_claims/' . $to . '/' . $dstKey;

  $given = $claim;
  $given['key'] = $dstKey;
  $given['id'] = $claimId !== '' ? $claimId : $gid;
  $given['ts'] = (int)round(microtime(true) * 1000);
  $given['gf'] = $nick;
  unset($given['ps']);
  [$putOk, ] = fb_request('PUT', $dstPath, $given);
  if (!$putOk) { unlock($h); fail('gift'); }
  [$delOk, ] = fb_request('DELETE', $srcPath);
  if (!$delOk) {
    fb_request('DELETE', $dstPath);
    unlock($h);
    fail('gift');
  }
  unlock($h);

  ev('gift', $num, 'подарил подарок «' . (string)($given['n'] ?? $gid) . '» @' . $to);
  out([
    'ok' => true,
    'to' => $to,
    'key' => $claimKey,
    'claim' => $given,
  ]);
}

if ($a === 'gift_status') {
  $acc = profile_account((string)($in['session'] ?? ''));
  if (!$acc) fail('auth');
  if (!empty($acc['blocked'])) fail('blocked');
  if (!empty($acc['deleted'])) fail('deleted');
  if ($DATABASE === '') fail('off');
  $gid = trim((string)($in['gift'] ?? ($in['id'] ?? '')));
  if ($gid === '' || strlen($gid) > 80 || !preg_match('/^[A-Za-z0-9_-]+$/', $gid)) fail('gift');
  $num = (string)($acc['num'] ?? '');
  if ($num === '') fail('auth');
  $on = !array_key_exists('on', $in) || (bool)$in['on'];

  $h = lock();
  $all = accounts();
  if (!isset($all[$num])) { unlock($h); fail('auth'); }
  $current = $all[$num];
  if (!empty($current['blocked'])) { unlock($h); fail('blocked'); }
  if (!empty($current['deleted'])) { unlock($h); fail('deleted'); }
  $nick = strtolower(trim((string)($current['nick'] ?? '')));
  if ($nick === '') { unlock($h); fail('auth'); }

  $claimKey = gift_claim_key_param($in, $gid);
  $claimPath = 'gift_claims/' . $nick . '/' . $claimKey;
  [$claimOk, $claim] = fb_request('GET', $claimPath);
  if (!$claimOk || !is_array($claim)) { unlock($h); fail('not_owned'); }
  $claimId = (string)($claim['id'] ?? '');
  if ($claimId !== '' && $claimId !== $gid) { unlock($h); fail('not_owned'); }
  [$allOk, $claims] = fb_request('GET', 'gift_claims/' . $nick);
  if (!$allOk) { unlock($h); fail('gift'); }
  if (!is_array($claims)) $claims = [];

  $changed = [];
  foreach ($claims as $id => $item) {
    if (!is_array($item)) continue;
    if ((string)$id === $claimKey) continue;
    if (!empty($item['ps'])) {
      $item['ps'] = false;
      $changed[(string)$id] = $item;
    }
  }
  $updated = $claim;
  $updated['key'] = $claimKey;
  $updated['id'] = $claimId !== '' ? $claimId : $gid;
  $updated['ps'] = $on;
  $changed[$claimKey] = $updated;
  foreach ($changed as $id => $item) {
    $path = 'gift_claims/' . $nick . '/' . (string)$id;
    [$putOk, ] = fb_request('PUT', $path, $item);
    if (!$putOk) { unlock($h); fail('gift'); }
  }
  $updatedAcc = $current;
  $activated = false;
  if ($on && empty($updatedAcc['premium'])) {
    // Установка подарка в премиум-статус включает Premium.
    $updatedAcc['premium'] = true;
    $all[$num] = $updatedAcc;
    save_accounts($all);
    $activated = true;
  }
  unlock($h);
  if ($activated) fb_sync_account($updatedAcc);

  ev('gift', $num, ($on ? 'установил подарок «' : 'убрал из премиум-статуса «')
    . (string)($updated['n'] ?? $gid) . '»' . ($activated ? ' · активирован Premium' : ''));
  out([
    'ok' => true,
    'on' => $on,
    'key' => $claimKey,
    'claim' => $updated,
    'claims' => array_values($changed),
    'account' => public_acc($updatedAcc),
    'activated' => $activated,
  ]);
}

if ($a === 'premium_buy') {
  $acc = profile_account((string)($in['session'] ?? ''));
  if (!$acc) fail('auth');
  if (!empty($acc['blocked'])) fail('blocked');
  if (!empty($acc['deleted'])) fail('deleted');
  $num = (string)($acc['num'] ?? '');
  if ($num === '') fail('auth');
  $price = max(0, (int)$PREMIUM_PRICE);

  $h = lock();
  $all = accounts();
  if (!isset($all[$num])) { unlock($h); fail('auth'); }
  $current = $all[$num];
  if (!empty($current['blocked'])) { unlock($h); fail('blocked'); }
  if (!empty($current['deleted'])) { unlock($h); fail('deleted'); }
  if (!empty($current['premium'])) { unlock($h); fail('already'); }
  $balance = max(0, (int)($current['bal'] ?? 0));
  if ($balance < $price) {
    unlock($h);
    fail('no_money', ['balance' => $balance, 'price' => $price]);
  }
  $updated = $current;
  $updated['bal'] = $balance - $price;
  $updated['premium'] = true;
  $all[$num] = $updated;
  save_accounts($all);
  unlock($h);

  fb_sync_account($updated);
  ev('premium', $num, 'активирован Premium за ' . fmt_grams($price));
  out([
    'ok' => true,
    'account' => public_acc($updated),
    'price' => $price,
    'currency' => $CURRENCY,
  ]);
}

/* ---------------------------- админка ---------------------------- */

if ($a === 'admin_login') {
  $pass = (string)($in['password'] ?? '');
  $name = trim((string)($in['name'] ?? ''));
  if ($pass === '') {
    usleep(350000);
    fail('pass', [], 401);
  }
  $ownerName = $ADMIN_NAME !== '' ? $ADMIN_NAME : 'Главный';
  $isOwnerName = $name === '' || (function_exists('mb_strtolower')
    ? mb_strtolower($name) === mb_strtolower($ownerName)
    : strcasecmp($name, $ownerName) === 0);
  if ($isOwnerName && $ADMIN_PASS !== '' && hash_equals($ADMIN_PASS, $pass)) {
    ev('admin', '', 'вход в админку: ' . $ownerName);
    out([
      'ok' => true,
      'token' => admin_token($ownerName, true),
      'bot' => botName(),
      'currency' => $CURRENCY,
      'admin' => ['name' => $ownerName, 'owner' => true],
    ]);
  }
  if ($name !== '') {
    $admin = admin_find($name);
    if ($admin && password_verify($pass, (string)($admin['hash'] ?? ''))) {
      $list = admins();
      foreach ($list as $i => $item) {
        if (strcasecmp((string)($item['name'] ?? ''), (string)$admin['name']) === 0) {
          $list[$i]['seen'] = now();
        }
      }
      save_admins($list);
      ev('admin', '', 'вход в админку: ' . (string)$admin['name']);
      out([
        'ok' => true,
        'token' => admin_token((string)$admin['name'], false),
        'bot' => botName(),
        'currency' => $CURRENCY,
        'admin' => ['name' => (string)$admin['name'], 'owner' => false],
      ]);
    }
  }
  usleep(350000);
  fail('pass', [], 401);
}

if (str_starts_with($a, 'admin_')) {
  require_admin();
}

if ($a === 'admin_me') {
  $ownerName = $ADMIN_NAME !== '' ? $ADMIN_NAME : 'Главный';
  $list = [['name' => $ownerName, 'created' => 0, 'seen' => now(), 'owner' => true]];
  if (admin_owner()) {
    foreach (admins() as $admin) $list[] = admin_public($admin);
  }
  out([
    'ok' => true,
    'admin' => ['name' => admin_current_name(), 'owner' => admin_owner()],
    'currency' => $CURRENCY,
    'admins' => admin_owner() ? $list : [],
  ]);
}

if ($a === 'admin_create') {
  require_owner();
  $name = trim((string)($in['name'] ?? ''));
  $pass = (string)($in['password'] ?? '');
  $ownerName = $ADMIN_NAME !== '' ? $ADMIN_NAME : 'Главный';
  if (!admin_name_ok($name)) fail('admin_name');
  if (strlen($pass) < 6) fail('admin_pass');
  $ownerLower = function_exists('mb_strtolower') ? mb_strtolower($ownerName) : strtolower($ownerName);
  $nameLower = function_exists('mb_strtolower') ? mb_strtolower($name) : strtolower($name);
  if ($nameLower === $ownerLower || admin_find($name)) fail('admin_busy');
  $list = admins();
  $list[] = [
    'name' => $name,
    'hash' => password_hash($pass, PASSWORD_DEFAULT),
    'created' => now(),
    'seen' => 0,
    'by' => admin_current_name(),
  ];
  save_admins($list);
  ev('admin', '', 'создан админ: ' . $name);
  out(['ok' => true, 'admin' => ['name' => $name, 'owner' => false]]);
}

if ($a === 'admin_remove') {
  require_owner();
  $name = trim((string)($in['name'] ?? ''));
  $ownerName = $ADMIN_NAME !== '' ? $ADMIN_NAME : 'Главный';
  if ($name === '' || strcasecmp($name, $ownerName) === 0) fail('admin_owner');
  $list = admins();
  $next = [];
  $removed = false;
  foreach ($list as $admin) {
    if (strcasecmp((string)($admin['name'] ?? ''), $name) === 0) {
      $removed = true;
      continue;
    }
    $next[] = $admin;
  }
  if (!$removed) fail('not_found');
  save_admins($next);
  ev('admin', '', 'удалён админ: ' . $name);
  out(['ok' => true]);
}

if ($a === 'admin_password') {
  require_owner();
  $name = trim((string)($in['name'] ?? ''));
  $pass = (string)($in['password'] ?? '');
  if (strlen($pass) < 6) fail('admin_pass');
  $list = admins();
  $found = false;
  foreach ($list as $i => $admin) {
    if (strcasecmp((string)($admin['name'] ?? ''), $name) === 0) {
      $list[$i]['hash'] = password_hash($pass, PASSWORD_DEFAULT);
      $found = true;
    }
  }
  if (!$found) fail('not_found');
  save_admins($list);
  ev('admin', '', 'сменён пароль админа: ' . $name);
  out(['ok' => true]);
}

if ($a === 'admin_cache_clear') {
  require_admin();
  $h = lock();
  gift_catalog_cache_clear();
  unlock($h);
  out(['ok' => true]);
}

if ($a === 'admin_gift_serial') {
  require_admin();
  $gid = trim((string)($in['gift'] ?? ($in['gid'] ?? '')));
  if ($gid === '' || strlen($gid) > 80 || !preg_match('/^[A-Za-z0-9_-]+$/', $gid)) fail('gift');
  $h = lock();
  $serial = next_collectible_number($gid);
  unlock($h);
  if ($serial <= 0) fail('serial');
  out(['ok' => true, 'gift' => $gid, 'serial' => $serial]);
}

if ($a === 'admin_gift_upload') {
  require_admin();
  $name = (string)($in['name'] ?? '');
  $data = (string)($in['data'] ?? '');
  if (!preg_match('#^data:image/(webp|png|jpe?g);base64,#i', $data, $match)) fail('upload_type');
  $bin = base64_decode(substr($data, strlen($match[0])), true);
  if ($bin === false || $bin === '') fail('upload_type');
  if (strlen($bin) > 1500000) fail('upload_size');
  $info = @getimagesizefromstring($bin);
  if (!$info || !in_array((int)$info[2], [IMAGETYPE_WEBP, IMAGETYPE_PNG, IMAGETYPE_JPEG], true)) fail('upload_type');
  $ext = (int)$info[2] === IMAGETYPE_JPEG ? 'jpg' : ((int)$info[2] === IMAGETYPE_PNG ? 'png' : 'webp');
  $dir = __DIR__ . '/gifts';
  if (!is_dir($dir) && !@mkdir($dir, 0755, true)) fail('upload_write');
  $slug = preg_replace('/[^a-z0-9_-]+/i', '_', (string)pathinfo($name, PATHINFO_FILENAME));
  $slug = trim(substr((string)$slug, 0, 40), '_') ?: 'gift';
  $file = $slug . '_' . bin2hex(random_bytes(5)) . '.' . $ext;
  if (@file_put_contents($dir . '/' . $file, $bin) === false) fail('upload_write');
  $base = rtrim(str_replace('\\', '/', dirname((string)($_SERVER['SCRIPT_NAME'] ?? '/tgbot.php'))), '/');
  out([
    'ok' => true,
    'url' => $base . '/gifts/' . $file,
    'file' => $file,
    'size' => strlen($bin),
  ]);
}

if ($a === 'admin_stats') {
  $all = accounts();
  $linked = 0;
  $blocked = 0;
  $premium = 0;
  $verified = 0;
  $deleted = 0;
  $new = 0;
  foreach ($all as $acc) {
    if ((string)($acc['chat'] ?? '0') !== '0') $linked++;
    if (!empty($acc['blocked'])) $blocked++;
    if (!empty($acc['deleted'])) $deleted++;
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
      'deleted' => $deleted,
      'new24' => $new,
      'codes' => $active,
    ],
    'bot' => botName(),
    'currency' => $CURRENCY,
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
      $hay = mb_strtolower(implode(' ', array_merge([
        (string)($acc['num'] ?? ''),
        (string)($acc['chat'] ?? ''),
        account_id($acc),
        (string)($acc['name'] ?? ''),
        (string)($acc['username'] ?? ''),
      ], acc_all_nicks($acc))));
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
    'users' => array_map('admin_acc', $slice),
  ]);
}

if ($a === 'admin_user') {
  $acc = acc_by_any((string)($in['id'] ?? ($in['num'] ?? ($in['q'] ?? ''))));
  if (!$acc) fail('not_found');
  $codes = rd('codes', []);
  $c = is_array($codes) ? ($codes[(string)$acc['num']] ?? null) : null;
  out([
    'ok' => true,
    'user' => admin_acc($acc),
    'currency' => $CURRENCY,
    'code' => $c ? ['until' => (int)($c['e'] ?? 0), 'active' => (int)($c['e'] ?? 0) > now() && !empty($c['h'])] : null,
  ]);
}

if ($a === 'admin_lookup') {
  $acc = acc_by_any((string)($in['id'] ?? ($in['q'] ?? '')));
  if (!$acc) fail('not_found');
  out(['ok' => true, 'user' => admin_acc($acc), 'currency' => $CURRENCY]);
}

if ($a === 'admin_issue_user') {
  $chat = trim((string)($in['chat'] ?? ''));
  if ($chat === '' || !preg_match('/^-?\d{5,20}$/', $chat)) fail('chat');
  $name = trim((string)($in['name'] ?? ''));
  $nick = trim((string)($in['nick'] ?? ''));
  $country = trim((string)($in['country'] ?? ''));
  $num = trim((string)($in['num'] ?? ''));
  $price = max(0, (int)($in['price'] ?? 0));
  $hasBalance = array_key_exists('bal', $in) || array_key_exists('balance', $in);
  $balance = $hasBalance ? max(0, (int)($in['bal'] ?? ($in['balance'] ?? 0))) : null;
  $res = create_account_ex($chat, $name, '', $country, $num, $nick, $price, $balance);
  if (isset($res['err'])) {
    $extra = [];
    if (isset($res['account']) && is_array($res['account'])) $extra['user'] = admin_acc($res['account']);
    $err = (string)$res['err'];
    if ($err === 'exists') $err = 'account_exists';
    fail($err, $extra);
  }
  $acc = $res['account'];
  $sent = false;
  if (!empty($in['send']) && (string)($acc['chat'] ?? '0') !== '0') {
    $r = send_code_message($acc, true);
    $sent = (bool)$r['ok'];
  }
  out(['ok' => true, 'user' => admin_acc($acc), 'sent' => $sent, 'currency' => $CURRENCY]);
}

if ($a === 'admin_issue_number') {
  $acc = acc_by_admin_target($in);
  if (!$acc) fail('not_found');
  if (!empty($acc['deleted'])) fail('deleted');
  $old = (string)$acc['num'];
  $h = lock();
  $all = accounts();
  if (!isset($all[$old])) { unlock($h); fail('not_found'); }
  $country = trim((string)($in['country'] ?? ''));
  $num = (string)preg_replace('/\D+/', '', (string)($in['number'] ?? ($in['new_num'] ?? '')));
  if ($num === '') {
    $num = new_num($country !== '' ? $country : (string)($all[$old]['country'] ?? ''));
    if ($num === null) { unlock($h); fail('no_numbers'); }
  } elseif (!preg_match('/^\d{1,15}$/', $num) || $num === str_repeat('0', strlen($num))) {
    unlock($h);
    fail('num');
  } elseif ($num !== $old && isset($all[$num])) {
    unlock($h);
    fail('num_busy');
  }
  if ($num === $old) {
    $same = $all[$old];
    unlock($h);
    out(['ok' => true, 'user' => admin_acc($same), 'same' => true, 'currency' => $CURRENCY]);
  }
  if ($country === '') $country = country_id_by_num($num);
  if ($country === '') $country = (string)($all[$old]['country'] ?? '');
  $c = countries()[$country] ?? null;
  $acc = $all[$old];
  unset($all[$old]);
  $acc['num'] = $num;
  $acc['cc'] = $c ? (string)$c['cc'] : '';
  $acc['country'] = $c ? $country : '';
  if (empty($acc['fbe'])) $acc['fbe'] = 'p' . $num . '.' . now() . '@palagram.app';
  $all[$num] = $acc;
  save_accounts($all);
  $codes = rd('codes', []);
  if (is_array($codes)) {
    unset($codes[$old]);
    wr('codes', $codes);
  }
  unlock($h);
  ev('number', $num, 'выдан номер ' . fmt_num($num) . ' · ID ' . account_id($acc));
  fb_sync_account($acc);
  $sent = false;
  if (!empty($in['send']) && (string)($acc['chat'] ?? '0') !== '0') {
    $r = send_code_message($acc, true);
    $sent = (bool)$r['ok'];
  }
  out(['ok' => true, 'user' => admin_acc($acc), 'sent' => $sent, 'currency' => $CURRENCY]);
}

if ($a === 'admin_issue_nick') {
  $acc = acc_by_admin_target($in);
  if (!$acc) fail('not_found');
  if (!empty($acc['deleted'])) fail('deleted');
  $nick = ltrim(trim((string)($in['nick'] ?? ($in['value'] ?? ''))), '@');
  if (!valid_admin_nick($nick)) fail('nick');
  $old = (string)$acc['num'];
  $h = lock();
  $all = accounts();
  if (!isset($all[$old])) { unlock($h); fail('not_found'); }
  if (acc_has_nick($all[$old], $nick)) {
    $same = $all[$old];
    unlock($h);
    out(['ok' => true, 'user' => admin_acc($same), 'same' => true, 'currency' => $CURRENCY]);
  }
  if (acc_nick_taken($all, $nick, $old)) {
    unlock($h);
    fail('nick_busy');
  }
  if (count(acc_extra_nicks($all[$old])) >= 20) {
    unlock($h);
    fail('nick_limit');
  }
  $all[$old] = acc_add_nick($all[$old], $nick);
  save_accounts($all);
  unlock($h);
  $acc = $all[$old];
  fb_sync_account($acc);
  ev('nick', $old, 'выдан юз @' . $nick . ' → @' . (string)($acc['nick'] ?? '') . ' · ID ' . account_id($acc));
  out(['ok' => true, 'user' => admin_acc($acc), 'currency' => $CURRENCY]);
}

if ($a === 'admin_remove_nick') {
  $acc = acc_by_admin_target($in);
  if (!$acc) fail('not_found');
  if (!empty($acc['deleted'])) fail('deleted');
  $nick = ltrim(trim((string)($in['nick'] ?? ($in['value'] ?? ''))), '@');
  if ($nick === '') fail('nick');
  $old = (string)$acc['num'];
  $h = lock();
  $all = accounts();
  if (!isset($all[$old])) { unlock($h); fail('not_found'); }
  if (strcasecmp((string)($all[$old]['nick'] ?? ''), $nick) === 0) {
    unlock($h);
    fail('nick_primary');
  }
  $extra = [];
  $removed = false;
  foreach (acc_extra_nicks($all[$old]) as $item) {
    if (strcasecmp($item, $nick) === 0) { $removed = true; continue; }
    $extra[] = $item;
  }
  if (!$removed) { unlock($h); fail('not_found'); }
  if ($extra) $all[$old]['nicks'] = array_values($extra);
  else unset($all[$old]['nicks']);
  save_accounts($all);
  unlock($h);
  $acc = $all[$old];
  fb_sync_account($acc);
  ev('nick', $old, 'снят юз @' . $nick . ' · остался @' . (string)($acc['nick'] ?? ''));
  out(['ok' => true, 'user' => admin_acc($acc), 'currency' => $CURRENCY]);
}

if ($a === 'admin_balance') {
  $acc = acc_by_admin_target($in);
  if (!$acc) fail('not_found');
  if (!empty($acc['deleted'])) fail('deleted');
  $num = (string)$acc['num'];
  $amount = (int)($in['amount'] ?? ($in['bal'] ?? 0));
  $mode = (string)($in['mode'] ?? 'add');
  $h = lock();
  $all = accounts();
  if (!isset($all[$num])) { unlock($h); fail('not_found'); }
  $before = (int)($all[$num]['bal'] ?? 0);
  $after = $mode === 'set' ? max(0, $amount) : max(0, $before + $amount);
  $all[$num]['bal'] = $after;
  save_accounts($all);
  $updated = $all[$num];
  unlock($h);
  fb_sync_account($updated);
  ev('balance', $num, 'баланс @' . $updated['nick'] . ': ' . fmt_grams($before) . ' → ' . fmt_grams($after));
  out(['ok' => true, 'user' => admin_acc($updated), 'currency' => $CURRENCY]);
}

if ($a === 'admin_lots') {
  out(['ok' => true, 'lots' => lots_public(), 'currency' => $CURRENCY]);
}

if ($a === 'admin_lot_add') {
  $kind = (string)($in['kind'] ?? 'num');
  $kind = $kind === 'nick' ? 'nick' : 'num';
  $price = max(0, (int)($in['price'] ?? 0));
  $value = $kind === 'nick'
    ? ltrim(trim((string)($in['value'] ?? '')), '@')
    : (string)preg_replace('/\D+/', '', (string)($in['value'] ?? ''));
  $l = lots();
  if ($kind === 'nick') {
    if (!valid_nick($value)) fail('nick');
    if (acc_by_nick($value)) fail('nick_busy');
    if (isset($l['nicks'][strtolower($value)])) fail('exists');
  } else {
    if ($value === '') {
      $value = (string)new_num((string)($in['country'] ?? ''));
      if ($value === '') fail('no_numbers');
      $tries = 0;
      while (isset($l['numbers'][$value]) && $tries < 40) {
        $value = (string)new_num((string)($in['country'] ?? ''));
        $tries++;
      }
    }
    if (!preg_match('/^\d{1,15}$/', $value) || $value === str_repeat('0', strlen($value))) fail('num');
    if (acc_by_num($value)) fail('num_busy');
    if (isset($l['numbers'][$value])) fail('exists');
  }
  $lot = [
    'price' => $price,
    'owner' => '',
    'owner_id' => '',
    'created' => now(),
  ];
  if ($kind === 'nick') {
    $lot['nick'] = $value;
    $l['nicks'][strtolower($value)] = $lot;
  } else {
    $lot['num'] = $value;
    $l['numbers'][$value] = $lot;
  }
  save_lots($l);
  ev('lot_add', '', ($kind === 'nick' ? '@' . $value : fmt_num($value)) . ' · ' . fmt_grams($price));
  out(['ok' => true, 'lots' => lots_public(), 'currency' => $CURRENCY]);
}

if ($a === 'admin_lot_price') {
  $kind = (string)($in['kind'] ?? 'num');
  $kind = $kind === 'nick' ? 'nick' : 'num';
  $value = $kind === 'nick'
    ? strtolower(ltrim(trim((string)($in['value'] ?? '')), '@'))
    : (string)preg_replace('/\D+/', '', (string)($in['value'] ?? ''));
  $price = max(0, (int)($in['price'] ?? 0));
  $l = lots();
  if ($kind === 'nick') {
    if (!isset($l['nicks'][$value])) fail('not_found');
    $l['nicks'][$value]['price'] = $price;
  } else {
    if (!isset($l['numbers'][$value])) fail('not_found');
    $l['numbers'][$value]['price'] = $price;
  }
  save_lots($l);
  ev('lot_price', '', ($kind === 'nick' ? '@' . $value : $value) . ' · ' . fmt_grams($price));
  out(['ok' => true, 'lots' => lots_public(), 'currency' => $CURRENCY]);
}

if ($a === 'admin_lot_delete') {
  $kind = (string)($in['kind'] ?? 'num');
  $kind = $kind === 'nick' ? 'nick' : 'num';
  $value = $kind === 'nick'
    ? strtolower(ltrim(trim((string)($in['value'] ?? '')), '@'))
    : (string)preg_replace('/\D+/', '', (string)($in['value'] ?? ''));
  $l = lots();
  if ($kind === 'nick') unset($l['nicks'][$value]);
  else unset($l['numbers'][$value]);
  save_lots($l);
  ev('lot_delete', '', $value);
  out(['ok' => true, 'lots' => lots_public(), 'currency' => $CURRENCY]);
}

if ($a === 'admin_lot_grant') {
  $acc = acc_by_admin_target($in);
  if (!$acc) fail('not_found');
  if (!empty($acc['deleted'])) fail('deleted');
  $kind = (string)($in['kind'] ?? 'num');
  $kind = $kind === 'nick' ? 'nick' : 'num';
  $value = $kind === 'nick'
    ? strtolower(ltrim(trim((string)($in['value'] ?? '')), '@'))
    : (string)preg_replace('/\D+/', '', (string)($in['value'] ?? ''));
  $l = lots();
  if ($kind === 'nick') {
    if (!isset($l['nicks'][$value])) fail('lot_not_found');
    if ((string)($l['nicks'][$value]['owner'] ?? '') !== '') fail('lot_taken');
  } else {
    if (!isset($l['numbers'][$value])) fail('lot_not_found');
    if ((string)($l['numbers'][$value]['owner'] ?? '') !== '') fail('lot_taken');
  }
  $num = (string)$acc['num'];
  $h = lock();
  $all = accounts();
  if (!isset($all[$num])) { unlock($h); fail('not_found'); }
  if ($kind === 'nick') {
    if (acc_nick_taken($all, $value, $num)) {
      unlock($h);
      fail('nick_busy');
    }
    if (!acc_has_nick($all[$num], $value) && count(acc_extra_nicks($all[$num])) >= 20) {
      unlock($h);
      fail('nick_limit');
    }
    $all[$num] = acc_add_nick($all[$num], $value);
  } else {
    if ($num !== $value && isset($all[$value])) { unlock($h); fail('num_busy'); }
    $oldNum = $num;
    $c = num_country($value);
    $a = $all[$num];
    unset($all[$num]);
    $a['num'] = $value;
    $a['cc'] = $c ? (string)$c['cc'] : '';
    $a['country'] = $c ? (string)$c['id'] : '';
    $all[$value] = $a;
    $codes = rd('codes', []);
    if (is_array($codes)) {
      unset($codes[$oldNum]);
      wr('codes', $codes);
    }
    $num = $value;
  }
  save_accounts($all);
  unlock($h);
  $updated = $all[$num];
  $l = lots();
  if ($kind === 'nick') {
    $l['nicks'][$value]['owner'] = (string)$updated['nick'];
    $l['nicks'][$value]['owner_id'] = account_id($updated);
    $l['nicks'][$value]['granted'] = now();
  } else {
    $l['numbers'][$value]['owner'] = (string)$updated['nick'];
    $l['numbers'][$value]['owner_id'] = account_id($updated);
    $l['numbers'][$value]['granted'] = now();
  }
  save_lots($l);
  fb_sync_account($updated);
  ev('lot_grant', $num, ($kind === 'nick' ? '@' . $value . ' → @' . (string)$updated['nick'] : fmt_num($value) . ' → @' . (string)$updated['nick']));
  out(['ok' => true, 'user' => admin_acc($updated), 'lots' => lots_public(), 'currency' => $CURRENCY]);
}

if ($a === 'admin_verifications') {
  out(['ok' => true, 'verifications' => verifications_public()]);
}

if ($a === 'admin_verif_save') {
  $id = trim((string)($in['id'] ?? ''));
  $name = trim((string)($in['name'] ?? ''));
  $icon = trim((string)($in['icon'] ?? ''));
  $color = trim((string)($in['color'] ?? ''));
  if (mb_strlen($name) < 1 || mb_strlen($name) > 40) fail('verif_name');
  if (mb_strlen($icon) > 16) $icon = mb_substr($icon, 0, 16);
  if ($color !== '' && !preg_match('/^#[0-9a-fA-F]{3,8}$/', $color)) fail('verif_color');
  $catalog = verifications();
  if ($id === '') {
    $base = preg_replace('/[^a-z0-9]+/', '_', strtolower($name));
    $base = trim((string)$base, '_');
    if ($base === '') $base = 'badge';
    $id = 'v_' . substr($base, 0, 18) . '_' . substr(bin2hex(random_bytes(3)), 0, 6);
  } elseif (!preg_match('/^[a-zA-Z0-9_-]{1,48}$/', $id)) {
    fail('verif_id');
  }
  $image = trim((string)($in['image'] ?? ''));
  if ($image !== '' && !preg_match('#^https?://#i', $image)) fail('verif_image');
  $oldImage = (string)($catalog[$id]['image'] ?? '');
  if ($oldImage !== '' && $oldImage !== $image && preg_match('#/verifications/([A-Za-z0-9_.-]+)$#', $oldImage, $m)) {
    $oldPath = __DIR__ . '/verifications/' . $m[1];
    if (is_file($oldPath)) @unlink($oldPath);
  }
  $catalog[$id] = [
    'id' => $id,
    'name' => $name,
    'icon' => $icon !== '' ? $icon : '✓',
    'color' => $color !== '' ? $color : '#4db8ff',
    'image' => $image,
    'live' => isset($in['live']) ? (bool)$in['live'] : true,
    'ts' => (int)($catalog[$id]['ts'] ?? now()),
    'updated' => now(),
  ];
  save_verifications($catalog);
  fb_sync_verifications();
  ev('verif_save', '', 'значок: ' . $name . ' (' . $id . ')');
  out(['ok' => true, 'verification' => verif_public($catalog[$id], $id), 'verifications' => verifications_public()]);
}

if ($a === 'admin_verif_delete') {
  $id = trim((string)($in['id'] ?? ''));
  $catalog = verifications();
  if ($id === '' || !isset($catalog[$id])) fail('not_found');
  $name = (string)($catalog[$id]['name'] ?? '');
  $oldFile = (string)($catalog[$id]['image'] ?? '');
  if ($oldFile !== '' && preg_match('#/verifications/([A-Za-z0-9_.-]+)$#', $oldFile, $m)) {
    $oldPath = __DIR__ . '/verifications/' . $m[1];
    if (is_file($oldPath)) @unlink($oldPath);
  }
  unset($catalog[$id]);
  save_verifications($catalog);
  $h = lock();
  $all = accounts();
  $changed = [];
  foreach ($all as $num => $acc) {
    if (!empty($acc['vf']) && is_array($acc['vf'])) {
      $next = array_values(array_filter($acc['vf'], fn($x) => (string)$x !== $id));
      if (count($next) !== count($acc['vf'])) {
        $all[$num]['vf'] = $next;
        $changed[] = $all[$num];
      }
    }
  }
  if ($changed) save_accounts($all);
  unlock($h);
  foreach ($changed as $acc) fb_sync_account($acc);
  fb_sync_verifications();
  ev('verif_delete', '', 'удалён значок: ' . $name);
  out(['ok' => true, 'verifications' => verifications_public()]);
}

if ($a === 'admin_verif_upload') {
  require_admin();
  $name = (string)($in['name'] ?? '');
  $data = (string)($in['data'] ?? '');
  if (!preg_match('#^data:image/(webp|png|jpe?g);base64,#i', $data, $match)) fail('upload_type');
  $bin = base64_decode(substr($data, strlen($match[0])), true);
  if ($bin === false || $bin === '') fail('upload_type');
  if (strlen($bin) > 500000) fail('upload_size');
  $info = @getimagesizefromstring($bin);
  if (!$info || !in_array((int)$info[2], [IMAGETYPE_WEBP, IMAGETYPE_PNG, IMAGETYPE_JPEG], true)) fail('upload_type');
  $ext = (int)$info[2] === IMAGETYPE_JPEG ? 'jpg' : ((int)$info[2] === IMAGETYPE_PNG ? 'png' : 'webp');
  $dir = __DIR__ . '/verifications';
  if (!is_dir($dir) && !@mkdir($dir, 0755, true)) fail('upload_write');
  if (!is_file($dir . '/.htaccess')) {
    @file_put_contents($dir . '/.htaccess', "<FilesMatch \"\\.(php|phtml|phar|pl|py|cgi|sh)$\">\n  <IfModule mod_authz_core.c>\n    Require all denied\n  </IfModule>\n  <IfModule !mod_authz_core.c>\n    Order deny,allow\n    Deny from all\n  </IfModule>\n</FilesMatch>\n");
  }
  $slug = preg_replace('/[^a-z0-9_-]+/i', '_', (string)pathinfo($name, PATHINFO_FILENAME));
  $slug = trim(substr((string)$slug, 0, 32), '_') ?: 'verif';
  $file = $slug . '_' . bin2hex(random_bytes(5)) . '.' . $ext;
  if (@file_put_contents($dir . '/' . $file, $bin) === false) fail('upload_write');
  $base = rtrim(str_replace('\\', '/', dirname((string)($_SERVER['SCRIPT_NAME'] ?? '/tgbot.php'))), '/');
  out([
    'ok' => true,
    'url' => $base . '/verifications/' . $file,
    'file' => $file,
    'size' => strlen($bin),
  ]);
}

if ($a === 'admin_update') {
  $num = (string)($in['num'] ?? '');
  $h = lock();
  $all = accounts();
  if (!isset($all[$num])) { unlock($h); fail('not_found'); }
  $acc = $all[$num];
  $oldNick = (string)($acc['nick'] ?? '');
  if (isset($in['nick'])) {
    $nick = ltrim(trim((string)$in['nick']), '@');
    if (!valid_admin_nick($nick)) { unlock($h); fail('nick'); }
    if (acc_nick_taken($all, $nick, $num)) {
      unlock($h);
      fail('nick_busy');
    }
    $all[$num] = acc_set_primary_nick($all[$num], $nick);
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
  if (isset($in['vf'])) {
    $catalog = verifications();
    $list = [];
    foreach ((is_array($in['vf']) ? $in['vf'] : []) as $id) {
      $id = (string)$id;
      if ($id !== '' && isset($catalog[$id]) && !in_array($id, $list, true)) $list[] = $id;
    }
    $all[$num]['vf'] = $list;
  }
  if (isset($in['deleted'])) {
    $all[$num]['deleted'] = (bool)$in['deleted'];
    if (!empty($all[$num]['deleted'])) {
      $all[$num]['deleted_at'] = now();
      $all[$num]['verified'] = false;
      $all[$num]['premium'] = false;
      $all[$num]['rank'] = 0;
      $all[$num]['vf'] = [];
    } else {
      unset($all[$num]['deleted_at']);
    }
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
  fb_sync_account($updated);
  $newNick = (string)($updated['nick'] ?? '');
  if ($oldNick !== '' && $newNick !== '' && strcasecmp($oldNick, $newNick) !== 0) {
    fb_delete_user($oldNick);
    fb_purge_chats($oldNick);
  }
  out(['ok' => true, 'user' => admin_acc($updated), 'currency' => $CURRENCY]);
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
  if (!empty($acc['deleted'])) fail('deleted');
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
  $all[$num]['deleted'] = true;
  $all[$num]['deleted_at'] = now();
  $all[$num]['verified'] = false;
  $all[$num]['premium'] = false;
  $all[$num]['rank'] = 0;
  $all[$num]['vf'] = [];
  save_accounts($all);
  $codes = rd('codes', []);
  unset($codes[$num]);
  wr('codes', $codes);
  $updated = $all[$num];
  unlock($h);
  ev('admin_delete', $num, 'удалён @' . $updated['nick'] . ' · ID ' . account_id($updated));
  fb_sync_account($updated);
  out(['ok' => true, 'user' => admin_acc($updated)]);
}

if ($a === 'admin_restore') {
  $num = (string)($in['num'] ?? '');
  $h = lock();
  $all = accounts();
  if (!isset($all[$num])) { unlock($h); fail('not_found'); }
  $all[$num]['deleted'] = false;
  unset($all[$num]['deleted_at']);
  save_accounts($all);
  $updated = $all[$num];
  unlock($h);
  ev('admin_restore', $num, 'восстановлен @' . $updated['nick']);
  fb_sync_account($updated);
  out(['ok' => true, 'user' => admin_acc($updated)]);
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

if ($a === 'admin_reqlog') {
  out(['ok' => true, 'requests' => array_slice(rd('reqlog', []), 0, 40)]);
}

fail('unknown');
