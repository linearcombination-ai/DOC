-- KEYS: delayed zset, stream (DOC's); ARGV: max, job_key_prefix, stream key prefix (`<ns>:stream`)
-- A job whose kind has a dot (`stet.docx`) is queued on `<prefix>:<kind>`, the others on DOC's stream (lanes, see redis_store.rs).
local t = redis.call('TIME')
local now = t[1] * 1000 + math.floor(t[2] / 1000)
local due = redis.call('ZRANGEBYSCORE', KEYS[1], '-inf', now, 'LIMIT', 0, ARGV[1])
local n = 0
for _, id in ipairs(due) do
  if redis.call('ZREM', KEYS[1], id) == 1 then
    redis.call('HSET', ARGV[2] .. id, 'st', 'queued', 'retrying', 0)
    local kind = redis.call('HGET', ARGV[2] .. id, 'kind') or ''
    local stream = KEYS[2]
    if string.find(kind, '.', 1, true) then stream = ARGV[3] .. ':' .. kind end
    redis.call('XADD', stream, '*', 'id', id)
    n = n + 1
  end
end
return n
