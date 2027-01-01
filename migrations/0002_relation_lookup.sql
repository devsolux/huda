-- Huda authority schema 2. Finds the assertions of one relation without reading the whole table.
-- Publishing takes a snapshot of every relation it touched, inside the single writer's transaction.
CREATE INDEX assertion_relation ON relation_assertions(relation_id,current_status);
