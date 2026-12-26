# Playing audio, and the clock

- **Chosen**: `cpal` with a buffer that one thread decodes ahead into. The clock is the sample the device has really played, and the video follows this clock.
- **Reason**: the time of the system and that of the sound card do not run at the same rate. With one for each, the picture and the sound would drift apart.
- **Device**: the one set in Windows when playing starts. It is kept for 2 seconds after the end so that the next start is quick, then let go so that the computer can sleep. If the device disappears, playing stops and the status bar gives the reason. Pressing play again uses the present device.
- **The queue of the device**: samples already sent are not heard for about 50 ms, so the clock subtracts this queue. Otherwise the play line would be 40 ms ahead of the sound. When an audio file is opened, the device is run empty once, because the very first time is 50 ms slower than usual.
- **Volume**: the middle of the slider is the original sound (`(value/50)³`, like Aegisub). Changing it in KaniSub does not touch the volume of Windows.
- **Playing the selection**: if the end of the line is dragged while it plays, the stop moves along. Play line (`R`) stops where it was.
- **Different from Aegisub**: plays in stereo. Aegisub mixes it into one channel.
- **Testing without sound**: `KANISUB_AUDIO=silent` sends zeros to the real device; `nowhere` uses no device at all.
