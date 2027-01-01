-- Huda authority schema 4. A name that only a source gives is shown only while an active assertion
-- of that source names the entity.

-- Since when the label was also given directly. An upgrade hides nothing: every label stored before
-- counts as given directly.
ALTER TABLE entity_labels ADD COLUMN direct_tick INTEGER;
UPDATE entity_labels SET direct_tick=tx_tick;
CREATE TRIGGER immutable_label_update BEFORE UPDATE ON entity_labels
WHEN OLD.direct_tick IS NOT NULL OR NEW.direct_tick IS NULL
  OR NEW.entity_id<>OLD.entity_id OR NEW.scope<>OLD.scope OR NEW.label<>OLD.label
  OR NEW.actor<>OLD.actor OR NEW.tx_tick<>OLD.tx_tick
BEGIN SELECT RAISE(ABORT,'immutable entity label'); END;
CREATE TRIGGER immutable_label_delete BEFORE DELETE ON entity_labels BEGIN SELECT RAISE(ABORT,'erasure is not enabled'); END;

CREATE TABLE entity_label_sources (
    entity_id TEXT NOT NULL,
    scope TEXT NOT NULL,
    label TEXT NOT NULL,
    source_key TEXT NOT NULL REFERENCES sources(source_key),
    tx_tick INTEGER NOT NULL,
    PRIMARY KEY(entity_id,scope,label,source_key),
    FOREIGN KEY(entity_id,scope,label) REFERENCES entity_labels(entity_id,scope,label)
) STRICT;
CREATE TRIGGER immutable_label_source_update BEFORE UPDATE ON entity_label_sources BEGIN SELECT RAISE(ABORT,'immutable label source'); END;
CREATE TRIGGER immutable_label_source_delete BEFORE DELETE ON entity_label_sources BEGIN SELECT RAISE(ABORT,'erasure is not enabled'); END;
