# Android volume and recent tasks on Mac Dev, 2026-12-26

Android 13, arm64 Waydroid, Guest HVF, four vCPUs and 4096 MiB.
The test kernel was built from 1a07ce9d plus the production changes of
b1a00c37. The Mac pin includes intervening JIT and WebAssembly commits.
No SDK libraries or user data are included here.

The Settings ANR showed the main thread waiting on SeekBarVolumizer during
onStopTrackingTouch. Ringtone creation waited for the missing media.player
service. Registering it without a HIDL pool failed during Codec2 discovery.
With the pool active, the slider responded, but Vorbis decoder startup
returned NO_MEMORY because there was no system DMA heap.

After [local player installation](../../scripts/android-player/README.md)
and Guest kernel replacement, Android init started the player as media.
The speaker setting moved from 5 to 4 and back to 5. Two preview tracks
each delivered 21,789 frames. AudioFlinger reported zero delayed writes.
The VFS allocation test covered rollback before publication, sizing,
alias lifetime, seals, sync flags and rejection of ordinary memfd handles.
Linux ARM64 musl checks passed. Hosted playback was not exercised here.

A separate Trebuchet ANR during Jelly removal had a 48,064 ms input wait.
PowerManager lock contention named InputDispatcher as the owner. Both
threads were back in their event loops by the time the dump was taken.
After restarting with media.player, eight consecutive Settings dismissals
passed before the heap change. Three more and a playing Jelly dismissal
passed with the new kernel. No new ANR or power probe timeout occurred.

A Mac single-window sample covered 1,123 frames of Settings transitions
and 1,064 frames during Jelly playback and dismissal. Green-channel
differences sampled on a coarse grid showed no large jump followed by a
close match to the frame two or three samples earlier. This does not rule
out intermittent stale content or display-only artifacts. Neither the
original input stall nor the reported flicker has a confirmed fix.
