-- 0.5.1: detected mod folders. A folder can be limited to certain file names
-- (e.g. `*.asi;dinput8.dll` in a game's main folder), so game files are never touched.
ALTER TABLE game_folders ADD COLUMN pattern TEXT;
ALTER TABLE game_folders ADD COLUMN label TEXT;
