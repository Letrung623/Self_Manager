-- An app from before this column stores the stamp of a colour it was sent, but not the colour.
-- Forget that stamp and read everything from the paired devices once more, so the colour comes back.
ALTER TABLE note ADD COLUMN color TEXT;
UPDATE note SET versions = json_remove(versions, '$.color');
UPDATE paired_device SET received_seq = 0;
