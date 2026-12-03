-- GCRA atomik. KEYS[1] = kunci penghitung; ARGV[1] = interval emisi T (ms, = jendela/limit), ARGV[2] = jendela tau (ms).
-- State = TAT (theoretical arrival time, ms epoch Redis). Waktu diambil dari Redis agar konsisten lintas instance.
-- ARGV[3] (opsional) = jam palsu dalam ms, khusus tes agar tidak bergantung waktu nyata. Pada mode ini TTL dibuat
-- panjang (1 jam) karena TAT berada di domain waktu palsu; TTL waktu-nyata akan mengosongkan bucket di tengah tes.
-- Mengembalikan {diizinkan(1/0), sisa, retry_ms}.
local now = tonumber(ARGV[3])
local fake_clock = now ~= nil
if now == nil then
  local t = redis.call('TIME')
  now = t[1] * 1000 + math.floor(t[2] / 1000)
end
local interval = tonumber(ARGV[1])
local window = tonumber(ARGV[2])

local tat = tonumber(redis.call('GET', KEYS[1]))
if tat == nil or tat < now then tat = now end

local new_tat = tat + interval
local allow_at = new_tat - window
if now < allow_at then
  return {0, 0, math.ceil(allow_at - now)}
end

local ttl = math.max(1, math.ceil(new_tat - now))
if fake_clock then ttl = 3600000 end
redis.call('SET', KEYS[1], string.format('%.0f', new_tat), 'PX', ttl)
local remaining = math.floor((window - (new_tat - now)) / interval + 0.000001)
return {1, remaining, 0}
