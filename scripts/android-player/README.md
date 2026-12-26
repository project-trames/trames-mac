# Android 13 ARM64 media playback on Mac

The supported Waydroid image includes a 32-bit mediaserver. Its 64-bit
MediaPlayerService library is absent. The existing Trames media adapter
provides OMX and resource management. Settings also needs media.player
to prepare and play the ringtone sample when a volume slider is released.

For local development, use the two matching libraries from your local
Android SDK API 33 default ARM64 system image, revision 2. The installer
checks both hashes and stages them in a private library directory. Do not
include SDK binaries in source control, release packages or adapter exports.
The service uses the image's Binder, HIDL and Codec2 implementations.
It runs under the Android media UID and starts on each boot of this
environment. A second resource manager must not be registered.

With a stopped Android environment, an Android NDK for Mac, and an extracted
local system/lib64 directory, run from the Mac repository root

```sh
export ANDROID_NDK_HOME=/path/to/ndk
TRAMES_CLI=trames-dev bash scripts/android-player/install-android-player.sh android /path/to/system/lib64
```

Start the environment with its existing Guest settings. Check that
`getprop init.svc.trames-player` returns running, `service check media.player`
reports found and /dev/dma_heap/system exists. Confirm that releasing a
media volume slider starts an AudioTrack in the player process and restores
the original volume after the test. Service registration alone does not test
hardware Binder or codec allocation. The Guest image must support the
CPU-coherent system DMA heap used by the software codec.
