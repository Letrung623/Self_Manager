-- The local day the Pomodoro timer was last touched. A paused or waiting timer from an earlier
-- day goes back to idle, so a new day starts with the preparation phase again.
ALTER TABLE timer_state ADD COLUMN day TEXT;
