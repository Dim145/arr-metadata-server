-- The code a studio numbers an episode by, "1ACX01": TMDB says it of each
-- episode with its season, TheTVDB of an episode asked alone. A work held
-- already gains its episodes' at its next refresh.
ALTER TABLE media_episode ADD COLUMN production_code TEXT;
