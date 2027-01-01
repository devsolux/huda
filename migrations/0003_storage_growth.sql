-- Huda authority schema 3. Bounds what the publications of one principal store for good.

-- A capture that repeats its source's latest one gets a generation and its times, but no second
-- copy of the content: that stays in the row of this generation. NULL: the row holds its own.
ALTER TABLE source_revisions ADD COLUMN content_generation INTEGER CHECK(content_generation<generation);
CREATE TRIGGER valid_repeated_capture BEFORE INSERT ON source_revisions
WHEN NEW.content_generation IS NOT NULL AND NOT EXISTS (
  SELECT 1 FROM source_revisions r
  WHERE r.source_key=NEW.source_key AND r.generation=NEW.content_generation
    AND r.content_generation IS NULL AND r.revision=NEW.revision AND r.sha256=NEW.sha256
)
BEGIN SELECT RAISE(ABORT,'repeated capture must name the row that holds its content'); END;

-- Captures, proposals and the results kept for retries, in bytes. The default quota is 1 GiB.
ALTER TABLE principals ADD COLUMN stored_bytes INTEGER NOT NULL DEFAULT 0 CHECK(stored_bytes>=0);
ALTER TABLE principals ADD COLUMN storage_quota_bytes INTEGER NOT NULL DEFAULT 1073741824 CHECK(storage_quota_bytes>=0);
-- A publication has a tick of its own, and its audit event names who published the capture.
UPDATE principals SET stored_bytes=(
    SELECT coalesce(sum(length(CAST(r.capture_json AS BLOB))),0) FROM source_revisions r
    JOIN write_events e ON e.tx_tick=r.tx_tick AND e.kind='publish_source' AND e.target_id=r.source_key
    WHERE e.actor=principals.actor
)+(
    SELECT coalesce(sum(length(CAST(p.payload_json AS BLOB))),0) FROM relation_proposals p
    WHERE p.actor=principals.actor
)+(
    SELECT coalesce(sum(length(CAST(w.response_json AS BLOB))),0) FROM write_requests w
    WHERE w.actor=principals.actor AND w.request_key NOT LIKE 'assert:%'
);
