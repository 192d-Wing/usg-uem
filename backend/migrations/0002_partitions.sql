-- Initial monthly partitions for high-volume tables.
--
-- A worker (`partition_maintainer`) creates new monthly partitions ahead of
-- time and drops/archives old ones according to retention policy. This
-- migration just bootstraps the current and next two months.

DO $$
DECLARE
    months INT[] := ARRAY[0, 1, 2];
    m INT;
    start_ts TIMESTAMPTZ;
    end_ts   TIMESTAMPTZ;
    suffix   TEXT;
BEGIN
    FOREACH m IN ARRAY months LOOP
        start_ts := date_trunc('month', now()) + make_interval(months => m);
        end_ts   := start_ts + interval '1 month';
        suffix   := to_char(start_ts, 'YYYYMM');

        EXECUTE format(
            'CREATE TABLE IF NOT EXISTS audit_events_%s PARTITION OF audit_events
             FOR VALUES FROM (%L) TO (%L)',
            suffix, start_ts, end_ts
        );
        EXECUTE format(
            'CREATE TABLE IF NOT EXISTS device_checkins_%s PARTITION OF device_checkins
             FOR VALUES FROM (%L) TO (%L)',
            suffix, start_ts, end_ts
        );
    END LOOP;
END $$;
