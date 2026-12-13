-- 0.8.1: per-phone settings chosen on the PC, and what the phone reports about itself.

-- {"notify": bool, "audio": bool, "maxHeight": int (0 = any), "maxFps": int (0 = any)}
ALTER TABLE remote_devices ADD COLUMN settings TEXT NOT NULL DEFAULT '{}';
-- {"battery": int, "charging": bool, "android": text, "app": text, "updatedAt": text}
ALTER TABLE remote_devices ADD COLUMN info TEXT NOT NULL DEFAULT '{}';
