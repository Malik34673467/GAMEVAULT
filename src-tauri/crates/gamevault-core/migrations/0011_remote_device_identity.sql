-- 0.8.2: a fixed identity per phone (hash of the phone's own app ID). When the same
-- phone pairs again (e.g. after reinstalling the app) its old entry is reused –
-- with name, rights and settings – instead of piling up duplicates.
ALTER TABLE remote_devices ADD COLUMN hw_id TEXT;
CREATE INDEX idx_remote_devices_hw ON remote_devices(hw_id);
